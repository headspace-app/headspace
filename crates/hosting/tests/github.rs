//! The GitHub client against a small local server that answers like GitHub's API.

use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};

use headspace_hosting::{
    CheckState, DeviceCode, GitHub, HostingError, NewPull, PullState, device_wait,
};
use serde_json::json;

type Route = (u16, String);
/// A request as received: `METHOD path`, its Authorization header and its body.
type Seen = Arc<Mutex<Vec<(String, Option<String>, String)>>>;

/// Answers `METHOD path?query` from `routes` (a route may hold several answers, used in turn;
/// the last one repeats). Every request is recorded with its auth header and body.
struct Server {
    url: String,
    seen: Seen,
}

fn serve(routes: Vec<(&str, Vec<Route>)>) -> Server {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    let routes: Arc<Mutex<HashMap<String, Vec<Route>>>> = Arc::new(Mutex::new(
        routes.into_iter().map(|(k, v)| (k.to_owned(), v)).collect(),
    ));
    let seen = Arc::new(Mutex::new(Vec::new()));
    let log = seen.clone();
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let Ok(mut stream) = stream else { continue };
            let mut reader = BufReader::new(stream.try_clone().unwrap());
            let mut line = String::new();
            if reader.read_line(&mut line).is_err() || line.is_empty() {
                continue;
            }
            let mut parts = line.split_whitespace();
            let key = format!("{} {}", parts.next().unwrap(), parts.next().unwrap());
            let (mut auth, mut length) = (None, 0usize);
            loop {
                let mut h = String::new();
                reader.read_line(&mut h).unwrap();
                let h = h.trim_end();
                if h.is_empty() {
                    break;
                }
                let (name, value) = h.split_once(':').unwrap();
                match name.to_ascii_lowercase().as_str() {
                    "authorization" => auth = Some(value.trim().to_owned()),
                    "content-length" => length = value.trim().parse().unwrap(),
                    _ => {}
                }
            }
            let mut body = vec![0; length];
            reader.read_exact(&mut body).unwrap();
            log.lock()
                .unwrap()
                .push((key.clone(), auth, String::from_utf8(body).unwrap()));
            let (status, text) = {
                let mut r = routes.lock().unwrap();
                match r.get_mut(&key) {
                    Some(list) if list.len() > 1 => list.remove(0),
                    Some(list) => list[0].clone(),
                    None => (404, json!({"message": "Not Found"}).to_string()),
                }
            };
            let _ = write!(
                stream,
                "HTTP/1.1 {status} X\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{text}",
                text.len()
            );
        }
    });
    Server { url, seen }
}

fn ok(v: serde_json::Value) -> Vec<Route> {
    vec![(200, v.to_string())]
}

fn pull(number: u64, merged: bool) -> serde_json::Value {
    json!({
        "number": number,
        "title": format!("Pull {number}"),
        "state": if merged { "closed" } else { "open" },
        "draft": false,
        "user": {"login": "ann"},
        "created_at": "2024-01-02T03:04:05Z",
        "updated_at": "2024-01-03T03:04:05Z",
        "merged_at": if merged { json!("2024-01-04T00:00:00Z") } else { json!(null) },
        "head": {"ref": "feature", "sha": "abc123", "repo": {"full_name": "fork/app"}},
        "base": {"ref": "main", "sha": "def456", "repo": {"full_name": "o/app"}},
        "html_url": format!("https://github.com/o/app/pull/{number}"),
        "labels": [{"name": "bug"}],
        "requested_reviewers": [{"login": "bob"}],
        "body": "Fixes things",
        "additions": 3, "deletions": 1, "changed_files": 1, "commits": 1, "mergeable": true
    })
}

#[tokio::test]
async fn reads_pull_requests() {
    let files: Vec<_> = (0..100)
        .map(|i| json!({"filename": format!("f{i}.rs"), "status": "modified", "additions": 1, "deletions": 0, "patch": "@@ -1 +1 @@\n-a\n+b"}))
        .collect();
    let s = serve(vec![
        ("GET /user", ok(json!({"login": "ann", "name": "Ann"}))),
        (
            "GET /repos/o/app/pulls?state=open&sort=updated&direction=desc&per_page=50&page=1",
            ok(json!([pull(1, false), pull(2, true)])),
        ),
        ("GET /repos/o/app/pulls/1", ok(pull(1, false))),
        (
            "GET /repos/o/app/pulls/1/files?per_page=100&page=1",
            ok(json!(files)),
        ),
        (
            "GET /repos/o/app/pulls/1/files?per_page=100&page=2",
            ok(json!([{"filename": "new.rs", "previous_filename": "old.rs", "status": "renamed"}])),
        ),
        (
            "GET /repos/o/app/pulls/1/commits?per_page=100&page=1",
            ok(
                json!([{"sha": "abc123", "commit": {"message": "Fix it\n\nBody", "author": {"name": "Ann", "date": "2024-01-02T03:04:05Z"}}, "author": {"login": "ann"}}]),
            ),
        ),
        (
            "GET /repos/o/app/pulls/1/reviews?per_page=100&page=1",
            ok(
                json!([{"user": {"login": "bob"}, "state": "APPROVED", "submitted_at": "2024-01-03T00:00:00Z"}]),
            ),
        ),
        (
            "GET /repos/o/app/commits/abc123/check-runs?per_page=100",
            ok(json!({"check_runs": [
                {"name": "test", "status": "completed", "conclusion": "success", "html_url": "https://x/1", "output": {"title": "All good"}},
                {"name": "lint", "status": "completed", "conclusion": "failure", "html_url": null, "output": null},
                {"name": "build", "status": "in_progress", "conclusion": null, "html_url": null, "output": null}
            ]})),
        ),
        (
            "GET /repos/o/app/commits/abc123/status",
            ok(
                json!({"statuses": [{"context": "ci/legacy", "state": "error", "description": "boom", "target_url": null}]}),
            ),
        ),
    ]);
    let gh = GitHub::new(&s.url, " t0ken ").unwrap();

    let me = gh.user().await.unwrap();
    assert_eq!(
        (me.login.as_str(), me.name.as_deref()),
        ("ann", Some("Ann"))
    );

    let list = gh.pulls("o", "app", PullState::Open, 1).await.unwrap();
    assert_eq!(list.len(), 2);
    assert_eq!(list[0].state, "open");
    assert_eq!(list[1].state, "merged");
    assert_eq!(list[0].head_repo.as_deref(), Some("fork/app"));
    assert_eq!(list[0].created, 1_704_164_645);
    assert_eq!(
        (list[0].labels.clone(), list[0].reviewers.clone()),
        (vec!["bug".to_owned()], vec!["bob".to_owned()])
    );

    let d = gh.pull("o", "app", 1).await.unwrap();
    assert_eq!(
        (d.body.as_str(), d.additions, d.mergeable),
        ("Fixes things", 3, Some(true))
    );

    let files = gh.pull_files("o", "app", 1).await.unwrap();
    assert_eq!(files.len(), 101, "reads the second page");
    assert_eq!(files[100].previous_path.as_deref(), Some("old.rs"));
    assert_eq!(files[100].patch, None);

    let commits = gh.pull_commits("o", "app", 1).await.unwrap();
    assert_eq!(
        (commits[0].summary.as_str(), commits[0].author.as_str()),
        ("Fix it", "Ann")
    );

    let reviews = gh.reviews("o", "app", 1).await.unwrap();
    assert_eq!(reviews[0].state, "APPROVED");

    let checks = gh.checks("o", "app", "abc123").await.unwrap();
    let names: Vec<(&str, CheckState)> =
        checks.iter().map(|c| (c.name.as_str(), c.state)).collect();
    assert_eq!(
        names,
        [
            ("ci/legacy", CheckState::Failure),
            ("lint", CheckState::Failure),
            ("build", CheckState::Pending),
            ("test", CheckState::Success),
        ]
    );
    assert_eq!(checks[3].detail.as_deref(), Some("All good"));

    let seen = s.seen.lock().unwrap();
    assert!(
        seen.iter()
            .all(|(_, auth, _)| auth.as_deref() == Some("Bearer t0ken"))
    );
}

#[tokio::test]
async fn reports_errors_people_can_act_on() {
    let s = serve(vec![
        (
            "GET /user",
            vec![(401, json!({"message": "Bad credentials"}).to_string())],
        ),
        (
            "POST /repos/o/app/pulls",
            vec![
                (422, json!({"message": "Validation Failed"}).to_string()),
                (201, pull(9, false).to_string()),
            ],
        ),
    ]);
    let gh = GitHub::new(&s.url, "t").unwrap();
    assert!(matches!(gh.user().await, Err(HostingError::Auth)));
    assert!(matches!(
        gh.pull("o", "app", 5).await,
        Err(HostingError::NotFound(_))
    ));
    assert!(GitHub::new(&s.url, "  ").is_err());

    let new = NewPull {
        title: " Add it ".into(),
        body: "Why".into(),
        head: "feature".into(),
        base: "main".into(),
        draft: true,
    };
    match gh.create_pull("o", "app", &new).await {
        Err(HostingError::Api(m)) => assert_eq!(m, "Validation Failed"),
        other => panic!("{other:?}"),
    }
    let created = gh.create_pull("o", "app", &new).await.unwrap();
    assert_eq!(created.number, 9);
    let seen = s.seen.lock().unwrap();
    let body: serde_json::Value = serde_json::from_str(&seen.last().unwrap().2).unwrap();
    assert_eq!(
        body,
        json!({"title": "Add it", "body": "Why", "head": "feature", "base": "main", "draft": true})
    );
}

#[tokio::test]
async fn device_flow_polls_until_approved() {
    let pending = json!({"error": "authorization_pending"}).to_string();
    let s = serve(vec![(
        "POST /login/oauth/access_token",
        vec![
            (200, pending.clone()),
            (200, json!({"access_token": "gho_x"}).to_string()),
        ],
    )]);
    let code = DeviceCode {
        device_code: "dc".into(),
        user_code: "ABCD-1234".into(),
        verification_uri: "https://github.com/login/device".into(),
        expires_in: 60,
        interval: 1,
    };
    let token = device_wait(&s.url, "client", &code, &AtomicBool::new(false))
        .await
        .unwrap();
    assert_eq!(token, "gho_x");
    {
        let seen = s.seen.lock().unwrap();
        assert_eq!(seen.len(), 2);
        assert!(seen[0].2.contains("device_code=dc") && seen[0].2.contains("client_id=client"));
    }

    let denied = serve(vec![(
        "POST /login/oauth/access_token",
        ok(json!({"error": "access_denied"})),
    )]);
    let r = device_wait(&denied.url, "client", &code, &AtomicBool::new(false)).await;
    assert!(matches!(r, Err(HostingError::Denied)));
    let r = device_wait(&denied.url, "client", &code, &AtomicBool::new(true)).await;
    assert!(matches!(r, Err(HostingError::Cancelled)));
}
