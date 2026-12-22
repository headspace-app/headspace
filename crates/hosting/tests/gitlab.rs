//! The GitLab client against a local server that answers like GitLab's API.

mod common;

use common::{ok, serve};
use headspace_hosting::{
    CheckState, Client, HostingError, MergeMethod, MergeRequest, NewPull, NewReviewComment,
    PullState, ReviewEvent, Service,
};
use serde_json::json;

const P: &str = "/projects/grp%2Fsub%2Fapp";

fn mr(iid: u64, state: &str) -> serde_json::Value {
    json!({
        "iid": iid, "title": format!("MR {iid}"), "state": state, "draft": false,
        "author": {"username": "ann"},
        "created_at": "2024-01-02T03:04:05.000Z", "updated_at": format!("2024-01-0{iid}T00:00:00.000Z"),
        "source_branch": "feature", "target_branch": "main",
        "source_project_id": 7, "target_project_id": 7, "sha": "abc123",
        "web_url": format!("https://gitlab.example/grp/sub/app/-/merge_requests/{iid}"),
        "labels": [], "reviewers": [],
        "description": "Body", "detailed_merge_status": "mergeable", "changes_count": "1",
        "diff_refs": {"base_sha": "b", "start_sha": "s", "head_sha": "abc123"}
    })
}

fn client(url: &str) -> Client {
    Client::new(Service::Gitlab, "gitlab.example", "tok", None, Some(url)).unwrap()
}

#[tokio::test]
async fn reads_merge_requests() {
    let note = |id: u64, kind: Option<&str>, body: &str, pos: serde_json::Value| {
        json!({"id": id, "type": kind, "body": body, "author": {"username": "bob"},
               "created_at": "2024-01-05T00:00:00Z", "system": false, "position": pos})
    };
    let server = serve(vec![
        (
            &*format!(
                "GET {P}/merge_requests?order_by=updated_at&sort=desc&per_page=50&page=1&state=merged"
            ),
            ok(json!([mr(2, "merged")])),
        ),
        (
            &*format!(
                "GET {P}/merge_requests?order_by=updated_at&sort=desc&per_page=50&page=1&state=closed"
            ),
            ok(json!([mr(3, "closed")])),
        ),
        (&*format!("GET {P}/merge_requests/4"), ok(mr(4, "opened"))),
        (
            &*format!("GET {P}/merge_requests/4/diffs?per_page=100&page=1"),
            ok(json!([
                {"old_path": "a.rs", "new_path": "b.rs", "renamed_file": true, "diff": "@@ -1 +1,2 @@\n-x\n+y\n+z\n"}
            ])),
        ),
        (
            &*format!("GET {P}/merge_requests/4/commits?per_page=100&page=1"),
            ok(json!([
                {"id": "c2", "title": "Second", "author_name": "Ann", "authored_date": "2024-01-02T00:00:00Z"},
                {"id": "c1", "title": "First", "author_name": "Ann", "authored_date": "2024-01-01T00:00:00Z"}
            ])),
        ),
        (
            &*format!("GET {P}/merge_requests/4/approvals"),
            ok(json!({"approved_by": [{"user": {"username": "cy"}}]})),
        ),
        (
            &*format!("GET {P}/merge_requests/4/reviewers"),
            ok(json!([{"user": {"username": "dee"}, "state": "requested_changes"}])),
        ),
        (
            &*format!("GET {P}/repository/commits/abc123/statuses?per_page=100"),
            ok(json!([
                {"id": 1, "name": "test", "status": "failed", "allow_failure": false},
                {"id": 2, "name": "test", "status": "success", "allow_failure": false},
                {"id": 3, "name": "lint", "status": "running", "allow_failure": false}
            ])),
        ),
        (
            &*format!("GET {P}/merge_requests/4/discussions?per_page=100&page=1"),
            ok(json!([
                {"id": "d1", "notes": [note(10, None, "Looks good", json!(null))]},
                {"id": "d2", "notes": [
                    note(11, Some("DiffNote"), "Why?", json!({"new_path": "b.rs", "old_path": "a.rs", "new_line": 2, "old_line": null})),
                    note(12, Some("DiffNote"), "Because", json!(null))
                ]}
            ])),
        ),
    ]);
    let gl = client(&server.url);
    let closed = gl
        .pulls("grp/sub", "app", PullState::Closed, 1)
        .await
        .unwrap();
    assert_eq!(
        closed
            .iter()
            .map(|p| (p.number, p.state.as_str()))
            .collect::<Vec<_>>(),
        [(3, "closed"), (2, "merged")]
    );
    let d = gl.pull("grp/sub", "app", 4).await.unwrap();
    assert_eq!(
        (d.summary.head_repo.as_deref(), d.mergeable, d.changed_files),
        (Some("grp/sub/app"), Some(true), 1)
    );
    let files = gl.pull_files("grp/sub", "app", 4).await.unwrap();
    assert_eq!(
        (files[0].status.as_str(), files[0].previous_path.as_deref()),
        ("renamed", Some("a.rs"))
    );
    assert_eq!((files[0].additions, files[0].deletions), (2, 1));
    let commits = gl.pull_commits("grp/sub", "app", 4).await.unwrap();
    assert_eq!(commits[0].sha, "c1");
    let reviews = gl.reviews("grp/sub", "app", 4).await.unwrap();
    assert_eq!(
        reviews.iter().map(|r| r.state.as_str()).collect::<Vec<_>>(),
        ["APPROVED", "CHANGES_REQUESTED"]
    );
    let checks = gl.checks("grp/sub", "app", "abc123").await.unwrap();
    assert_eq!(
        checks
            .iter()
            .map(|c| (c.name.as_str(), c.state))
            .collect::<Vec<_>>(),
        [("lint", CheckState::Pending), ("test", CheckState::Success)]
    );
    let comments = gl.comments("grp/sub", "app", 4).await.unwrap();
    assert_eq!(comments.len(), 1);
    assert!(comments[0].url.ends_with("/-/merge_requests/4#note_10"));
    let lines = gl.review_comments("grp/sub", "app", 4).await.unwrap();
    assert_eq!(lines.len(), 2);
    assert_eq!(
        (
            lines[1].path.as_str(),
            lines[1].line,
            lines[1].thread.as_str()
        ),
        ("b.rs", Some(2), "d2")
    );
    assert_eq!(
        server.seen.lock().unwrap()[0].1.as_deref(),
        Some("Bearer tok")
    );
}

#[tokio::test]
async fn acts_on_merge_requests() {
    let server = serve(vec![
        (
            &*format!("GET {P}"),
            ok(json!({"path_with_namespace": "grp/sub/app", "squash_option": "default_off"})),
        ),
        (
            &*format!("PUT {P}/merge_requests/4/merge"),
            ok(mr(4, "merged")),
        ),
        (&*format!("PUT {P}/merge_requests/4"), ok(mr(4, "closed"))),
        (
            &*format!("DELETE {P}/repository/branches/feat%2Fx"),
            vec![(204, String::new())],
        ),
        (
            &*format!("POST {P}/merge_requests/4/approve"),
            ok(json!({})),
        ),
        (
            &*format!("POST {P}/merge_requests/4/notes"),
            ok(
                json!({"id": 20, "body": "Nice", "author": {"username": "me"}, "created_at": "2024-01-05T00:00:00Z"}),
            ),
        ),
        (&*format!("GET {P}/merge_requests/4"), ok(mr(4, "opened"))),
        (
            &*format!("POST {P}/merge_requests/4/discussions"),
            ok(json!({"id": "d9", "notes": [
                {"id": 21, "type": "DiffNote", "body": "Here", "author": {"username": "me"}, "created_at": "2024-01-05T00:00:00Z",
                 "position": {"new_path": "b.rs", "old_path": "b.rs", "new_line": null, "old_line": 3}}
            ]})),
        ),
        (
            &*format!("POST {P}/merge_requests/4/discussions/d9/notes"),
            ok(
                json!({"id": 22, "type": "DiffNote", "body": "Fixed", "author": {"username": "me"}, "created_at": "2024-01-05T00:00:00Z"}),
            ),
        ),
        (&*format!("POST {P}/merge_requests"), ok(mr(5, "opened"))),
    ]);
    let gl = client(&server.url);
    assert_eq!(
        gl.merge_methods("grp/sub", "app").await.unwrap(),
        [MergeMethod::Merge, MergeMethod::Squash]
    );
    let m = MergeRequest {
        method: MergeMethod::Squash,
        title: "Title".into(),
        message: "Msg".into(),
        sha: "abc123".into(),
    };
    gl.merge_pull("grp/sub", "app", 4, &m).await.unwrap();
    let rebase = MergeRequest {
        method: MergeMethod::Rebase,
        ..m
    };
    assert!(matches!(
        gl.merge_pull("grp/sub", "app", 4, &rebase).await,
        Err(HostingError::Unsupported(_))
    ));
    assert_eq!(
        gl.set_pull_open("grp/sub", "app", 4, false)
            .await
            .unwrap()
            .state,
        "closed"
    );
    gl.delete_branch("grp/sub", "app", "feat/x").await.unwrap();
    gl.submit_review("grp/sub", "app", 4, ReviewEvent::Approve, "Nice")
        .await
        .unwrap();
    assert!(
        gl.submit_review("grp/sub", "app", 4, ReviewEvent::RequestChanges, "No")
            .await
            .is_err()
    );
    let c = gl
        .add_review_comment(
            "grp/sub",
            "app",
            4,
            "abc123",
            &NewReviewComment {
                body: "Here".into(),
                path: "b.rs".into(),
                old_path: None,
                line: 3,
                side: "LEFT".into(),
                other_line: None,
            },
        )
        .await
        .unwrap();
    assert_eq!(
        (c.line, c.side.as_str(), c.thread.as_str()),
        (Some(3), "LEFT", "d9")
    );
    gl.reply_review_comment("grp/sub", "app", 4, "d9", "Fixed")
        .await
        .unwrap();
    gl.create_pull(
        "grp/sub",
        "app",
        &NewPull {
            title: "New".into(),
            body: String::new(),
            head: "feature".into(),
            base: "main".into(),
            draft: true,
        },
    )
    .await
    .unwrap();

    let seen = server.seen.lock().unwrap();
    let body = |key: &str| -> serde_json::Value {
        let (_, _, b) = seen
            .iter()
            .find(|(k, _, _)| k == key)
            .unwrap_or_else(|| panic!("no {key}"));
        serde_json::from_str(b).unwrap()
    };
    let merge = body(&format!("PUT {P}/merge_requests/4/merge"));
    assert_eq!(
        (
            merge["squash"].clone(),
            merge["squash_commit_message"].clone(),
            merge["sha"].clone()
        ),
        (json!(true), json!("Title\n\nMsg"), json!("abc123"))
    );
    assert_eq!(
        body(&format!("PUT {P}/merge_requests/4"))["state_event"],
        "close"
    );
    let pos = body(&format!("POST {P}/merge_requests/4/discussions"))["position"].clone();
    assert_eq!(
        (
            pos["old_line"].clone(),
            pos.get("new_line").cloned(),
            pos["head_sha"].clone()
        ),
        (json!(3), None, json!("abc123"))
    );
    let created = body(&format!("POST {P}/merge_requests"));
    assert_eq!(created["title"], "Draft: New");
}
