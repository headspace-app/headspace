//! Status, partial staging, discarding, commits and stashes on real repositories.

use std::path::Path;
use std::process::Command;

use headspace_git::{
    DiffOptions, FileStatus, LineAction, LineKind, LineRef, Repository, Side, cli::Git,
};

/// Runs git with line endings left alone, whatever the system config says (Git for Windows
/// turns `core.autocrlf` on), and makes new repositories keep it that way.
fn git(dir: &Path, args: &[&str]) -> String {
    let out = Command::new("git")
        .args(["-c", "core.autocrlf=false"])
        .args(["-c", "user.name=Test", "-c", "user.email=test@example.com"])
        .args([
            "-c",
            "init.defaultBranch=main",
            "-c",
            "commit.gpgsign=false",
        ])
        .args(args)
        .current_dir(dir)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    // New repositories (and clones) keep line endings as written, so later commands that
    // check out files (switch, stash, merge) don't convert them either.
    if args.first() == Some(&"init") && !args.contains(&"--bare") {
        git(dir, &["config", "core.autocrlf", "false"]);
    }
    String::from_utf8_lossy(&out.stdout).into_owned()
}

fn write(dir: &Path, path: &str, text: &str) {
    let p = dir.join(path);
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, text).unwrap();
}

fn read(dir: &Path, path: &str) -> String {
    std::fs::read_to_string(dir.join(path)).unwrap()
}

/// The index version of a file.
fn staged(dir: &Path, path: &str) -> String {
    git(dir, &["show", &format!(":{path}")])
}

/// `TEN` with line `n` (1-based) replaced, or removed when `with` is `None`.
fn edit(n: usize, with: Option<&str>) -> String {
    edit_in(TEN, n, with)
}

fn edit_in(text: &str, n: usize, with: Option<&str>) -> String {
    text.lines()
        .enumerate()
        .filter_map(|(i, l)| if i + 1 == n { with } else { Some(l) })
        .map(|l| format!("{l}\n"))
        .collect()
}

const TEN: &str = "1\n2\n3\n4\n5\n6\n7\n8\n9\n10\n11\n12\n13\n14\n15\n16\n17\n18\n19\n20\n";

/// A repo whose `a.txt` (lines 1–20) is committed, with local identity for commits.
fn repo() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    git(d, &["init", "-q"]);
    git(d, &["config", "user.name", "Test"]);
    git(d, &["config", "user.email", "test@example.com"]);
    git(d, &["config", "commit.gpgsign", "false"]);
    write(d, "a.txt", TEN);
    git(d, &["add", "."]);
    git(d, &["commit", "-qm", "initial"]);
    dir
}

fn add(line: u32) -> LineRef {
    LineRef {
        kind: LineKind::Added,
        line,
    }
}
fn del(line: u32) -> LineRef {
    LineRef {
        kind: LineKind::Deleted,
        line,
    }
}

fn apply(repo: &Repository, dir: &Path, path: &str, action: LineAction, lines: &[LineRef]) {
    let patch = repo
        .partial_patch(path, action, lines)
        .unwrap()
        .expect("patch");
    let cached = action != LineAction::Discard;
    let reverse = action != LineAction::Stage;
    Git::default()
        .apply(dir, &patch, cached, reverse)
        .unwrap_or_else(|e| panic!("{e}\n{}", String::from_utf8_lossy(&patch)));
}

#[test]
fn status_lists_staged_unstaged_and_untracked() {
    let dir = repo();
    let d = dir.path();
    write(d, "a.txt", &edit(2, Some("two")));
    write(d, "new.txt", "new\n");
    write(d, "b.txt", "b\n");
    git(d, &["add", "b.txt"]);
    let r = Repository::open(d).unwrap();
    let s = r.status().unwrap();
    let unstaged: Vec<_> = s
        .unstaged
        .iter()
        .map(|f| (f.path.as_str(), f.status))
        .collect();
    assert_eq!(
        unstaged,
        [
            ("a.txt", FileStatus::Modified),
            ("new.txt", FileStatus::Untracked)
        ]
    );
    let staged: Vec<_> = s
        .staged
        .iter()
        .map(|f| (f.path.as_str(), f.status))
        .collect();
    assert_eq!(staged, [("b.txt", FileStatus::Added)]);

    let diff = r
        .working_diff("new.txt", false, DiffOptions::default())
        .unwrap();
    assert_eq!(diff.status, FileStatus::Untracked);
    assert_eq!(diff.hunks[0].lines[0].text, "new");
    assert_eq!(
        r.working_bytes("a.txt", false, Side::Old).unwrap(),
        TEN.as_bytes()
    );
    assert_eq!(r.working_bytes("b.txt", true, Side::New).unwrap(), b"b\n");
}

#[test]
fn stage_unstage_and_discard_single_lines() {
    let dir = repo();
    let d = dir.path();
    // Change line 2 and line 18: two separate hunks.
    let edited = edit_in(&edit(2, Some("two")), 18, Some("eighteen"));
    let eighteen = edit(18, Some("eighteen"));
    write(d, "a.txt", &edited);
    let r = Repository::open(d).unwrap();

    // Stage only the second change.
    apply(&r, d, "a.txt", LineAction::Stage, &[del(18), add(18)]);
    assert_eq!(staged(d, "a.txt"), eighteen);
    assert_eq!(read(d, "a.txt"), edited, "working copy untouched");

    // Stage just the deletion of line 2 (its replacement stays unstaged).
    apply(&r, d, "a.txt", LineAction::Stage, &[del(2)]);
    assert_eq!(staged(d, "a.txt"), edit_in(&eighteen, 2, None));

    // Unstage it again.
    apply(&r, d, "a.txt", LineAction::Unstage, &[del(2)]);
    assert_eq!(staged(d, "a.txt"), eighteen);

    // Discard the unstaged change to line 2; the staged one remains.
    apply(&r, d, "a.txt", LineAction::Discard, &[del(2), add(2)]);
    assert_eq!(read(d, "a.txt"), eighteen);
    let s = r.status().unwrap();
    assert!(s.unstaged.is_empty());
    assert_eq!(s.staged.len(), 1);
}

#[test]
fn stage_part_of_a_new_file() {
    let dir = repo();
    let d = dir.path();
    write(d, "new.txt", "keep\nskip\n");
    let r = Repository::open(d).unwrap();
    apply(&r, d, "new.txt", LineAction::Stage, &[add(1)]);
    assert_eq!(staged(d, "new.txt"), "keep\n");
    let s = r.status().unwrap();
    assert_eq!(s.staged[0].status, FileStatus::Added);
    assert_eq!(s.unstaged[0].status, FileStatus::Modified);
}

#[test]
fn file_without_final_newline() {
    let dir = repo();
    let d = dir.path();
    write(d, "a.txt", &format!("{}21", TEN));
    let r = Repository::open(d).unwrap();
    apply(&r, d, "a.txt", LineAction::Stage, &[add(21)]);
    assert_eq!(staged(d, "a.txt"), format!("{TEN}21"));
}

#[test]
fn stale_selection_gives_no_patch() {
    let dir = repo();
    let d = dir.path();
    write(d, "a.txt", &edit(2, Some("two")));
    let r = Repository::open(d).unwrap();
    assert!(
        r.partial_patch("a.txt", LineAction::Stage, &[add(15)])
            .unwrap()
            .is_none()
    );
}

#[test]
fn whole_files_commit_amend_and_stash() {
    let dir = repo();
    let d = dir.path();
    let g = Git::default();
    write(d, "a.txt", "changed\n");
    write(d, "new.txt", "new\n");
    g.stage(d, &["a.txt".into(), "new.txt".into()]).unwrap();
    let r = Repository::open(d).unwrap();
    assert_eq!(r.status().unwrap().staged.len(), 2);
    g.unstage(d, &["new.txt".into()], true).unwrap();
    assert_eq!(r.status().unwrap().staged.len(), 1);

    g.commit(d, "Second\n\nBody", false).unwrap();
    assert_eq!(r.head_message().unwrap(), "Second\n\nBody");
    g.commit(d, "Second, amended", true).unwrap();
    assert_eq!(r.head_message().unwrap(), "Second, amended");
    assert_eq!(git(d, &["rev-list", "--count", "HEAD"]).trim(), "2");

    // Untracked new.txt and a change to a.txt go into a stash and come back.
    write(d, "a.txt", "stashed\n");
    g.stash_push(d, "wip", true, false).unwrap();
    assert!(r.status().unwrap().unstaged.is_empty());
    let mut r = Repository::open(d).unwrap();
    let wip = r.refs().unwrap().stashes[0].clone();
    assert_eq!(wip.message, "On main: wip");
    // Another stash pushed since the list was read: the same stash is still found.
    write(d, "a.txt", "other\n");
    g.stash_push(d, "other", false, false).unwrap();
    g.stash_apply(d, 0, &wip.oid, false).unwrap();
    assert_eq!(read(d, "a.txt"), "stashed\n");
    g.stash_drop(d, 0, &wip.oid).unwrap();
    assert!(g.stash_drop(d, 0, &wip.oid).is_err());
    git(d, &["checkout", "--", "."]);
    git(d, &["clean", "-fdq"]);
    let other = r.refs().unwrap().stashes[0].clone();
    g.stash_drop(d, 0, &other.oid).unwrap();
    assert!(r.refs().unwrap().stashes.is_empty());

    g.restore_worktree(d, &["a.txt".into()]).unwrap();
    assert_eq!(read(d, "a.txt"), "changed\n");
}

#[test]
fn failed_commit_reports_gits_message() {
    let dir = repo();
    let err = Git::default()
        .commit(dir.path(), "nothing staged", false)
        .unwrap_err();
    assert!(err.to_string().contains("nothing"), "{err}");
}

#[test]
fn unstage_without_commits() {
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    git(d, &["init", "-q"]);
    write(d, "x.txt", "x\n");
    let g = Git::default();
    g.stage(d, &["x.txt".into()]).unwrap();
    let r = Repository::open(d).unwrap();
    assert_eq!(r.status().unwrap().staged.len(), 1);
    g.unstage(d, &["x.txt".into()], false).unwrap();
    assert!(r.status().unwrap().staged.is_empty());
    assert_eq!(
        r.working_diff("x.txt", false, DiffOptions::default())
            .unwrap()
            .status,
        FileStatus::Untracked
    );
}

#[test]
fn switch_branch_checks_out_and_reports_errors() {
    let dir = repo();
    let d = dir.path();
    git(d, &["branch", "feature"]);
    let g = Git::default();
    g.switch_branch(d, "feature").unwrap();
    assert_eq!(git(d, &["branch", "--show-current"]).trim(), "feature");
    g.switch_branch(d, "main").unwrap();
    assert_eq!(git(d, &["branch", "--show-current"]).trim(), "main");
    assert!(g.switch_branch(d, "no-such-branch").is_err());
    assert!(g.switch_branch(d, "--detach").is_err());
}

#[test]
fn recent_messages_are_yours_newest_first() {
    let dir = repo();
    let d = dir.path();
    let commit = |file: &str, message: &str, email: &str| {
        write(d, file, message);
        git(d, &["add", "."]);
        git(
            d,
            &[
                "-c",
                &format!("user.email={email}"),
                "commit",
                "-qm",
                message,
            ],
        );
    };
    commit("b.txt", "Fix the build\n\nDetails here", "TEST@example.com");
    commit("c.txt", "Someone else's change", "other@example.com");
    commit("d.txt", "Fix the build\n\nDetails here", "test@example.com");
    commit("e.txt", "Add e", "test@example.com");

    let r = Repository::open(d).unwrap();
    assert_eq!(
        r.recent_messages(20).unwrap(),
        ["Add e", "Fix the build\n\nDetails here", "initial"]
    );
    assert_eq!(r.recent_messages(1).unwrap(), ["Add e"]);
}

#[test]
fn staging_lines_after_a_last_line_without_newline() {
    let dir = repo();
    let d = dir.path();
    write(d, "b.txt", "a\nb");
    git(d, &["add", "b.txt"]);
    git(d, &["commit", "-qm", "no newline"]);
    write(d, "b.txt", "a\nb\nc\n");
    // Line 3 (`c`) alone: `b` gets its newline too, instead of `bc`.
    let r = Repository::open(d).unwrap();
    apply(&r, d, "b.txt", LineAction::Stage, &[add(3)]);
    assert_eq!(staged(d, "b.txt"), "a\nb\nc\n");
    // Unstaging just `c` keeps the newline change staged.
    let r = Repository::open(d).unwrap();
    apply(&r, d, "b.txt", LineAction::Unstage, &[add(3)]);
    assert_eq!(staged(d, "b.txt"), "a\nb\n");
    // Only the newline change (`b` again): no `bb`.
    git(d, &["reset", "-q", "--", "b.txt"]);
    let r = Repository::open(d).unwrap();
    apply(&r, d, "b.txt", LineAction::Stage, &[add(2)]);
    assert_eq!(staged(d, "b.txt"), "a\nb\n");
}

#[test]
fn staging_lines_keeps_bytes_that_are_not_utf8() {
    let dir = repo();
    let d = dir.path();
    let mut text = TEN.as_bytes().to_vec();
    text.extend_from_slice(b"caf\xe9\n");
    std::fs::write(d.join("a.txt"), &text).unwrap();
    let r = Repository::open(d).unwrap();
    apply(&r, d, "a.txt", LineAction::Stage, &[add(21)]);
    let out = Command::new("git")
        .current_dir(d)
        .args(["show", ":a.txt"])
        .output()
        .unwrap();
    assert_eq!(out.stdout, text);
}

#[test]
fn staging_lines_in_a_file_with_a_tab_in_its_name() {
    let dir = repo();
    let d = dir.path();
    if std::fs::write(d.join("tab\there.txt"), "x\n").is_err() {
        return; // Not allowed in names on this system.
    }
    git(d, &["add", "."]);
    git(d, &["commit", "-qm", "tab"]);
    std::fs::write(d.join("tab\there.txt"), "x\ny\n").unwrap();
    let r = Repository::open(d).unwrap();
    apply(&r, d, "tab\there.txt", LineAction::Stage, &[add(2)]);
    assert_eq!(staged(d, "tab\there.txt"), "x\ny\n");
}

#[test]
fn messages_keep_lines_starting_with_a_hash() {
    let dir = repo();
    let d = dir.path();
    write(d, "a.txt", &edit(1, Some("one")));
    git(d, &["add", "."]);
    let g = Git::default();
    g.commit(
        d,
        "Fix the login\n\n#123 is the issue\n# and this stays\n",
        false,
    )
    .unwrap();
    assert_eq!(
        git(d, &["log", "-1", "--format=%B"]).trim_end(),
        "Fix the login\n\n#123 is the issue\n# and this stays"
    );
    g.create_tag(d, "v1", "HEAD", Some("#1 release")).unwrap();
    assert_eq!(
        git(d, &["tag", "-l", "--format=%(contents)", "v1"]).trim_end(),
        "#1 release"
    );
}
