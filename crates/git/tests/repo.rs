//! Reads repositories built with the git CLI in temporary folders.

use std::path::Path;
use std::process::Command;

use headspace_git::{DiffOptions, FileStatus, LineKind, RefLabelKind, Repository, cli};

/// Runs git with line endings left alone, whatever the system config says (Git for Windows
/// turns `core.autocrlf` on), and makes new repositories keep it that way.
fn git(dir: &Path, args: &[&str]) {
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
        .env("GIT_AUTHOR_DATE", "2024-01-02T03:04:05+01:00")
        .env("GIT_COMMITTER_DATE", "2024-01-02T03:04:05+01:00")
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
}

fn write(dir: &Path, path: &str, text: &str) {
    let p = dir.join(path);
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, text).unwrap();
}

/// main: A ─ B ─ M (merge of feature)      feature: A ─ F
fn sample() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    git(d, &["init", "-q"]);
    write(d, "src/lib.rs", "fn a() {}\nfn b() {}\n");
    write(d, "README.md", "# Sample\n");
    git(d, &["add", "."]);
    git(d, &["commit", "-qm", "A: initial"]);
    git(d, &["checkout", "-qb", "feature/login"]);
    write(d, "src/login.rs", "pub fn login() {}\n");
    git(d, &["add", "."]);
    git(d, &["commit", "-qm", "F: add login"]);
    git(d, &["checkout", "-q", "main"]);
    write(d, "src/lib.rs", "fn a() {}\nfn b(x: u32) {}\n");
    git(d, &["commit", "-qam", "B: change b\n\nBody text."]);
    git(
        d,
        &[
            "merge",
            "-q",
            "--no-ff",
            "feature/login",
            "-m",
            "M: merge login",
        ],
    );
    git(d, &["tag", "-a", "v1.0", "-m", "Release"]);
    dir
}

#[test]
fn info_and_refs() {
    let dir = sample();
    let mut repo = Repository::open(&dir.path().join("src")).unwrap();
    let info = repo.info().unwrap();
    assert_eq!(info.head.branch.as_deref(), Some("main"));
    assert!(!info.head.detached && !info.head.unborn);
    assert_eq!(info.state, "clean");
    assert_eq!(
        info.path.canonicalize().unwrap(),
        dir.path().canonicalize().unwrap()
    );

    let refs = repo.refs().unwrap();
    let names: Vec<_> = refs.branches.iter().map(|b| b.name.as_str()).collect();
    assert_eq!(names, ["feature/login", "main"]);
    assert!(
        refs.branches
            .iter()
            .find(|b| b.name == "main")
            .unwrap()
            .is_head
    );
    assert_eq!(refs.tags.len(), 1);
    assert_eq!(refs.tags[0].name, "v1.0");
    assert!(refs.remotes.is_empty() && refs.stashes.is_empty());
}

#[test]
fn history_graph_and_labels() {
    let dir = sample();
    let repo = Repository::open(dir.path()).unwrap();
    let h = repo.history().unwrap();
    let subjects: Vec<_> = h.commits.iter().map(|c| c.summary.as_str()).collect();
    assert_eq!(subjects.len(), 4);
    assert_eq!(subjects[0], "M: merge login");
    assert_eq!(subjects[3], "A: initial");
    assert_eq!(h.commits[0].parents.len(), 2);
    assert_eq!(h.rows[0].edges.len(), 2, "merge has two lines down");
    assert!(h.rows.iter().all(|r| r.width <= 2));

    let labels = &h.labels[&h.commits[0].oid];
    assert_eq!(labels[0].name, "main");
    assert!(labels[0].current);
    assert!(
        labels
            .iter()
            .any(|l| l.kind == RefLabelKind::Tag && l.name == "v1.0")
    );
    assert_eq!(h.find(&h.commits[2].oid[..8]), Some(2));
}

#[test]
fn commit_details_and_diff() {
    let dir = sample();
    let repo = Repository::open(dir.path()).unwrap();
    let h = repo.history().unwrap();
    let b = h
        .commits
        .iter()
        .find(|c| c.summary.starts_with("B:"))
        .unwrap();
    let d = repo.commit_details(&b.oid, vec![]).unwrap();
    assert_eq!(d.summary, "B: change b");
    assert_eq!(d.body, "Body text.");
    assert_eq!(d.author.name, "Test");
    assert_eq!(d.author.offset_minutes, 60);
    assert_eq!(d.files.len(), 1);
    assert_eq!(d.files[0].path, "src/lib.rs");
    assert_eq!(d.files[0].status, FileStatus::Modified);
    assert_eq!((d.files[0].additions, d.files[0].deletions), (1, 1));

    let diff = repo
        .file_diff(&b.oid, "src/lib.rs", DiffOptions::default())
        .unwrap();
    assert_eq!(diff.hunks.len(), 1);
    let lines = &diff.hunks[0].lines;
    let del = lines.iter().find(|l| l.kind == LineKind::Deleted).unwrap();
    let add = lines.iter().find(|l| l.kind == LineKind::Added).unwrap();
    assert_eq!(del.text, "fn b() {}");
    assert_eq!(add.text, "fn b(x: u32) {}");
    assert_eq!(add.changes, vec![(5, 11)]);
    assert_eq!((del.old, add.new), (Some(2), Some(2)));

    // Root commit: everything added.
    let a = h.commits.last().unwrap();
    let d = repo.commit_details(&a.oid, vec![]).unwrap();
    assert!(d.files.iter().all(|f| f.status == FileStatus::Added));
    assert_eq!(
        repo.tree_files(&a.oid).unwrap(),
        ["README.md", "src/lib.rs"]
    );
}

#[test]
fn renames_and_blobs() {
    let dir = sample();
    let d = dir.path();
    git(d, &["mv", "README.md", "README.txt"]);
    git(d, &["commit", "-qm", "rename"]);
    let repo = Repository::open(d).unwrap();
    let h = repo.history().unwrap();
    let details = repo.commit_details(&h.commits[0].oid, vec![]).unwrap();
    assert_eq!(details.files[0].status, FileStatus::Renamed);
    assert_eq!(details.files[0].old_path.as_deref(), Some("README.md"));
    let blob = repo.blob(&h.commits[0].oid, "README.txt").unwrap();
    assert!(
        matches!(blob.content, headspace_git::BlobContent::Text { ref text } if text == "# Sample\n")
    );
    assert_eq!(
        repo.parent_blob_bytes(&h.commits[0].oid, "README.md")
            .unwrap(),
        b"# Sample\n"
    );
    // Comparing only the file (and its old name) gives the same diff as the whole commit.
    let oid = &h.commits[0].oid;
    let whole = repo
        .file_diff(oid, "README.txt", DiffOptions::default())
        .unwrap();
    let one = repo
        .file_diff_of(oid, "README.txt", Some("README.md"), DiffOptions::default())
        .unwrap();
    assert_eq!(
        serde_json::to_string(&whole).unwrap(),
        serde_json::to_string(&one).unwrap()
    );
    assert_eq!(one.status, FileStatus::Renamed);
}

#[test]
fn change_count_and_empty_repo() {
    let dir = tempfile::tempdir().unwrap();
    git(dir.path(), &["init", "-q"]);
    let repo = Repository::open(dir.path()).unwrap();
    let info = repo.info().unwrap();
    assert!(info.head.unborn);
    assert_eq!(info.head.branch.as_deref(), Some("main"));
    assert!(repo.history().unwrap().is_empty());
    write(dir.path(), "a.txt", "x");
    write(dir.path(), "dir/b.txt", "y");
    assert_eq!(repo.change_count().unwrap(), 2);
}

#[test]
fn not_a_repository() {
    let dir = tempfile::tempdir().unwrap();
    let err = Repository::open(dir.path()).err().unwrap();
    assert!(err.to_string().contains("not inside a Git repository"));
}

#[test]
fn clone_local_repository() {
    let src = sample();
    let dest = tempfile::tempdir().unwrap();
    let target = dest.path().join("copy");
    let mut lines = 0;
    cli::Git::default()
        .clone_repo(src.path().to_str().unwrap(), &target, None, |_| lines += 1)
        .unwrap();
    let mut repo = Repository::open(&target).unwrap();
    let refs = repo.refs().unwrap();
    assert_eq!(refs.remotes[0].name, "origin");
    assert!(
        refs.remotes[0]
            .branches
            .iter()
            .any(|b| b.full_name == "origin/main")
    );
    let main = refs.branches.iter().find(|b| b.name == "main").unwrap();
    assert_eq!(main.upstream.as_deref(), Some("origin/main"));
    assert!(lines > 0);

    let err = cli::Git::default()
        .clone_repo("/does/not/exist", &dest.path().join("x"), None, |_| {})
        .unwrap_err();
    assert!(!err.to_string().is_empty());
}

#[test]
fn case_problems_on_a_case_insensitive_disk() {
    let dir = sample();
    let d = dir.path();
    // Not reported where the disk tells case apart.
    git(d, &["config", "core.ignorecase", "false"]);
    assert_eq!(
        Repository::open(d).unwrap().case_problems().unwrap(),
        Default::default()
    );

    git(d, &["config", "core.ignorecase", "true"]);
    // A second spelling of a file, as if committed on Linux.
    let blob = Command::new("git")
        .current_dir(d)
        .args(["hash-object", "-w", "src/lib.rs"])
        .output()
        .unwrap();
    let blob = String::from_utf8(blob.stdout).unwrap();
    git(
        d,
        &[
            "update-index",
            "--add",
            "--cacheinfo",
            &format!("100644,{},src/LIB.rs", blob.trim()),
        ],
    );
    // A file renamed on disk only in case.
    std::fs::rename(d.join("src/login.rs"), d.join("src/tmp.rs")).unwrap();
    std::fs::rename(d.join("src/tmp.rs"), d.join("src/Login.rs")).unwrap();

    let p = Repository::open(d).unwrap().case_problems().unwrap();
    assert_eq!(
        p.clashes,
        [vec!["src/LIB.rs".to_owned(), "src/lib.rs".to_owned()]]
    );
    assert_eq!(p.renamed.len(), 1);
    assert_eq!(
        (p.renamed[0].path.as_str(), p.renamed[0].disk.as_str()),
        ("src/login.rs", "src/Login.rs")
    );

    // Recording the new name keeps the content and stages only the rename.
    let g = cli::Git::default();
    assert!(g.case_rename(d, "src/login.rs", "src/other.rs").is_err());
    g.case_rename(d, "src/login.rs", "src/Login.rs").unwrap();
    assert!(
        Repository::open(d)
            .unwrap()
            .case_problems()
            .unwrap()
            .renamed
            .is_empty()
    );
    let staged = Command::new("git")
        .current_dir(d)
        .args(["diff", "--cached", "--name-status", "-M"])
        .output()
        .unwrap();
    let staged = String::from_utf8(staged.stdout).unwrap();
    assert!(staged.contains("src/Login.rs"), "{staged}");
    assert!(!staged.contains("\tM\t"), "{staged}");
}

#[test]
fn ignored_paths() {
    let dir = sample();
    let d = dir.path();
    write(d, ".gitignore", "target/\n*.log\n");
    let r = Repository::open(d).unwrap();
    assert!(r.is_ignored(Path::new("target/debug/app")));
    assert!(r.is_ignored(Path::new("build.log")));
    assert!(!r.is_ignored(Path::new("src/lib.rs")));
}
