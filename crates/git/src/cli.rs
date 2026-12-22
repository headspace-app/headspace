//! Running the user's `git` for operations that change repositories or use the network.

use std::io::{BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use crate::{Error, Result};

/// The `git` to run: the configured executable or `git` from `PATH`, plus extra environment
/// (the app sets askpass variables so credential prompts reach the UI).
#[derive(Debug, Clone)]
pub struct Git {
    pub executable: PathBuf,
    pub env: Vec<(String, String)>,
}

impl Default for Git {
    fn default() -> Self {
        Self {
            executable: "git".into(),
            env: Vec::new(),
        }
    }
}

/// A running git command, which another thread may cancel.
#[derive(Clone)]
pub struct Running {
    child: Arc<Mutex<Child>>,
    pid: u32,
    cancelled: Arc<AtomicBool>,
    /// Windows: the job git and everything it starts belong to.
    #[cfg(windows)]
    job: Option<Arc<job::Job>>,
}

impl Running {
    /// Stop git and what it started (ssh, git-remote-https, credential helpers, askpass):
    /// they hold its output open, and would keep a cancelled operation waiting.
    pub fn cancel(&self) {
        self.cancelled.store(true, Ordering::SeqCst);
        #[cfg(unix)]
        // SAFETY: a plain system call; the process group is git's own (see `run_progress`).
        unsafe {
            libc::kill(-(self.pid as libc::pid_t), libc::SIGTERM);
        }
        // Windows: the job holds every process git started, MSYS ones too (sh, sleep, ssh),
        // which a process tree misses: MSYS starts programs as new Windows processes.
        #[cfg(windows)]
        match &self.job {
            Some(job) => job.terminate(),
            // Not in a job: the process tree, as far as Windows knows it.
            None => {
                let mut c = Command::new("taskkill");
                c.args(["/T", "/F", "/PID", &self.pid.to_string()])
                    .stdout(Stdio::null())
                    .stderr(Stdio::null());
                hide_console(&mut c);
                let _ = c.status();
            }
        }
        // Without waiting for the reader, which holds the lock while git exits.
        if let Ok(mut c) = self.child.try_lock() {
            let _ = c.kill();
        }
    }
}

/// What a merge, rebase or pull ended with. Conflicts are not an error: the repository is
/// left mid-operation for the user to resolve.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Outcome {
    Done,
    Conflicts,
}

impl Git {
    pub fn new(executable: Option<&str>) -> Self {
        executable
            .map(|e| Self {
                executable: e.into(),
                env: Vec::new(),
            })
            .unwrap_or_default()
    }

    /// The same git with extra environment variables.
    pub fn with_env(mut self, env: Vec<(String, String)>) -> Self {
        self.env.extend(env);
        self
    }

    /// The same git with a config setting for every command it runs (like `git -c`, through
    /// `GIT_CONFIG_COUNT`, so it stays out of the arguments).
    pub fn with_config(mut self, key: &str, value: &str) -> Self {
        let n = self
            .env
            .iter()
            .find(|(k, _)| k == "GIT_CONFIG_COUNT")
            .and_then(|(_, v)| v.parse::<usize>().ok())
            .unwrap_or(0);
        self.env.retain(|(k, _)| k != "GIT_CONFIG_COUNT");
        self.env.extend([
            (format!("GIT_CONFIG_KEY_{n}"), key.to_owned()),
            (format!("GIT_CONFIG_VALUE_{n}"), value.to_owned()),
            ("GIT_CONFIG_COUNT".to_owned(), (n + 1).to_string()),
        ]);
        self
    }

    fn command(&self) -> Command {
        let mut c = Command::new(&self.executable);
        hide_console(&mut c);
        // Never wait for input on a terminal nobody sees; credential helpers (and askpass,
        // when the app provides one) still work.
        c.env("GIT_TERMINAL_PROMPT", "0")
            // Hooks and editors must not open an editor nobody can see.
            .env("GIT_EDITOR", "true")
            .envs(self.env.iter().map(|(k, v)| (k, v)))
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        c
    }

    /// Run a command that reports progress on stderr (`--progress`): every line (git rewrites
    /// progress in place with `\r`) goes to `progress`. `started` receives a handle to cancel
    /// it. Returns stdout; on failure, git's message without the progress lines.
    pub fn run_progress(
        &self,
        dir: Option<&Path>,
        args: &[&str],
        progress: &mut dyn FnMut(&str),
        started: &mut dyn FnMut(Running),
    ) -> Result<String> {
        let mut cmd = self.command();
        cmd.args(args);
        if let Some(d) = dir {
            cmd.current_dir(d);
        }
        // Its own process group, so cancelling stops the processes it starts too.
        #[cfg(unix)]
        std::os::unix::process::CommandExt::process_group(&mut cmd, 0);
        // Windows: started suspended, put in a job, then let go, so nothing it starts
        // escapes the job.
        #[cfg(windows)]
        let mut job = job::Job::new().map(Arc::new);
        #[cfg(windows)]
        if job.is_some() {
            std::os::windows::process::CommandExt::creation_flags(
                &mut cmd,
                job::CREATE_NO_WINDOW | job::CREATE_SUSPENDED,
            );
        }
        let mut child = cmd
            .spawn()
            .map_err(|e| Error::Cli(format!("could not run {}: {e}", self.executable.display())))?;
        #[cfg(windows)]
        if let Some(j) = &job {
            let (joined, running) = j.start(&child);
            if !running {
                let _ = child.kill();
                let _ = child.wait();
                return Err(Error::Cli(format!(
                    "could not start {}",
                    self.executable.display()
                )));
            }
            if !joined {
                job = None;
            }
        }
        let pid = child.id();
        let stderr = child.stderr.take().expect("piped");
        let mut stdout = child.stdout.take().expect("piped");
        // Read stdout on its own thread so a full pipe never stalls git.
        let out_thread = std::thread::spawn(move || {
            let mut buf = Vec::new();
            let _ = stdout.read_to_end(&mut buf);
            String::from_utf8_lossy(&buf).into_owned()
        });
        let running = Running {
            child: Arc::new(Mutex::new(child)),
            pid,
            cancelled: Arc::new(AtomicBool::new(false)),
            #[cfg(windows)]
            job,
        };
        started(running.clone());

        let mut all = String::new();
        let mut line = Vec::new();
        let mut byte = [0u8; 1];
        let mut stderr = BufReader::new(stderr);
        while stderr.read(&mut byte)? == 1 {
            if byte[0] == b'\r' || byte[0] == b'\n' {
                if !line.is_empty() {
                    let text = String::from_utf8_lossy(&line).into_owned();
                    progress(&text);
                    all.push_str(&text);
                    all.push('\n');
                    line.clear();
                }
            } else {
                line.push(byte[0]);
            }
        }
        let status = running.child.lock().expect("child lock").wait()?;
        let stdout = out_thread.join().unwrap_or_default();
        if running.cancelled.load(Ordering::SeqCst) {
            return Err(Error::Cli("Cancelled.".into()));
        }
        if status.success() {
            return Ok(stdout);
        }
        let mut msg = error_lines(&all);
        if msg.is_empty() {
            msg = stdout.trim().to_owned();
        }
        Err(Error::Cli(if msg.is_empty() {
            format!("git {} failed", args.first().unwrap_or(&""))
        } else {
            msg
        }))
    }

    /// `git clone --progress <url> <dest>`, reporting each progress line. With
    /// `submodules`, its submodules are cloned too (`Some(true)`: all levels).
    pub fn clone_repo(
        &self,
        url: &str,
        dest: &Path,
        submodules: Option<bool>,
        mut progress: impl FnMut(&str),
    ) -> Result<()> {
        let to = dest.to_string_lossy();
        self.run_progress(
            None,
            &["clone", "--progress", "--", url, &to],
            &mut progress,
            &mut |_| {},
        )?;
        if let Some(recursive) = submodules {
            let mut args = vec!["submodule", "update", "--init", "--progress"];
            if recursive {
                args.push("--recursive");
            }
            self.run_progress(Some(dest), &args, &mut progress, &mut |_| {})?;
        }
        Ok(())
    }
}

/// On Windows, keep a console window from flashing up for every command a GUI app runs.
pub fn hide_console(cmd: &mut Command) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    #[cfg(not(windows))]
    let _ = cmd;
}

impl Git {
    /// `git --version`, to check that git can be found and run.
    pub fn version(&self) -> Result<String> {
        let out =
            self.command().arg("--version").output().map_err(|e| {
                Error::Cli(format!("could not run {}: {e}", self.executable.display()))
            })?;
        if !out.status.success() {
            return Err(Error::Cli(
                String::from_utf8_lossy(&out.stderr).trim().to_owned(),
            ));
        }
        Ok(String::from_utf8_lossy(&out.stdout).trim().to_owned())
    }
}

/// Git's message from progress output: progress lines dropped, the last dozen lines kept
/// (enough for push rejections and their hints).
pub fn error_lines(output: &str) -> String {
    let useful: Vec<&str> = output.lines().filter(|l| !is_progress(l)).collect();
    let start = useful.len().saturating_sub(12);
    useful[start..].join("\n")
}

fn is_progress(line: &str) -> bool {
    let l = line.strip_prefix("remote: ").unwrap_or(line);
    // "Receiving objects:  45% (450/1000), 1.2 MiB | 2 MiB/s": a percentage after a colon.
    // Not any line with a % in it, as an error message may have one.
    let counting = l.split_once(": ").is_some_and(|(_, rest)| {
        let rest = rest.trim_start();
        let digits = rest.bytes().take_while(u8::is_ascii_digit).count();
        digits > 0 && rest[digits..].starts_with("% (")
    });
    counting
        || l.ends_with(", done.")
        || l.starts_with("Enumerating objects")
        || l.starts_with("Total ")
        || l.trim().is_empty()
}

impl Git {
    /// Run `git <args>` in `dir`, optionally writing `stdin`; returns stdout. On failure the
    /// error carries git's message (stderr, or stdout when stderr is empty, as hooks print
    /// there).
    pub fn run(&self, dir: &Path, args: &[&str], stdin: Option<&str>) -> Result<String> {
        self.run_input(dir, args, stdin.map(str::as_bytes))
    }

    /// [`Git::run`] with input as bytes (patches keep the file's own encoding).
    pub fn run_input(&self, dir: &Path, args: &[&str], stdin: Option<&[u8]>) -> Result<String> {
        let mut cmd = self.command();
        cmd.current_dir(dir).args(args);
        if stdin.is_some() {
            cmd.stdin(Stdio::piped());
        }
        let mut child = cmd
            .spawn()
            .map_err(|e| Error::Cli(format!("could not run {}: {e}", self.executable.display())))?;
        // Written on its own thread while the output is read, so neither side waits on a
        // full pipe. Git may stop reading early (an error, a rejecting hook): its message
        // then matters, not the broken pipe.
        let out = std::thread::scope(|scope| {
            if let (Some(input), Some(mut pipe)) = (stdin, child.stdin.take()) {
                // Dropping the handle closes the pipe so git sees the end of input.
                scope.spawn(move || {
                    let _ = pipe.write_all(input);
                });
            }
            child.wait_with_output()
        })?;
        let stdout = String::from_utf8_lossy(&out.stdout).into_owned();
        if out.status.success() {
            return Ok(stdout);
        }
        let stderr = String::from_utf8_lossy(&out.stderr);
        let msg = if stderr.trim().is_empty() {
            stdout.trim()
        } else {
            stderr.trim()
        };
        Err(Error::Cli(if msg.is_empty() {
            format!("git {} failed", args.first().unwrap_or(&""))
        } else {
            msg.to_owned()
        }))
    }

    /// `args -- paths`, with paths taken as typed, never as glob patterns. (Only for commands
    /// given paths: set globally, literal pathspecs break `git stash -u`.)
    pub(crate) fn with_paths<'a>(args: &[&'a str], paths: &'a [String]) -> Vec<&'a str> {
        let mut v: Vec<&str> = vec!["--literal-pathspecs"];
        v.extend_from_slice(args);
        v.push("--");
        v.extend(paths.iter().map(String::as_str));
        v
    }

    /// Stage whole files (new, changed or deleted).
    pub fn stage(&self, dir: &Path, paths: &[String]) -> Result<()> {
        self.run(dir, &Self::with_paths(&["add", "-A"], paths), None)
            .map(drop)
    }

    /// Unstage whole files. Without commits yet, removes them from the index.
    pub fn unstage(&self, dir: &Path, paths: &[String], has_head: bool) -> Result<()> {
        let args: &[&str] = if has_head {
            &["restore", "--staged"]
        } else {
            &["rm", "--cached", "-r", "-q"]
        };
        self.run(dir, &Self::with_paths(args, paths), None)
            .map(drop)
    }

    /// Throw away unstaged changes to tracked files.
    pub fn restore_worktree(&self, dir: &Path, paths: &[String]) -> Result<()> {
        self.run(
            dir,
            &Self::with_paths(&["restore", "--worktree"], paths),
            None,
        )
        .map(drop)
    }

    /// Apply a patch to the index (`cached`) or the working copy, possibly in reverse.
    pub fn apply(&self, dir: &Path, patch: &[u8], cached: bool, reverse: bool) -> Result<()> {
        let mut args = vec!["apply", "--recount", "--whitespace=nowarn"];
        if cached {
            args.push("--cached");
        }
        if reverse {
            args.push("--reverse");
        }
        args.push("-");
        self.run_input(dir, &args, Some(patch)).map(drop)
    }

    /// Commit the index (hooks run as usual). Returns git's summary output.
    pub fn commit(&self, dir: &Path, message: &str, amend: bool) -> Result<String> {
        let mut args = vec!["commit", "-F", "-", "--cleanup=whitespace"];
        if amend {
            args.push("--amend");
        }
        self.run(dir, &args, Some(message))
    }

    pub fn stash_push(
        &self,
        dir: &Path,
        message: &str,
        include_untracked: bool,
        keep_index: bool,
    ) -> Result<()> {
        let mut args = vec!["stash", "push"];
        if !message.trim().is_empty() {
            args.extend(["-m", message.trim()]);
        }
        if include_untracked {
            args.push("--include-untracked");
        }
        if keep_index {
            args.push("--keep-index");
        }
        self.run(dir, &args, None).map(drop)
    }

    /// `stash@{n}` for the stash with commit `oid`, wherever it is in the list now (other
    /// stashes may have been pushed or dropped since `index` was read).
    fn stash_ref(&self, dir: &Path, index: usize, oid: &str) -> Result<String> {
        let list = self.run(dir, &["log", "-g", "--format=%H", "refs/stash", "--"], None)?;
        list.lines()
            .position(|l| l.trim() == oid)
            .map(|n| format!("stash@{{{n}}}"))
            .ok_or_else(|| {
                Error::Cli(format!(
                    "That stash (stash@{{{index}}}) isn't there any more: it was applied or dropped elsewhere."
                ))
            })
    }

    /// Apply the stash with commit `oid` (listed at `index`), removing it afterwards with
    /// `pop`.
    pub fn stash_apply(&self, dir: &Path, index: usize, oid: &str, pop: bool) -> Result<()> {
        let r = self.stash_ref(dir, index, oid)?;
        self.run(dir, &["stash", if pop { "pop" } else { "apply" }, &r], None)
            .map(drop)
    }

    pub fn stash_drop(&self, dir: &Path, index: usize, oid: &str) -> Result<()> {
        let r = self.stash_ref(dir, index, oid)?;
        self.run(dir, &["stash", "drop", &r], None).map(drop)
    }

    /// `git switch <branch>`: check out a local branch. Git refuses when local changes
    /// would be overwritten, and its message says which files.
    pub fn switch_branch(&self, dir: &Path, branch: &str) -> Result<()> {
        if branch.is_empty() || branch.starts_with('-') {
            return Err(Error::Cli(format!("not a branch name: {branch:?}")));
        }
        self.run(dir, &["switch", branch], None).map(drop)
    }
}

/// The folder name `git clone` would pick for a URL.
pub fn clone_dir_name(url: &str) -> String {
    let trimmed = url.trim().trim_end_matches('/');
    let last = trimmed.rsplit(['/', ':', '\\']).next().unwrap_or(trimmed);
    let name = last.strip_suffix(".git").unwrap_or(last);
    if name.is_empty() {
        "repository".into()
    } else {
        name.to_owned()
    }
}

/// Windows job objects: a group of processes ended together.
#[cfg(windows)]
mod job {
    use std::os::windows::io::AsRawHandle;
    use std::process::Child;

    use windows_sys::Win32::Foundation::{CloseHandle, HANDLE};
    use windows_sys::Win32::System::JobObjects::{
        AssignProcessToJobObject, CreateJobObjectW, TerminateJobObject,
    };

    pub const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    pub const CREATE_SUSPENDED: u32 = 0x0000_0004;

    #[link(name = "ntdll")]
    unsafe extern "system" {
        fn NtResumeProcess(process: HANDLE) -> i32;
    }

    pub struct Job(HANDLE);

    // SAFETY: a job handle may be used from any thread.
    unsafe impl Send for Job {}
    unsafe impl Sync for Job {}

    impl Job {
        pub fn new() -> Option<Self> {
            // SAFETY: no attributes, no name.
            let h = unsafe { CreateJobObjectW(std::ptr::null(), std::ptr::null()) };
            (!h.is_null()).then_some(Self(h))
        }

        /// Put a process started suspended in the job and let it run: whether it joined
        /// the job (an older Windows can't nest jobs), and whether it runs.
        pub fn start(&self, child: &Child) -> (bool, bool) {
            let process = child.as_raw_handle() as HANDLE;
            // SAFETY: both handles are open.
            unsafe {
                let joined = AssignProcessToJobObject(self.0, process) != 0;
                (joined, NtResumeProcess(process) >= 0)
            }
        }

        pub fn terminate(&self) {
            // SAFETY: the handle is open until drop.
            unsafe {
                TerminateJobObject(self.0, 1);
            }
        }
    }

    impl Drop for Job {
        fn drop(&mut self) {
            // Closing doesn't end the processes (git may leave a background gc running).
            // SAFETY: closed once, here.
            unsafe {
                CloseHandle(self.0);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn progress_lines() {
        assert!(is_progress(
            "Receiving objects:  45% (450/1000), 1.2 MiB | 2 MiB/s"
        ));
        assert!(is_progress("remote: Counting objects: 100% (3/3), done."));
        assert!(is_progress("Resolving deltas: 100% (2/2), done."));
        assert!(!is_progress(
            "error: pathspec '50%-off.txt' did not match any file(s) known to git"
        ));
        assert!(!is_progress("remote: Quota 95% used: push rejected"));
    }

    #[test]
    fn config_through_the_environment() {
        let g = Git::default()
            .with_config("submodule.recurse", "true")
            .with_env(vec![("A".into(), "1".into())])
            .with_config("core.quotePath", "false");
        let get = |k: &str| g.env.iter().find(|(x, _)| x == k).map(|(_, v)| v.as_str());
        assert_eq!(get("GIT_CONFIG_COUNT"), Some("2"));
        assert_eq!(
            (get("GIT_CONFIG_KEY_0"), get("GIT_CONFIG_VALUE_0")),
            (Some("submodule.recurse"), Some("true"))
        );
        assert_eq!(get("GIT_CONFIG_KEY_1"), Some("core.quotePath"));
        assert_eq!(get("A"), Some("1"));
    }

    use super::clone_dir_name;

    #[test]
    fn names_from_urls() {
        assert_eq!(
            clone_dir_name("https://github.com/headspace-app/headspace.git"),
            "headspace"
        );
        assert_eq!(clone_dir_name("git@github.com:org/repo.git"), "repo");
        assert_eq!(clone_dir_name("https://example.com/repo/"), "repo");
        assert_eq!(clone_dir_name("/local/path/project"), "project");
        assert_eq!(clone_dir_name(""), "repository");
    }
}
