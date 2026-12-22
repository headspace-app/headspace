//! Cherry-pick, revert, reset, interactive rebase, blame, file history, search and
//! contributors against real repositories.

use std::path::Path;
use std::process::Command;

use headspace_git::cli::{Git, Outcome};
use headspace_git::{FileStatus, RebaseAction, RebaseStep, Repository, ResetMode};

/// Runs git with line endings left alone (Git for Windows turns `core.autocrlf` on).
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
    if args.first() == Some(&"init") {
        git(dir, &["config", "core.autocrlf", "false"]);
    }
    String::from_utf8_lossy(&out.stdout).into_owned()
}

fn write(dir: &Path, path: &str, text: &str) {
    let p = dir.join(path);
    if let Some(parent) = p.parent() {
        std::fs::create_dir_all(parent).unwrap();
    }
    std::fs::write(p, text).unwrap();
}

fn read(dir: &Path, path: &str) -> String {
    std::fs::read_to_string(dir.join(path)).unwrap()
}

fn commit(d: &Path, file: &str, text: &str, message: &str) -> String {
    write(d, file, text);
    git(d, &["add", "."]);
    git(d, &["commit", "-qm", message]);
    git(d, &["rev-parse", "HEAD"]).trim().to_owned()
}

fn subjects(d: &Path) -> Vec<String> {
    git(d, &["log", "--format=%s"])
        .lines()
        .map(str::to_owned)
        .collect()
}

fn repo() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    git(d, &["init", "-q"]);
    git(d, &["config", "user.name", "Test"]);
    git(d, &["config", "user.email", "test@example.com"]);
    git(d, &["config", "commit.gpgsign", "false"]);
    commit(d, "a.txt", "one\n", "initial");
    dir
}

#[test]
fn cherry_pick_revert_and_reset() {
    let dir = repo();
    let d = dir.path();
    let g = Git::default();
    git(d, &["switch", "-qc", "topic"]);
    let picked = commit(d, "b.txt", "b\n", "add b");
    git(d, &["switch", "-q", "main"]);

    assert_eq!(
        g.cherry_pick(d, std::slice::from_ref(&picked), false, false)
            .unwrap(),
        Outcome::Done
    );
    assert_eq!(read(d, "b.txt"), "b\n");
    assert_eq!(subjects(d)[0], "add b");

    let head = git(d, &["rev-parse", "HEAD"]).trim().to_owned();
    assert_eq!(
        g.revert(d, std::slice::from_ref(&head), false, false)
            .unwrap(),
        Outcome::Done
    );
    assert!(!d.join("b.txt").exists());
    assert!(subjects(d)[0].starts_with("Revert \"add b\""));

    // Soft keeps the undone commit's changes (the revert's deletion) staged; hard drops them.
    g.reset(d, "HEAD~1", ResetMode::Soft).unwrap();
    assert_eq!(
        git(d, &["diff", "--cached", "--name-status"]).trim(),
        "D\tb.txt"
    );
    g.reset(d, "HEAD", ResetMode::Hard).unwrap();
    assert!(git(d, &["status", "--porcelain"]).trim().is_empty());
    assert!(g.reset(d, "--hard", ResetMode::Mixed).is_err());
}

#[test]
fn cherry_pick_conflict_stops() {
    let dir = repo();
    let d = dir.path();
    let g = Git::default();
    git(d, &["switch", "-qc", "topic"]);
    let theirs = commit(d, "a.txt", "theirs\n", "topic edit");
    git(d, &["switch", "-q", "main"]);
    commit(d, "a.txt", "ours\n", "main edit");
    assert_eq!(
        g.cherry_pick(d, std::slice::from_ref(&theirs), false, false)
            .unwrap(),
        Outcome::Conflicts
    );
    let op = Repository::open(d).unwrap().operation().unwrap().unwrap();
    assert_eq!(op.state, "cherry-pick");
    g.abort_operation(d, "cherry-pick").unwrap();
}

fn step(oid: &str, action: RebaseAction, message: Option<&str>) -> RebaseStep {
    RebaseStep {
        oid: oid.into(),
        action,
        message: message.map(str::to_owned),
    }
}

#[test]
fn interactive_rebase_rewrites_the_branch() {
    let dir = repo();
    let d = dir.path();
    let g = Git::default();
    let base = git(d, &["rev-parse", "HEAD"]).trim().to_owned();
    let c1 = commit(d, "1.txt", "1\n", "one");
    let c2 = commit(d, "2.txt", "2\n", "two");
    let c3 = commit(d, "3.txt", "3\n", "three");
    let c4 = commit(d, "4.txt", "4\n", "four");

    let plan = Repository::open(d)
        .unwrap()
        .rebase_plan(Some(&base))
        .unwrap();
    assert_eq!(plan.branch, "main");
    let oids: Vec<&str> = plan.commits.iter().map(|c| c.oid.as_str()).collect();
    assert_eq!(oids, [c1.as_str(), &c2, &c3, &c4]);

    // Reorder, reword, fix up and drop.
    let work = d.join(".git").join("headspace-rebase");
    let steps = [
        step(
            &c2,
            RebaseAction::Reword,
            Some("two, reworded\n\nwith a body"),
        ),
        step(&c1, RebaseAction::Pick, None),
        step(&c3, RebaseAction::Fixup, None),
        step(&c4, RebaseAction::Drop, None),
    ];
    assert_eq!(
        g.rebase_interactive(d, &work, Some(&base), &steps, false)
            .unwrap(),
        Outcome::Done
    );
    assert_eq!(subjects(d), ["one", "two, reworded", "initial"]);
    assert_eq!(
        git(d, &["log", "-1", "--format=%b", "HEAD~1"]).trim(),
        "with a body"
    );
    assert!(d.join("3.txt").exists() && !d.join("4.txt").exists());
    assert!(!work.exists());

    // From the first commit, squashing.
    let plan = Repository::open(d).unwrap().rebase_plan(None).unwrap();
    let all: Vec<RebaseStep> = plan
        .commits
        .iter()
        .enumerate()
        .map(|(i, c)| {
            let a = if i == 0 {
                RebaseAction::Pick
            } else {
                RebaseAction::Squash
            };
            step(&c.oid, a, None)
        })
        .collect();
    g.rebase_interactive(d, &work, None, &all, false).unwrap();
    assert_eq!(git(d, &["rev-list", "--count", "HEAD"]).trim(), "1");
    let message = git(d, &["log", "-1", "--format=%B"]);
    assert!(
        message.contains("initial") && message.contains("one"),
        "{message}"
    );
    assert!(!message.contains('#'), "{message}");
}

#[test]
fn interactive_rebase_stops_to_edit() {
    let dir = repo();
    let d = dir.path();
    let g = Git::default();
    let base = git(d, &["rev-parse", "HEAD"]).trim().to_owned();
    let c1 = commit(d, "1.txt", "1\n", "one");
    let c2 = commit(d, "2.txt", "2\n", "two");
    let work = d.join(".git").join("headspace-rebase");
    let steps = [
        step(&c1, RebaseAction::Edit, None),
        step(&c2, RebaseAction::Pick, None),
    ];
    // The `edit` stop is not an error; the repository is left mid-rebase.
    assert_eq!(
        g.rebase_interactive(d, &work, Some(&base), &steps, false)
            .unwrap(),
        Outcome::Done
    );
    let op = Repository::open(d).unwrap().operation().unwrap().unwrap();
    assert_eq!(op.state, "rebase");
    assert!(op.editing);

    // Staged changes are amended into the commit on Continue.
    write(d, "1.txt", "1 amended\n");
    git(d, &["add", "1.txt"]);
    assert_eq!(g.continue_operation(d, "rebase").unwrap(), Outcome::Done);
    assert!(Repository::open(d).unwrap().operation().unwrap().is_none());
    assert_eq!(subjects(d), ["two", "one", "initial"]);
    assert_eq!(git(d, &["show", "HEAD~1:1.txt"]), "1 amended\n");
}

#[test]
fn rebase_plan_refuses_merges_and_detached_head() {
    let dir = repo();
    let d = dir.path();
    let base = git(d, &["rev-parse", "HEAD"]).trim().to_owned();
    git(d, &["switch", "-qc", "topic"]);
    commit(d, "t.txt", "t\n", "topic");
    git(d, &["switch", "-q", "main"]);
    commit(d, "m.txt", "m\n", "main");
    git(d, &["merge", "-q", "--no-edit", "topic"]);
    commit(d, "after.txt", "x\n", "after the merge");
    let r = Repository::open(d).unwrap();
    assert!(r.rebase_plan(Some(&base)).is_err());
    assert_eq!(r.rebase_plan(Some("HEAD~1")).unwrap().commits.len(), 1);
    git(d, &["switch", "-q", "--detach", "HEAD"]);
    assert!(r.rebase_plan(Some(&base)).is_err());
}

#[test]
fn blame_and_file_history_follow_renames() {
    let dir = repo();
    let d = dir.path();
    let g = Git::default();
    commit(d, "src/old.txt", "alpha\nbeta\n", "add file");
    git(d, &["mv", "src/old.txt", "src/new.txt"]);
    git(d, &["commit", "-qm", "rename"]);
    commit(d, "src/new.txt", "alpha\nbeta\ngamma\n", "add gamma");
    write(d, "src/new.txt", "alpha\nbeta\ngamma\ndelta\n");

    let history = g.file_history(d, None, "src/new.txt").unwrap();
    let summaries: Vec<&str> = history.iter().map(|r| r.summary.as_str()).collect();
    assert_eq!(summaries, ["add gamma", "rename", "add file"]);
    assert_eq!(history[1].status, FileStatus::Renamed);
    assert_eq!(history[1].old_path.as_deref(), Some("src/old.txt"));
    assert_eq!(history[2].path, "src/old.txt");

    // Working copy: the uncommitted line belongs to the all-zero commit.
    let blame = g.blame(d, None, "src/new.txt").unwrap();
    let by_line: Vec<&str> = blame
        .lines
        .iter()
        .map(|l| blame.commits[l.commit].summary.as_str())
        .collect();
    assert_eq!(by_line[..3], ["add file", "add file", "add gamma"]);
    assert!(
        blame.commits[blame.lines[3].commit]
            .oid
            .starts_with("0000000")
    );
    assert_eq!(blame.lines[3].text, "delta");

    // Clicking through: "add gamma" came after the rename; before it, the file had two lines.
    let gamma = &blame.commits[blame.lines[2].commit];
    let before = gamma.previous.clone().unwrap();
    assert_eq!(before.path, "src/new.txt");
    let older = g.blame(d, Some(&before.oid), &before.path).unwrap();
    assert_eq!(older.lines.len(), 2);
    // Through the rename to the commit that added the file, which has nothing before it.
    let added = &older.commits[older.lines[0].commit];
    assert_eq!(
        (added.summary.as_str(), added.path.as_str()),
        ("add file", "src/old.txt")
    );
    assert_eq!(added.previous, None);

    let at_head = g.blame(d, Some("HEAD"), "src/new.txt").unwrap();
    assert_eq!(at_head.lines.len(), 3);
}

#[test]
fn search_and_contributors() {
    let dir = repo();
    let d = dir.path();
    commit(
        d,
        "src/lib.rs",
        "fn needle() {}\n",
        "Add the library\n\nMentions Zebra here.",
    );
    git(d, &["switch", "-qc", "side"]);
    git(
        d,
        &[
            "-c",
            "user.name=Old Name",
            "-c",
            "user.email=ann@old.example",
            "commit",
            "-q",
            "--allow-empty",
            "-m",
            "side work",
        ],
    );
    git(d, &["switch", "-q", "main"]);
    write(
        d,
        ".mailmap",
        "Ann <ann@example.com> Old Name <ann@old.example>\n",
    );

    let all = Repository::open(d).unwrap().history().unwrap();
    assert_eq!(all.len(), 3);

    // Subject, author (as .mailmap names them), SHA prefix; case-insensitive.
    assert_eq!(all.search("LIBRARY").len(), 1);
    assert_eq!(all.search("ann").len(), 1);
    assert_eq!(all.search("example.com").len(), 3);
    let first = &all.commits[all.len() - 1].oid;
    assert_eq!(all.search(&first[..7]), [all.len() - 1]);
    assert!(all.search("zebra").is_empty(), "the body is not searched");
    assert!(all.search("  ").is_empty());

    let people = all.contributors(i64::MAX / 4);
    assert_eq!(people.len(), 2);
    assert_eq!((people[0].name.as_str(), people[0].commits), ("Test", 2));
    assert_eq!(people[1].name, "Ann");
    assert_eq!(people[0].weeks.len(), headspace_git::WEEKS);

    let now = all.commits[0].time;
    let recent = all.contributors(now);
    assert_eq!(recent[0].weeks.iter().sum::<u32>(), 2);
}

#[test]
fn summary_statistics_and_finding_repositories() {
    let dir = repo();
    let d = dir.path();
    commit(d, "README.md", "# Hello\n", "readme");
    commit(d, "src/main.rs", "fn main() {}\n", "code");
    commit(d, "src/lib.rs", "pub fn x() {}\n", "more code");
    write(d, "a.txt", "changed\n");
    write(d, "new.txt", "new\n");
    git(
        d,
        &["remote", "add", "origin", "https://github.com/o/r.git"],
    );

    let r = Repository::open(d).unwrap();
    let s = r.summary(&Git::default()).unwrap();
    assert_eq!(s.commits, 4);
    // Without git, by reading the commits: the same.
    let slow = r.summary(&Git::new(Some("/no/such/git"))).unwrap();
    assert_eq!(
        (slow.commits, slow.first_commit, slow.last_commit),
        (s.commits, s.first_commit, s.last_commit)
    );
    assert_eq!(s.branch.as_deref(), Some("main"));
    assert_eq!(s.changed_files, 2);
    assert!(s.size > 0);
    assert!(s.first_commit.unwrap() <= s.last_commit.unwrap());
    assert_eq!(
        s.remotes,
        [("origin".to_owned(), "https://github.com/o/r.git".to_owned())]
    );
    assert_eq!(
        s.readme,
        Some(("README.md".to_owned(), "# Hello\n".to_owned()))
    );

    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs() as i64;
    let st = r.statistics(now).unwrap();
    assert_eq!(st.months.len(), headspace_git::MONTHS);
    assert_eq!(st.months.last().unwrap().1, 4, "all commits are this month");
    assert_eq!(st.files, 4);
    let rs = st.types.iter().find(|t| t.ext == "rs").unwrap();
    assert_eq!((rs.files, rs.bytes), (2, 27));

    // Finding: the repository, one nested deeper, and none inside node_modules or hidden dirs.
    let root = tempfile::tempdir().unwrap();
    for p in [
        "a",
        "group/b",
        "node_modules/c",
        ".hidden/d",
        "deep/1/2/3/4/e",
    ] {
        let at = root.path().join(p);
        std::fs::create_dir_all(&at).unwrap();
        git(&at, &["init", "-q"]);
    }
    std::fs::create_dir_all(root.path().join("a/inner")).unwrap();
    git(&root.path().join("a/inner"), &["init", "-q"]);
    let found: Vec<String> = headspace_git::find_repositories(root.path(), 3)
        .iter()
        .map(|p| {
            p.strip_prefix(root.path())
                .unwrap()
                .to_string_lossy()
                .replace('\\', "/")
        })
        .collect();
    assert_eq!(found, ["a", "group/b"]);
}

#[test]
fn hidden_branches_leave_the_history() {
    let dir = repo();
    let d = dir.path();
    git(d, &["switch", "-qc", "noise"]);
    let only_noise = commit(d, "n.txt", "n\n", "noise only");
    git(d, &["switch", "-qc", "both"]);
    let shared = commit(d, "s.txt", "s\n", "shared");
    git(d, &["switch", "-q", "main"]);
    let r = Repository::open(d).unwrap();

    let all = r.history().unwrap();
    assert!(all.find(&only_noise).is_some());

    // "noise" hidden: its own commit goes, but one "both" also reaches stays.
    let hidden = std::collections::HashSet::from(["refs/heads/noise".to_owned()]);
    let h = r.history_hiding(&hidden).unwrap();
    assert!(h.find(&shared).is_some());
    assert!(h.find(&only_noise).is_some(), "reachable from “both”");
    let hidden = std::collections::HashSet::from([
        "refs/heads/noise".to_owned(),
        "refs/heads/both".to_owned(),
    ]);
    let h = r.history_hiding(&hidden).unwrap();
    assert!(h.find(&shared).is_none());
    assert!(h.find(&only_noise).is_none());
    assert_eq!(h.len(), 1);

    // The checked-out branch always shows, even when hidden.
    git(d, &["switch", "-q", "both"]);
    let h = r.history_hiding(&hidden).unwrap();
    assert!(h.find(&shared).is_some());
    let names: Vec<_> = h
        .labels
        .values()
        .flatten()
        .map(|l| l.name.clone())
        .collect();
    assert!(names.contains(&"both".to_owned()));
    assert!(!names.contains(&"noise".to_owned()));
}

#[test]
fn cherry_pick_and_revert_several_commits() {
    let dir = repo();
    let d = dir.path();
    let g = Git::default();
    git(d, &["switch", "-qc", "topic"]);
    let b = commit(d, "b.txt", "b\n", "add b");
    let c = commit(d, "c.txt", "c\n", "add c");
    // A merge among them: -m 1 must not upset the plain commits.
    git(d, &["switch", "-qc", "side", "HEAD~2"]);
    commit(d, "s.txt", "s\n", "add s");
    git(d, &["switch", "-q", "topic"]);
    git(d, &["merge", "-q", "--no-ff", "-m", "merge side", "side"]);
    let m = git(d, &["rev-parse", "HEAD"]).trim().to_owned();
    git(d, &["switch", "-q", "main"]);

    assert_eq!(
        g.cherry_pick(d, &[b.clone(), c.clone(), m.clone()], false, true)
            .unwrap(),
        Outcome::Done
    );
    assert_eq!(
        &subjects(d)[..4],
        ["merge side", "add c", "add b", "initial"]
    );
    assert_eq!(read(d, "s.txt"), "s\n");

    // Newest first, as the commit list gives them.
    let picked: Vec<String> = git(d, &["log", "-3", "--format=%H"])
        .lines()
        .map(str::to_owned)
        .collect();
    assert_eq!(g.revert(d, &picked, false, true).unwrap(), Outcome::Done);
    assert!(!d.join("b.txt").exists() && !d.join("c.txt").exists() && !d.join("s.txt").exists());
    assert!(subjects(d)[0].starts_with("Revert \"add b\""));
}

#[test]
fn rebase_keeps_merges_when_asked() {
    let dir = repo();
    let d = dir.path();
    let g = Git::default();
    git(d, &["switch", "-qc", "topic"]);
    commit(d, "b.txt", "b\n", "add b");
    git(d, &["switch", "-qc", "side"]);
    commit(d, "s.txt", "s\n", "add s");
    git(d, &["switch", "-q", "topic"]);
    git(d, &["merge", "-q", "--no-ff", "-m", "merge side", "side"]);
    git(d, &["switch", "-q", "main"]);
    commit(d, "m.txt", "m\n", "on main");
    git(d, &["switch", "-q", "topic"]);

    assert_eq!(g.rebase(d, "main", false, true).unwrap(), Outcome::Done);
    assert_eq!(subjects(d)[0], "merge side");
    assert_eq!(
        git(d, &["rev-list", "--merges", "--count", "main..HEAD"]).trim(),
        "1"
    );
}
