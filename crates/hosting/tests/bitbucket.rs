//! The Bitbucket client against a local server that answers like Bitbucket Cloud's API.

mod common;

use common::{ok, serve};
use headspace_hosting::{
    CheckState, Client, HostingError, MergeMethod, MergeRequest, NewReviewComment, PullState,
    ReviewEvent, Service,
};
use serde_json::json;

const R: &str = "/repositories/ws/app";

fn pr(id: u64, state: &str) -> serde_json::Value {
    json!({
        "id": id, "title": format!("PR {id}"), "state": state, "draft": false,
        "author": {"nickname": "ann", "display_name": "Ann"},
        "created_on": "2024-01-02T03:04:05.000000+00:00", "updated_on": "2024-01-03T03:04:05.000000+00:00",
        "source": {"branch": {"name": "feature"}, "commit": {"hash": "abc123"}, "repository": {"full_name": "ws/app"}},
        "destination": {"branch": {"name": "main"}},
        "links": {"html": {"href": format!("https://bitbucket.org/ws/app/pull-requests/{id}")}},
        "description": "Body",
        "participants": [
            {"user": {"nickname": "bob"}, "role": "REVIEWER", "approved": true, "state": "approved", "participated_on": "2024-01-04T00:00:00Z"},
            {"user": {"nickname": "cy"}, "role": "REVIEWER", "approved": false, "state": null}
        ]
    })
}

fn comment(
    id: u64,
    body: &str,
    inline: serde_json::Value,
    parent: Option<u64>,
) -> serde_json::Value {
    json!({"id": id, "content": {"raw": body}, "user": {"nickname": "bob"}, "created_on": format!("2024-01-0{}T00:00:00Z", id % 9 + 1),
           "inline": inline, "parent": parent.map(|p| json!({"id": p})), "deleted": false,
           "links": {"html": {"href": format!("https://bitbucket.org/c/{id}")}}})
}

fn client(url: &str) -> Client {
    Client::new(
        Service::Bitbucket,
        "bitbucket.org",
        "tok",
        Some("me@example.com"),
        Some(url),
    )
    .unwrap()
}

#[tokio::test]
async fn reads_pull_requests() {
    let server = serve(vec![
        (
            &*format!("GET {R}/pullrequests?state=OPEN&sort=-updated_on&pagelen=50&page=1"),
            ok(json!({"values": [pr(4, "OPEN")]})),
        ),
        (&*format!("GET {R}/pullrequests/4"), ok(pr(4, "OPEN"))),
        (
            &*format!("GET {R}/pullrequests/4/diffstat?pagelen=100"),
            ok(json!({"values": [
                {"status": "modified", "lines_added": 1, "lines_removed": 1, "old": {"path": "a.rs"}, "new": {"path": "a.rs"}},
                {"status": "renamed", "lines_added": 0, "lines_removed": 0, "old": {"path": "old.rs"}, "new": {"path": "new.rs"}}
            ]})),
        ),
        (
            &*format!("GET {R}/pullrequests/4/diff"),
            vec![(
                200,
                "diff --git a/a.rs b/a.rs\n--- a/a.rs\n+++ b/a.rs\n@@ -1 +1 @@\n-x\n+y\n".into(),
            )],
        ),
        (
            &*format!("GET {R}/pullrequests/4/commits"),
            ok(json!({"values": [
                {"hash": "c2", "message": "Second\n\nmore", "author": {"raw": "Ann <ann@example.com>"}, "date": "2024-01-02T00:00:00+00:00"},
                {"hash": "c1", "message": "First", "author": {"raw": "Ann <ann@example.com>"}, "date": "2024-01-01T00:00:00+00:00"}
            ]})),
        ),
        (
            &*format!("GET {R}/commit/abc123/statuses?pagelen=100"),
            ok(json!({"values": [
                {"key": "build", "name": "Pipeline", "state": "FAILED", "url": "https://ci"}
            ]})),
        ),
        (
            &*format!("GET {R}/pullrequests/4/comments?pagelen=100"),
            ok(json!({"values": [
                comment(1, "General", json!(null), None),
                comment(2, "On a line", json!({"path": "a.rs", "to": 1}), None),
                comment(3, "Reply", json!(null), Some(2)),
                comment(5, "Reply to general", json!(null), Some(1))
            ]})),
        ),
    ]);
    let bb = client(&server.url);
    let open = bb.pulls("ws", "app", PullState::Open, 1).await.unwrap();
    assert_eq!(
        (
            open[0].number,
            open[0].state.as_str(),
            open[0].reviewers.as_slice()
        ),
        (4, "open", ["cy".to_owned()].as_slice())
    );
    let files = bb.pull_files("ws", "app", 4).await.unwrap();
    assert_eq!(files[0].patch.as_deref(), Some("@@ -1 +1 @@\n-x\n+y\n"));
    assert_eq!(
        (
            files[1].path.as_str(),
            files[1].previous_path.as_deref(),
            files[1].patch.as_deref()
        ),
        ("new.rs", Some("old.rs"), None)
    );
    let commits = bb.pull_commits("ws", "app", 4).await.unwrap();
    assert_eq!(
        (
            commits[0].sha.as_str(),
            commits[1].summary.as_str(),
            commits[1].author.as_str()
        ),
        ("c1", "Second", "Ann")
    );
    let reviews = bb.reviews("ws", "app", 4).await.unwrap();
    assert_eq!((reviews.len(), reviews[0].author.as_str()), (1, "bob"));
    let checks = bb.checks("ws", "app", "abc123").await.unwrap();
    assert_eq!(
        (checks[0].name.as_str(), checks[0].state),
        ("Pipeline", CheckState::Failure)
    );
    let comments = bb.comments("ws", "app", 4).await.unwrap();
    assert_eq!(comments.iter().map(|c| c.id).collect::<Vec<_>>(), [1, 5]);
    let lines = bb.review_comments("ws", "app", 4).await.unwrap();
    assert_eq!(
        lines
            .iter()
            .map(|c| (c.id, c.thread.as_str()))
            .collect::<Vec<_>>(),
        [(2, "2"), (3, "2")]
    );
    // Basic auth with the account's email.
    let auth = server.seen.lock().unwrap()[0].1.clone().unwrap();
    assert!(auth.starts_with("Basic "), "{auth}");
}

#[tokio::test]
async fn acts_on_pull_requests() {
    let server = serve(vec![
        (
            &*format!("POST {R}/pullrequests/4/merge"),
            ok(pr(4, "MERGED")),
        ),
        (
            &*format!("POST {R}/pullrequests/4/decline"),
            ok(pr(4, "DECLINED")),
        ),
        (
            &*format!("POST {R}/pullrequests/4/request-changes"),
            ok(json!({})),
        ),
        (
            &*format!("POST {R}/pullrequests/4/comments"),
            ok(comment(7, "x", json!({"path": "a.rs", "from": 2}), None)),
        ),
        (
            &*format!("DELETE {R}/refs/branches/feature"),
            vec![(204, String::new())],
        ),
    ]);
    let bb = client(&server.url);
    let m = MergeRequest {
        method: MergeMethod::Squash,
        title: "T".into(),
        message: String::new(),
        sha: String::new(),
    };
    bb.merge_pull("ws", "app", 4, &m).await.unwrap();
    assert_eq!(
        bb.set_pull_open("ws", "app", 4, false).await.unwrap().state,
        "closed"
    );
    assert!(matches!(
        bb.set_pull_open("ws", "app", 4, true).await,
        Err(HostingError::Unsupported(_))
    ));
    bb.submit_review("ws", "app", 4, ReviewEvent::RequestChanges, "Please fix")
        .await
        .unwrap();
    let c = bb
        .add_review_comment(
            "ws",
            "app",
            4,
            "abc",
            &NewReviewComment {
                body: "x".into(),
                path: "a.rs".into(),
                old_path: None,
                line: 2,
                side: "LEFT".into(),
                other_line: None,
            },
        )
        .await
        .unwrap();
    assert_eq!(
        (c.line, c.side.as_str(), c.thread.as_str()),
        (Some(2), "LEFT", "7")
    );
    bb.reply_review_comment("ws", "app", 4, "7", "y")
        .await
        .unwrap();
    bb.delete_branch("ws", "app", "feature").await.unwrap();

    let seen = server.seen.lock().unwrap();
    let bodies: Vec<serde_json::Value> = seen
        .iter()
        .filter(|(k, _, b)| k == &format!("POST {R}/pullrequests/4/comments") && !b.is_empty())
        .map(|(_, _, b)| serde_json::from_str(b).unwrap())
        .collect();
    // The review summary, the line comment, the reply.
    assert_eq!(bodies[0]["content"]["raw"], "Please fix");
    assert_eq!(bodies[1]["inline"], json!({"path": "a.rs", "from": 2}));
    assert_eq!(bodies[2]["parent"], json!({"id": 7}));
    let merge: serde_json::Value = serde_json::from_str(
        &seen
            .iter()
            .find(|(k, _, _)| k.ends_with("/merge"))
            .unwrap()
            .2,
    )
    .unwrap();
    assert_eq!(
        (merge["merge_strategy"].clone(), merge["message"].clone()),
        (json!("squash"), json!("T"))
    );
}
