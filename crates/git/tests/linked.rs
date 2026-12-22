//! Submodules, worktrees, git flow and Git LFS against real repositories.

use std::path::Path;
use std::process::Command;

use headspace_git::cli::Git;
use headspace_git::{
    FlowConfig, FlowKind, FlowOutcome, Progress, Repository, SubmoduleState, WorktreeCheckout,
};

fn git(dir: &Path, args: &[&str]) -> String {
    let out = Command::new("git")
        .args(["-c", "core.autocrlf=false", "-c", "init.defaultBranch=main"])
        .args(args)
        .current_dir(dir)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).into_owned()
}

fn commit(d: &Path, file: &str, text: &str, message: &str) {
    std::fs::write(d.join(file), text).unwrap();
    git(d, &["add", "."]);
    git(d, &["commit", "-qm", message]);
}

fn init(d: &Path) {
    git(d, &["init", "-q"]);
    for (k, v) in [
        ("user.name", "Test"),
        ("user.email", "test@example.com"),
        ("commit.gpgsign", "false"),
        ("tag.gpgsign", "false"),
        ("core.autocrlf", "false"),
        // Local paths as submodule URLs (git 2.38.1+ refuses them by default).
        ("protocol.file.allow", "always"),
    ] {
        git(d, &["config", k, v]);
    }
    commit(d, "a.txt", "one\n", "initial");
}

fn repo() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    init(dir.path());
    dir
}

fn quiet() -> (impl FnMut(&str), impl FnMut(headspace_git::cli::Running)) {
    (|_: &str| {}, |_| {})
}

/// Git with local paths allowed as submodule URLs, also in the commands it runs itself.
fn file_git() -> Git {
    Git::default().with_env(vec![
        ("GIT_CONFIG_COUNT".into(), "1".into()),
        ("GIT_CONFIG_KEY_0".into(), "protocol.file.allow".into()),
        ("GIT_CONFIG_VALUE_0".into(), "always".into()),
    ])
}

#[test]
fn submodules_add_update_and_remove() {
    let lib = repo();
    let app = repo();
    let d = app.path();
    let g = file_git();
    let url = lib.path().to_string_lossy().into_owned();

    let (mut line, mut started) = quiet();
    let p = Progress {
        line: &mut line,
        started: &mut started,
    };
    g.submodule_add(d, &url, "libs/lib", p).unwrap();
    git(d, &["commit", "-qm", "add lib"]);

    let mut r = Repository::open(d).unwrap();
    let subs = r.refs().unwrap().submodules;
    assert_eq!(subs.len(), 1);
    assert_eq!(subs[0].path, "libs/lib");
    // Git may store a local path with other slashes (Windows): compare the folder name.
    let lib_name = lib
        .path()
        .file_name()
        .unwrap()
        .to_string_lossy()
        .into_owned();
    assert!(
        subs[0]
            .url
            .as_deref()
            .is_some_and(|u| u.trim_end_matches(['/', '\\']).ends_with(&lib_name)),
        "{:?}",
        subs[0].url
    );
    assert_eq!(subs[0].state, SubmoduleState::Clean);

    // A fresh clone has it uninitialized until updated.
    let clone = tempfile::tempdir().unwrap();
    let c = clone.path().join("app");
    g.run(
        clone.path(),
        &["clone", "-q", &d.to_string_lossy(), "app"],
        None,
    )
    .unwrap();
    let mut cr = Repository::open(&c).unwrap();
    assert_eq!(
        cr.refs().unwrap().submodules[0].state,
        SubmoduleState::Uninitialized
    );
    let (mut line, mut started) = quiet();
    g.submodule_update(
        &c,
        None,
        true,
        Progress {
            line: &mut line,
            started: &mut started,
        },
    )
    .unwrap();
    assert!(c.join("libs/lib/a.txt").exists());
    let mut cr = Repository::open(&c).unwrap();
    assert_eq!(
        cr.refs().unwrap().submodules[0].state,
        SubmoduleState::Clean
    );

    // Changes inside make it dirty; a new commit inside shows as new commits.
    std::fs::write(c.join("libs/lib/a.txt"), "changed\n").unwrap();
    let mut cr = Repository::open(&c).unwrap();
    assert_eq!(
        cr.refs().unwrap().submodules[0].state,
        SubmoduleState::Dirty
    );
    let sub = c.join("libs/lib");
    git(&sub, &["config", "user.name", "Test"]);
    git(&sub, &["config", "user.email", "test@example.com"]);
    git(&sub, &["config", "commit.gpgsign", "false"]);
    git(&sub, &["commit", "-qam", "inside"]);
    let mut cr = Repository::open(&c).unwrap();
    assert_eq!(
        cr.refs().unwrap().submodules[0].state,
        SubmoduleState::NewCommits
    );

    g.submodule_sync(&c).unwrap();
    g.submodule_remove(&c, "libs/lib").unwrap();
    assert!(!c.join("libs/lib").exists());
    let mut cr = Repository::open(&c).unwrap();
    assert!(cr.refs().unwrap().submodules.is_empty());
}

#[test]
fn worktrees_add_lock_remove_and_prune() {
    let dir = repo();
    let d = dir.path();
    let g = Git::default();
    let wt = tempfile::tempdir().unwrap();
    let a = wt.path().join("a");
    let b = wt.path().join("b");

    g.worktree_add(
        d,
        &a.to_string_lossy(),
        &WorktreeCheckout::NewBranch {
            name: "topic".into(),
            start: "main".into(),
        },
    )
    .unwrap();
    g.worktree_add(
        d,
        &b.to_string_lossy(),
        &WorktreeCheckout::Detached { rev: "HEAD".into() },
    )
    .unwrap();
    // A branch checked out elsewhere can't be checked out again.
    assert!(
        g.worktree_add(
            d,
            &wt.path().join("c").to_string_lossy(),
            &WorktreeCheckout::Branch {
                name: "topic".into()
            }
        )
        .is_err()
    );

    let mut r = Repository::open(d).unwrap();
    let mut list = r.refs().unwrap().worktrees;
    list.sort_by(|x, y| x.name.cmp(&y.name));
    assert_eq!(list.len(), 2);
    assert_eq!(list[0].branch.as_deref(), Some("topic"));
    assert_eq!(list[1].branch, None);
    assert!(!list[0].locked && !list[0].missing);

    g.worktree_lock(d, &a.to_string_lossy(), true).unwrap();
    let mut r = Repository::open(d).unwrap();
    assert!(r.refs().unwrap().worktrees.iter().any(|w| w.locked));
    g.worktree_lock(d, &a.to_string_lossy(), false).unwrap();

    // Uncommitted changes need force.
    std::fs::write(a.join("a.txt"), "changed\n").unwrap();
    assert!(g.worktree_remove(d, &a.to_string_lossy(), false).is_err());
    g.worktree_remove(d, &a.to_string_lossy(), true).unwrap();
    assert!(!a.exists());

    // A deleted folder shows as missing until pruned.
    std::fs::remove_dir_all(&b).unwrap();
    let mut r = Repository::open(d).unwrap();
    assert!(r.refs().unwrap().worktrees[0].missing);
    g.worktree_prune(d).unwrap();
    let mut r = Repository::open(d).unwrap();
    assert!(r.refs().unwrap().worktrees.is_empty());

    assert_eq!(
        headspace_git::worktree_folder(Path::new("/code/app"), "feature/log-in").unwrap(),
        Path::new("/code/app-feature-log-in")
    );
}

#[test]
fn git_flow_features_and_releases() {
    let dir = repo();
    let d = dir.path();
    let g = Git::default();

    assert!(
        Repository::open(d)
            .unwrap()
            .flow_config()
            .unwrap()
            .is_none()
    );
    let mut c = FlowConfig::defaults("main");
    c.version_tag = "v".into();
    g.flow_init(d, &c).unwrap();
    let read = Repository::open(d).unwrap().flow_config().unwrap().unwrap();
    assert_eq!(read, c);
    assert!(git(d, &["branch", "--list", "develop"]).contains("develop"));

    // Feature: from develop, merged back with a merge commit, branch deleted.
    let b = g
        .flow_start(d, &c, FlowKind::Feature, "login", None)
        .unwrap();
    assert_eq!(b, "feature/login");
    commit(d, "login.txt", "login\n", "add login");
    let out = g
        .flow_finish(d, &c, FlowKind::Feature, "login", None, false)
        .unwrap();
    assert!(matches!(out, FlowOutcome::Done));
    assert_eq!(git(d, &["branch", "--show-current"]).trim(), "develop");
    assert!(git(d, &["log", "-1", "--format=%s"]).contains("feature/login"));
    assert!(
        git(d, &["branch", "--list", "feature/login"])
            .trim()
            .is_empty()
    );

    // Release: from develop, into main (tagged) and back into develop.
    g.flow_start(d, &c, FlowKind::Release, "1.0.0", None)
        .unwrap();
    commit(d, "VERSION", "1.0.0\n", "bump");
    let out = g
        .flow_finish(
            d,
            &c,
            FlowKind::Release,
            "1.0.0",
            Some("First release"),
            false,
        )
        .unwrap();
    assert!(matches!(out, FlowOutcome::Done));
    assert!(git(d, &["tag", "-l", "-n1", "v1.0.0"]).contains("First release"));
    assert_eq!(git(d, &["show", "main:VERSION"]), "1.0.0\n");
    assert_eq!(git(d, &["show", "develop:VERSION"]), "1.0.0\n");

    // Hotfix: from main; a conflict going into develop stops with what's left.
    g.flow_start(d, &c, FlowKind::Hotfix, "1.0.1", None)
        .unwrap();
    commit(d, "VERSION", "1.0.1\n", "fix");
    git(d, &["switch", "-q", "develop"]);
    commit(d, "VERSION", "1.1.0-dev\n", "next");
    let out = g
        .flow_finish(d, &c, FlowKind::Hotfix, "1.0.1", None, false)
        .unwrap();
    match out {
        FlowOutcome::Conflicts { remaining } => assert!(remaining.contains("delete hotfix/1.0.1")),
        FlowOutcome::Done => panic!("expected conflicts"),
    }
    assert!(git(d, &["tag", "-l", "-n1", "v1.0.1"]).contains("Hotfix 1.0.1"));

    // A taken tag is refused before anything is merged.
    git(d, &["merge", "--abort"]);
    g.flow_start(d, &c, FlowKind::Release, "1.0.0", None)
        .unwrap();
    let main_before = git(d, &["rev-parse", "main"]);
    let err = g
        .flow_finish(d, &c, FlowKind::Release, "1.0.0", None, false)
        .unwrap_err();
    assert!(err.to_string().contains("already exists"), "{err}");
    assert_eq!(git(d, &["rev-parse", "main"]), main_before);
    git(d, &["switch", "-q", "develop"]);
    git(d, &["branch", "-q", "-D", "release/1.0.0"]);

    // Finishing with uncommitted changes is refused.
    std::fs::write(d.join("a.txt"), "dirty\n").unwrap();
    assert!(
        g.flow_finish(d, &c, FlowKind::Hotfix, "1.0.1", None, true)
            .is_err()
    );
}

#[test]
fn git_flow_bugfix_support_and_hotfix_into_release() {
    let dir = repo();
    let d = dir.path();
    let g = Git::default();
    let c = FlowConfig::defaults("main");
    g.flow_init(d, &c).unwrap();
    let read = Repository::open(d).unwrap().flow_config().unwrap().unwrap();
    assert_eq!(
        (read.bugfix.as_str(), read.support.as_str()),
        ("bugfix/", "support/")
    );

    // Bugfix: like a feature.
    assert_eq!(
        g.flow_start(d, &c, FlowKind::Bugfix, "crash", None)
            .unwrap(),
        "bugfix/crash"
    );
    commit(d, "crash.txt", "fixed\n", "fix crash");
    g.flow_finish(d, &c, FlowKind::Bugfix, "crash", None, false)
        .unwrap();
    assert_eq!(git(d, &["show", "develop:crash.txt"]), "fixed\n");

    // Support: from a tag; needs one; can't be finished.
    git(d, &["tag", "1.0", "main"]);
    assert!(g.flow_start(d, &c, FlowKind::Support, "1.x", None).is_err());
    assert_eq!(
        g.flow_start(d, &c, FlowKind::Support, "1.x", Some("1.0"))
            .unwrap(),
        "support/1.x"
    );
    assert!(
        g.flow_finish(d, &c, FlowKind::Support, "1.x", None, true)
            .is_err()
    );

    // A hotfix finished during a release goes into the release, not develop.
    git(d, &["switch", "-q", "develop"]);
    g.flow_start(d, &c, FlowKind::Release, "2.0", None).unwrap();
    assert_eq!(g.flow_open_release(d, &c).as_deref(), Some("release/2.0"));
    g.flow_start(d, &c, FlowKind::Hotfix, "1.0.1", None)
        .unwrap();
    commit(d, "hot.txt", "hot\n", "hotfix");
    let out = g
        .flow_finish(d, &c, FlowKind::Hotfix, "1.0.1", None, false)
        .unwrap();
    assert!(matches!(out, FlowOutcome::Done));
    assert_eq!(git(d, &["show", "release/2.0:hot.txt"]), "hot\n");
    assert_eq!(git(d, &["show", "main:hot.txt"]), "hot\n");
    assert!(!git(d, &["ls-tree", "--name-only", "develop"]).contains("hot.txt"));
}

#[test]
fn lfs_track_and_info() {
    let dir = repo();
    let d = dir.path();
    let g = Git::default();
    let info = g.lfs_info(d);
    if info.version.is_none() {
        eprintln!("Git LFS isn't installed; skipping.");
        return;
    }
    assert!(info.patterns.is_empty());
    g.lfs_track(d, "*.psd").unwrap();
    assert_eq!(g.lfs_info(d).patterns, vec!["*.psd"]);
    assert!(git(d, &["diff", "--cached", "--name-only"]).contains(".gitattributes"));
    g.lfs_untrack(d, "*.psd").unwrap();
    assert!(g.lfs_info(d).patterns.is_empty());
}
