//! Branches, remotes, merges, rebases, conflicts and tags against real repositories, with a
//! local bare repository standing in for the server.

use std::path::Path;
use std::process::Command;

use headspace_git::cli::{Git, Outcome};
use headspace_git::{
    MergeMode, Progress, PullMode, PullSource, PushOptions, Repository, SideChange,
};

/// Runs git with line endings left alone, whatever the system config says (Git for Windows
/// turns `core.autocrlf` on), and makes new repositories keep it that way.
fn git(dir: &Path, args: &[&str]) -> String {
    let out = Command::new("git")
        .args(["-c", "core.autocrlf=false"])
        .args(["-c", "init.defaultBranch=main"])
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
    std::fs::write(dir.join(path), text).unwrap();
}

fn identity(d: &Path) {
    git(d, &["config", "user.name", "Test"]);
    git(d, &["config", "user.email", "test@example.com"]);
    git(d, &["config", "commit.gpgsign", "false"]);
    git(d, &["config", "tag.gpgsign", "false"]);
}

fn commit(d: &Path, file: &str, text: &str, message: &str) {
    write(d, file, text);
    git(d, &["add", "."]);
    git(d, &["commit", "-qm", message]);
}

/// A repository with one commit (`a.txt`).
fn repo() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    git(dir.path(), &["init", "-q"]);
    identity(dir.path());
    commit(dir.path(), "a.txt", "one\n", "initial");
    dir
}

/// A bare "server" and two clones of it (`main` pushed from the first).
struct Remote {
    _root: tempfile::TempDir,
    server: std::path::PathBuf,
    a: std::path::PathBuf,
    b: std::path::PathBuf,
}

fn remote() -> Remote {
    let root = tempfile::tempdir().unwrap();
    let server = root.path().join("server.git");
    let a = root.path().join("a");
    let b = root.path().join("b");
    git(root.path(), &["init", "-q", "--bare", "server.git"]);
    std::fs::create_dir(&a).unwrap();
    git(&a, &["init", "-q"]);
    identity(&a);
    commit(&a, "a.txt", "one\n", "initial");
    git(&a, &["remote", "add", "origin", server.to_str().unwrap()]);
    git(&a, &["push", "-q", "-u", "origin", "main"]);
    git(
        root.path(),
        &[
            "clone",
            "-q",
            "-c",
            "core.autocrlf=false",
            server.to_str().unwrap(),
            "b",
        ],
    );
    identity(&b);
    Remote {
        _root: root,
        server,
        a,
        b,
    }
}

fn quiet<T>(f: impl FnOnce(Progress) -> T) -> (T, Vec<String>) {
    let mut lines = Vec::new();
    let r = f(Progress {
        line: &mut |l| lines.push(l.to_owned()),
        started: &mut |_| {},
    });
    (r, lines)
}

fn push_opts(branch: &str, upstream: bool) -> PushOptions {
    PushOptions {
        remote: "origin".into(),
        branch: branch.into(),
        remote_branch: branch.into(),
        set_upstream: upstream,
        force: false,
        tags: false,
    }
}

fn head(d: &Path) -> String {
    git(d, &["rev-parse", "HEAD"]).trim().to_owned()
}

#[test]
fn push_fetch_and_pull() {
    let r = remote();
    let g = Git::default();
    commit(&r.a, "a.txt", "two\n", "second");
    let (res, lines) = quiet(|p| g.push(&r.a, &push_opts("main", false), p));
    res.unwrap();
    assert!(
        lines.iter().any(|l| l.contains("main -> main")),
        "{lines:?}"
    );

    // b is behind by one after fetching, and pulls it (fast-forward only).
    quiet(|p| g.fetch(&r.b, None, true, false, p)).0.unwrap();
    let repo = Repository::open(&r.b).unwrap();
    assert_eq!(repo.info().unwrap().head.behind, 1);
    let out = quiet(|p| g.pull(&r.b, None, PullMode::FastForwardOnly, false, p))
        .0
        .unwrap();
    assert_eq!(out, Outcome::Done);
    assert_eq!(head(&r.b), head(&r.a));

    // A new branch is pushed with an upstream.
    g.create_branch(&r.b, "feature", None, true).unwrap();
    commit(&r.b, "b.txt", "b\n", "feature work");
    quiet(|p| g.push(&r.b, &push_opts("feature", true), p))
        .0
        .unwrap();
    let refs = Repository::open(&r.b).unwrap().refs().unwrap();
    let feature = refs.branches.iter().find(|b| b.name == "feature").unwrap();
    assert_eq!(feature.upstream.as_deref(), Some("origin/feature"));
    assert_eq!(feature.last.as_ref().unwrap().summary, "feature work");
    assert!(git(&r.server, &["branch"]).contains("feature"));

    // Deleting it on the remote.
    quiet(|p| g.push_refs(&r.b, "origin", &["refs/heads/feature".into()], true, p))
        .0
        .unwrap();
    assert!(!git(&r.server, &["branch"]).contains("feature"));
}

#[test]
fn rejected_push_reports_why() {
    let r = remote();
    let g = Git::default();
    commit(&r.a, "a.txt", "from a\n", "a");
    quiet(|p| g.push(&r.a, &push_opts("main", false), p))
        .0
        .unwrap();
    commit(&r.b, "a.txt", "from b\n", "b");
    let err = quiet(|p| g.push(&r.b, &push_opts("main", false), p))
        .0
        .unwrap_err();
    let msg = err.to_string();
    assert!(msg.contains("rejected"), "{msg}");
    assert!(!msg.contains('%'), "{msg}");

    // Pulling with a merge then has conflicts, which are an outcome, not an error.
    let out = quiet(|p| g.pull(&r.b, None, PullMode::Merge, false, p))
        .0
        .unwrap();
    assert_eq!(out, Outcome::Conflicts);
    let op = Repository::open(&r.b)
        .unwrap()
        .operation()
        .unwrap()
        .unwrap();
    assert_eq!(op.state, "merge");
    g.abort_operation(&r.b, "merge").unwrap();
    assert!(
        Repository::open(&r.b)
            .unwrap()
            .operation()
            .unwrap()
            .is_none()
    );
}

#[test]
fn branches_create_rename_delete_and_track() {
    let r = remote();
    let g = Git::default();
    let d = &r.b;
    g.create_branch(d, "topic", Some("main"), false).unwrap();
    g.rename_branch(d, "topic", "topic2").unwrap();
    g.switch_branch(d, "topic2").unwrap();
    commit(d, "t.txt", "t\n", "topic");
    g.switch_branch(d, "main").unwrap();
    // Not merged: refused without force.
    let err = g.delete_branch(d, "topic2", false).unwrap_err();
    assert!(err.to_string().contains("not fully merged"), "{err}");
    g.delete_branch(d, "topic2", true).unwrap();

    // A branch made from a remote branch tracks it; the upstream can be removed.
    g.create_branch(d, "local-main", Some("origin/main"), false)
        .unwrap();
    let refs = Repository::open(d).unwrap().refs().unwrap();
    let b = refs
        .branches
        .iter()
        .find(|b| b.name == "local-main")
        .unwrap();
    assert_eq!(b.upstream.as_deref(), Some("origin/main"));
    g.set_upstream(d, "local-main", None).unwrap();
    g.set_upstream(d, "local-main", Some("origin/main"))
        .unwrap();

    g.switch_detached(d, "origin/main").unwrap();
    assert!(Repository::open(d).unwrap().info().unwrap().head.detached);
    assert!(g.create_branch(d, "--force", None, false).is_err());
}

#[test]
fn switch_carries_local_changes_across() {
    let dir = repo();
    let d = dir.path();
    let g = Git::default();
    g.create_branch(d, "other", None, false).unwrap();
    g.switch_branch(d, "other").unwrap();
    commit(d, "a.txt", "one\nother\n", "other");
    g.switch_branch(d, "main").unwrap();
    // A change git can carry over with the stash, but not with a plain switch.
    write(d, "a.txt", "local\none\n");
    write(d, "new.txt", "untracked\n");
    assert!(g.switch_branch(d, "other").is_err());
    g.switch_stashing(d, "other").unwrap();
    assert_eq!(
        std::fs::read_to_string(d.join("a.txt")).unwrap(),
        "local\none\nother\n"
    );
    assert!(d.join("new.txt").exists());
    assert!(
        Repository::open(d)
            .unwrap()
            .refs()
            .unwrap()
            .stashes
            .is_empty()
    );

    // Nothing to stash: an existing stash must not be popped.
    git(d, &["stash", "push", "-q", "-u"]);
    g.switch_stashing(d, "main").unwrap();
    assert_eq!(
        Repository::open(d).unwrap().refs().unwrap().stashes.len(),
        1
    );
}

#[test]
fn merge_conflict_resolved_by_taking_a_side() {
    let dir = repo();
    let d = dir.path();
    let g = Git::default();
    g.create_branch(d, "feature", None, true).unwrap();
    commit(d, "a.txt", "feature\n", "feature change");
    commit(d, "gone.txt", "x\n", "add gone");
    g.switch_branch(d, "main").unwrap();
    commit(d, "a.txt", "main\n", "main change");
    commit(d, "gone.txt", "y\n", "add gone differently");

    assert_eq!(
        g.merge(d, "feature", MergeMode::Default).unwrap(),
        Outcome::Conflicts
    );
    let repo = Repository::open(d).unwrap();
    let op = repo.operation().unwrap().unwrap();
    assert_eq!(
        (op.state, op.ours.as_str(), op.theirs.as_str()),
        ("merge", "main", "feature")
    );
    assert!(op.message.unwrap().starts_with("Merge branch 'feature'"));
    let sides = repo.conflict_sides("a.txt").unwrap();
    assert_eq!(
        (sides.ours, sides.theirs),
        (SideChange::Modified, SideChange::Modified)
    );
    assert_eq!(
        repo.conflict_sides("gone.txt").unwrap().ours,
        SideChange::Added
    );

    g.take_side(d, "a.txt", false, true).unwrap();
    g.take_side(d, "gone.txt", true, true).unwrap();
    assert_eq!(
        std::fs::read_to_string(d.join("a.txt")).unwrap(),
        "feature\n"
    );
    assert!(repo.status().unwrap().unstaged.is_empty());
    g.commit(d, "Merge feature", false).unwrap();
    assert_eq!(
        git(d, &["rev-list", "--parents", "-n1", "HEAD"])
            .split_whitespace()
            .count(),
        3
    );
}

#[test]
fn merge_modes() {
    let dir = repo();
    let d = dir.path();
    let g = Git::default();
    g.create_branch(d, "ff", None, true).unwrap();
    commit(d, "b.txt", "b\n", "ff work");
    g.switch_branch(d, "main").unwrap();
    assert_eq!(
        g.merge(d, "ff", MergeMode::NoFastForward).unwrap(),
        Outcome::Done
    );
    assert_eq!(git(d, &["rev-list", "--count", "HEAD"]).trim(), "3");

    g.create_branch(d, "sq", None, true).unwrap();
    commit(d, "c.txt", "c\n", "squash me");
    g.switch_branch(d, "main").unwrap();
    g.merge(d, "sq", MergeMode::Squash).unwrap();
    let s = Repository::open(d).unwrap().status().unwrap();
    assert_eq!(s.staged.len(), 1, "squash stages without committing");
}

#[test]
fn rebase_conflict_continue() {
    let dir = repo();
    let d = dir.path();
    let g = Git::default();
    g.create_branch(d, "feature", None, true).unwrap();
    commit(d, "a.txt", "feature\n", "feature change");
    commit(d, "f.txt", "f\n", "feature file");
    g.switch_branch(d, "main").unwrap();
    commit(d, "a.txt", "main\n", "main change");
    g.switch_branch(d, "feature").unwrap();

    assert_eq!(
        g.rebase(d, "main", false, false).unwrap(),
        Outcome::Conflicts
    );
    let repo = Repository::open(d).unwrap();
    let op = repo.operation().unwrap().unwrap();
    assert_eq!(op.state, "rebase");
    assert_eq!((op.ours.as_str(), op.theirs.as_str()), ("main", "feature"));
    assert_eq!(op.step, Some((1, 2)));

    // During a rebase "theirs" is the commit being replayed.
    g.take_side(d, "a.txt", false, true).unwrap();
    assert_eq!(g.continue_operation(d, "rebase").unwrap(), Outcome::Done);
    assert!(repo.operation().unwrap().is_none());
    assert_eq!(
        git(d, &["log", "--format=%s", "-3"]),
        "feature file\nfeature change\nmain change\n"
    );
}

#[test]
fn tags_and_remotes() {
    let r = remote();
    let g = Git::default();
    let d = &r.b;
    g.create_tag(d, "v1", "HEAD", Some("First release"))
        .unwrap();
    g.create_tag(d, "light", "HEAD", None).unwrap();
    assert_eq!(git(d, &["cat-file", "-t", "v1"]).trim(), "tag");
    assert_eq!(git(d, &["cat-file", "-t", "light"]).trim(), "commit");
    quiet(|p| g.push_refs(d, "origin", &["refs/tags/v1".into()], false, p))
        .0
        .unwrap();
    assert!(git(&r.server, &["tag"]).contains("v1"));
    quiet(|p| g.push_refs(d, "origin", &["refs/tags/v1".into()], true, p))
        .0
        .unwrap();
    assert!(!git(&r.server, &["tag"]).contains("v1"));
    g.delete_tag(d, "light").unwrap();

    let url = r.server.to_str().unwrap();
    g.add_remote(d, "mirror", url).unwrap();
    g.edit_remote(d, "mirror", "backup", "/elsewhere.git")
        .unwrap();
    let refs = Repository::open(d).unwrap().refs().unwrap();
    let backup = refs.remotes.iter().find(|x| x.name == "backup").unwrap();
    assert_eq!(backup.url.as_deref(), Some("/elsewhere.git"));
    g.remove_remote(d, "backup").unwrap();
    assert!(g.add_remote(d, "-x", url).is_err());
    let _ = &r.a;
}

fn branch(d: &Path) -> String {
    git(d, &["branch", "--show-current"]).trim().to_owned()
}

#[test]
fn checks_out_pull_requests() {
    let r = remote();
    let g = Git::new(None);
    // A branch on the server (same-repository pull request).
    git(&r.a, &["switch", "-q", "-c", "feature"]);
    commit(&r.a, "f.txt", "f\n", "feature work");
    git(&r.a, &["push", "-q", "origin", "feature"]);
    // A fork's pull request: only refs/pull/7/head on the server.
    git(&r.a, &["switch", "-q", "-c", "fork-work", "main"]);
    commit(&r.a, "k.txt", "k\n", "fork work");
    git(
        &r.a,
        &["push", "-q", "origin", "fork-work:refs/pull/7/head"],
    );
    git(&r.a, &["switch", "-q", "main"]);

    let (done, _) = quiet(|p| {
        g.checkout_pull(
            &r.b,
            PullSource::Branch {
                remote: "origin",
                head: "feature",
            },
            "feature",
            p,
        )
    });
    assert!(done.unwrap());
    assert_eq!(branch(&r.b), "feature");
    assert_eq!(
        git(&r.b, &["rev-parse", "--abbrev-ref", "feature@{upstream}"]).trim(),
        "origin/feature"
    );

    let (done, _) = quiet(|p| g.checkout_pull(&r.b, PULL_7, "pr-7", p));
    assert!(done.unwrap());
    assert_eq!(branch(&r.b), "pr-7");
    assert!(r.b.join("k.txt").exists());

    // New commits on the pull request fast-forward the existing branch.
    git(&r.a, &["switch", "-q", "fork-work"]);
    commit(&r.a, "k.txt", "k2\n", "more fork work");
    git(
        &r.a,
        &["push", "-q", "origin", "fork-work:refs/pull/7/head"],
    );
    git(&r.b, &["switch", "-q", "main"]);
    let (done, _) = quiet(|p| g.checkout_pull(&r.b, PULL_7, "pr-7", p));
    assert!(done.unwrap());
    assert_eq!(std::fs::read_to_string(r.b.join("k.txt")).unwrap(), "k2\n");

    // A local commit of its own while the pull request moved on: switched to, not moved.
    commit(&r.b, "mine.txt", "m\n", "mine");
    git(&r.b, &["switch", "-q", "main"]);
    commit(&r.a, "k.txt", "k3\n", "even more fork work");
    git(
        &r.a,
        &["push", "-q", "origin", "fork-work:refs/pull/7/head"],
    );
    let (done, _) = quiet(|p| g.checkout_pull(&r.b, PULL_7, "pr-7", p));
    assert!(!done.unwrap());
    assert_eq!(branch(&r.b), "pr-7");
    assert!(r.b.join("mine.txt").exists());

    let (bad, _) = quiet(|p| g.checkout_pull(&r.b, PULL_9, "-x", p));
    assert!(bad.is_err());
}

const PULL_7: PullSource = PullSource::Ref {
    from: "origin",
    refname: "refs/pull/7/head",
};
const PULL_9: PullSource = PullSource::Ref {
    from: "origin",
    refname: "refs/pull/9/head",
};

#[test]
fn fast_forward_a_branch_without_checking_it_out() {
    let dir = repo();
    let d = dir.path();
    let g = Git::default();
    git(d, &["branch", "behind"]);
    commit(d, "x.txt", "x\n", "ahead");
    let tip = git(d, &["rev-parse", "main"]);

    // Not checked out: only the ref moves.
    g.fast_forward_branch(d, "behind", "main").unwrap();
    assert_eq!(git(d, &["rev-parse", "behind"]), tip);
    assert_eq!(git(d, &["symbolic-ref", "--short", "HEAD"]).trim(), "main");

    // Diverged: refused, nothing moves.
    git(d, &["switch", "-qc", "side", "HEAD~1"]);
    commit(d, "y.txt", "y\n", "side");
    git(d, &["switch", "-q", "main"]);
    let side = git(d, &["rev-parse", "side"]);
    assert!(g.fast_forward_branch(d, "side", "main").is_err());
    assert_eq!(git(d, &["rev-parse", "side"]), side);

    // Checked out: a real fast-forward merge that updates the files.
    git(d, &["switch", "-qc", "old", "HEAD~1"]);
    g.fast_forward_branch(d, "old", "main").unwrap();
    assert_eq!(git(d, &["rev-parse", "old"]), tip);
    assert!(d.join("x.txt").exists());
}

#[test]
fn binary_conflicts_keep_both_or_use_a_file() {
    let dir = repo();
    let d = dir.path();
    let g = Git::default();
    let png = |b: u8| vec![0x89, b'P', b'N', b'G', 0, b];
    std::fs::write(d.join("logo.png"), png(1)).unwrap();
    std::fs::write(d.join("icon.png"), png(1)).unwrap();
    git(d, &["add", "."]);
    git(d, &["commit", "-qm", "images"]);
    git(d, &["switch", "-qc", "other"]);
    std::fs::write(d.join("logo.png"), png(3)).unwrap();
    std::fs::write(d.join("icon.png"), png(3)).unwrap();
    git(d, &["commit", "-qam", "theirs"]);
    git(d, &["switch", "-q", "main"]);
    std::fs::write(d.join("logo.png"), png(2)).unwrap();
    std::fs::write(d.join("icon.png"), png(2)).unwrap();
    git(d, &["commit", "-qam", "ours"]);
    let _ = Command::new("git")
        .args(["merge", "-q", "other"])
        .current_dir(d)
        .output();

    let r = Repository::open(d).unwrap();
    assert_eq!(r.conflict_bytes("logo.png", true).unwrap(), Some(png(2)));
    let theirs = r.conflict_bytes("logo.png", false).unwrap().unwrap();
    assert_eq!(theirs, png(3));

    let other = g.keep_both(d, "logo.png").unwrap();
    assert_eq!(other, "logo (theirs).png");
    assert_eq!(std::fs::read(d.join("logo.png")).unwrap(), png(2));
    assert_eq!(std::fs::read(d.join(&other)).unwrap(), png(3));

    let merged = d.join("merged.bin");
    std::fs::write(&merged, png(9)).unwrap();
    g.resolve_with_file(d, "icon.png", &merged).unwrap();
    assert_eq!(std::fs::read(d.join("icon.png")).unwrap(), png(9));

    // Both resolved and staged, the new file too (logo.png is as it was on our side).
    let status = git(
        d,
        &[
            "status",
            "--porcelain",
            "--",
            "logo.png",
            "icon.png",
            "logo (theirs).png",
        ],
    );
    assert_eq!(status, "M  icon.png\nA  \"logo (theirs).png\"\n");
    assert_eq!(git(d, &["diff", "--name-only", "--diff-filter=U"]), "");
}

#[test]
fn force_push_refuses_commits_only_fetched() {
    let r = remote();
    let g = Git::default();
    // A colleague pushes; we fetch (as automatic fetch does) but never merge it.
    commit(&r.a, "a.txt", "from a\n", "a");
    quiet(|p| g.push(&r.a, &push_opts("main", false), p))
        .0
        .unwrap();
    git(&r.b, &["fetch", "-q"]);
    commit(&r.b, "b.txt", "from b\n", "b");
    let force = PushOptions {
        force: true,
        ..push_opts("main", false)
    };
    let err = quiet(|p| g.push(&r.b, &force, p)).0.unwrap_err();
    assert!(err.to_string().contains("rejected"), "{err}");
    // Once merged in, the force push goes through.
    git(&r.b, &["merge", "-q", "--no-edit", "origin/main"]);
    quiet(|p| g.push(&r.b, &force, p)).0.unwrap();
    let _ = &r.server;
}

#[test]
fn cancel_stops_what_git_started() {
    let dir = repo();
    let d = dir.path();
    let g = Git::default();
    let (tx, rx) = std::sync::mpsc::channel();
    let started = std::time::Instant::now();
    let worker = {
        let d = d.to_path_buf();
        std::thread::spawn(move || {
            // A shell alias: git starts sh, which starts sleep (a grandchild holding the
            // output pipe open, as ssh or a credential helper would).
            g.run_progress(
                Some(&d),
                &["-c", "alias.slow=!sh -c 'sleep 30; echo done'", "slow"],
                &mut |_| {},
                &mut |r| tx.send(r).unwrap(),
            )
        })
    };
    let running = rx.recv().unwrap();
    std::thread::sleep(std::time::Duration::from_millis(300));
    running.cancel();
    let result = worker.join().unwrap();
    assert!(result.unwrap_err().to_string().contains("Cancelled"));
    assert!(
        started.elapsed() < std::time::Duration::from_secs(10),
        "{:?}",
        started.elapsed()
    );
}
