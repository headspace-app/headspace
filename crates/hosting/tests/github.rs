//! The GitHub client against a small local server that answers like GitHub's API.

mod common;

use std::sync::atomic::AtomicBool;

use common::{ok, serve};

use headspace_hosting::{
    CheckState, DeviceCode, GitHub, HostingError, MergeMethod, MergeRequest, NewPull,
    NewReviewComment, PullState, ReviewEvent, device_wait,
};
use serde_json::json;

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
    assert!(matches!(gh.user().await, Err(HostingError::Auth(_))));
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
        Err(HostingError::Api(m)) => assert_eq!(m, "GitHub: Validation Failed"),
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

#[tokio::test]
async fn merges_closes_and_comments() {
    let comment = |id: u64, body: &str| {
        json!({"id": id, "user": {"login": "ann"}, "body": body, "created_at": "2024-01-02T00:00:00Z",
               "html_url": "https://github.com/o/r/pull/7", "path": "a.rs", "line": 3, "original_line": 3,
               "side": "RIGHT", "in_reply_to_id": null})
    };
    let server = serve(vec![
        (
            "PUT /repos/o/r/pulls/7/merge",
            ok(json!({"merged": true, "sha": "abc"})),
        ),
        ("PATCH /repos/o/r/pulls/7", ok(pull(7, false))),
        (
            "DELETE /repos/o/r/git/refs/heads/feature/x%2312",
            vec![(204, String::new())],
        ),
        (
            "POST /repos/o/r/issues/7/comments",
            ok(comment(1, "Looks good")),
        ),
        ("POST /repos/o/r/pulls/7/comments", ok(comment(2, "Here"))),
        (
            "POST /repos/o/r/pulls/7/comments/2/replies",
            ok(comment(3, "Fixed")),
        ),
        ("POST /repos/o/r/pulls/7/reviews", ok(json!({"id": 9}))),
        (
            "GET /repos/o/r/pulls/7/comments?per_page=100&page=1",
            ok(json!([comment(2, "Here")])),
        ),
    ]);
    let gh = GitHub::new(&server.url, "tok").unwrap();

    gh.merge_pull(
        "o",
        "r",
        7,
        &MergeRequest {
            method: MergeMethod::Squash,
            title: "Add x (#7)".into(),
            message: String::new(),
            sha: "abc".into(),
        },
    )
    .await
    .unwrap();
    gh.set_pull_open("o", "r", 7, false).await.unwrap();
    // `#` would otherwise end the path: `feature/x` would be deleted instead.
    gh.delete_branch("o", "r", "feature/x#12").await.unwrap();
    assert_eq!(
        gh.add_comment("o", "r", 7, "Looks good")
            .await
            .unwrap()
            .body,
        "Looks good"
    );
    let c = gh
        .add_review_comment(
            "o",
            "r",
            7,
            "abc",
            &NewReviewComment {
                body: "Here".into(),
                path: "a.rs".into(),
                old_path: None,
                line: 3,
                side: "RIGHT".into(),
                other_line: None,
            },
        )
        .await
        .unwrap();
    assert_eq!(c.line, Some(3));
    gh.reply_review_comment("o", "r", 7, "2", "Fixed")
        .await
        .unwrap();
    gh.submit_review("o", "r", 7, ReviewEvent::RequestChanges, "Please fix")
        .await
        .unwrap();
    assert_eq!(gh.review_comments("o", "r", 7).await.unwrap().len(), 1);

    let seen = server.seen.lock().unwrap();
    let body = |key: &str| -> serde_json::Value {
        serde_json::from_str(&seen.iter().find(|s| s.0 == key).unwrap().2).unwrap()
    };
    assert_eq!(
        body("PUT /repos/o/r/pulls/7/merge"),
        json!({"merge_method": "squash", "sha": "abc", "commit_title": "Add x (#7)"})
    );
    assert_eq!(body("PATCH /repos/o/r/pulls/7"), json!({"state": "closed"}));
    assert_eq!(
        body("POST /repos/o/r/pulls/7/comments"),
        json!({"body": "Here", "commit_id": "abc", "path": "a.rs", "line": 3, "side": "RIGHT"})
    );
    assert_eq!(
        body("POST /repos/o/r/pulls/7/reviews"),
        json!({"event": "REQUEST_CHANGES", "body": "Please fix"})
    );
}
