//! Credential prompts. `git` (GIT_ASKPASS) and `ssh` (SSH_ASKPASS) run this app's own
//! executable with the question as its argument. In that mode (see [`run_helper`]) the process
//! forwards the question over a private Unix socket to the running app, which asks the user
//! and sends the answer back, then exits.
//!
//! Each git operation gets its own socket and a random token, so only the git started by
//! that operation can ask. Answers are never stored here; git's credential helper (e.g. the
//! macOS keychain) remembers them if it is configured to.

use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc;
use std::time::Duration;

use parking_lot::Mutex;
use serde::Serialize;
use tauri::{AppHandle, Emitter, State};

use crate::commands::{CmdResult, CommandError};

const SOCKET_ENV: &str = "HEADSPACE_ASKPASS_SOCKET";
const TOKEN_ENV: &str = "HEADSPACE_ASKPASS_TOKEN";
/// How long a prompt may stay unanswered before the operation gives up.
const ANSWER_TIMEOUT: Duration = Duration::from_secs(600);

/// The question shown to the user (event `askpass`).
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Prompt {
    pub request: u64,
    pub prompt: String,
    /// Hide what is typed (passwords, passphrases, tokens).
    pub secret: bool,
}

pub struct Askpass {
    app: AppHandle,
    pending: Mutex<HashMap<u64, mpsc::Sender<Option<String>>>>,
    next: AtomicU64,
}

impl Askpass {
    pub fn new(app: AppHandle) -> Arc<Self> {
        Arc::new(Self {
            app,
            pending: Mutex::new(HashMap::new()),
            next: AtomicU64::new(1),
        })
    }

    /// Ask the user and wait for the answer (`None` when cancelled or timed out).
    fn ask(&self, prompt: &str) -> Option<String> {
        let request = self.next.fetch_add(1, Ordering::SeqCst);
        let (tx, rx) = mpsc::channel();
        self.pending.lock().insert(request, tx);
        let p = Prompt {
            request,
            prompt: prompt.trim().to_owned(),
            secret: is_secret(prompt),
        };
        if self.app.emit("askpass", p).is_err() {
            self.pending.lock().remove(&request);
            return None;
        }
        let answer = rx.recv_timeout(ANSWER_TIMEOUT).ok().flatten();
        self.pending.lock().remove(&request);
        answer
    }

    fn answer(&self, request: u64, answer: Option<String>) {
        if let Some(tx) = self.pending.lock().remove(&request) {
            let _ = tx.send(answer);
        }
    }
}

fn is_secret(prompt: &str) -> bool {
    let p = prompt.to_lowercase();
    ["password", "passphrase", "token", "pin", "secret"]
        .iter()
        .any(|w| p.contains(w))
}

#[tauri::command]
pub fn askpass_answer(
    askpass: State<'_, Arc<Askpass>>,
    request: u64,
    answer: Option<String>,
) -> CmdResult {
    askpass.answer(request, answer);
    Ok(())
}

#[cfg(unix)]
pub use unix::{Session, run_helper};

#[cfg(unix)]
mod unix {
    use std::hash::{BuildHasher, Hasher};
    use std::io::{BufRead, BufReader, Write};
    use std::os::unix::fs::{DirBuilderExt, PermissionsExt};
    use std::os::unix::net::{UnixListener, UnixStream};
    use std::path::PathBuf;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

    use super::{Askpass, CmdResult, CommandError, SOCKET_ENV, TOKEN_ENV};

    /// Run as the askpass helper if git or ssh started us as one. Returns the exit code.
    pub fn run_helper() -> Option<i32> {
        let socket = std::env::var_os(SOCKET_ENV)?;
        let token = std::env::var(TOKEN_ENV).unwrap_or_default();
        let prompt = std::env::args()
            .nth(1)
            .unwrap_or_default()
            .replace('\n', " ");
        let answer = (|| -> std::io::Result<Option<String>> {
            let mut stream = UnixStream::connect(socket)?;
            writeln!(stream, "{token}")?;
            writeln!(stream, "{prompt}")?;
            let mut reply = String::new();
            BufReader::new(stream).read_line(&mut reply)?;
            Ok(reply
                .strip_prefix("OK ")
                .map(|a| a.trim_end_matches('\n').to_owned()))
        })();
        match answer {
            Ok(Some(a)) => {
                println!("{a}");
                Some(0)
            }
            _ => Some(1),
        }
    }

    fn random_token() -> String {
        // RandomState is seeded from the OS's randomness for every new instance.
        let mut out = String::new();
        for i in 0..2u64 {
            let mut h = std::collections::hash_map::RandomState::new().build_hasher();
            h.write_u64(i ^ std::process::id() as u64);
            out.push_str(&format!("{:016x}", h.finish()));
        }
        out
    }

    static NEXT_SOCKET: AtomicU64 = AtomicU64::new(1);

    /// A socket listening for one operation's prompts; dropped when the operation ends.
    pub struct Session {
        path: PathBuf,
        token: String,
        stop: Arc<AtomicBool>,
    }

    impl Session {
        pub fn start(askpass: Arc<Askpass>) -> CmdResult<Self> {
            let fail = |e: std::io::Error| {
                CommandError::Other(format!("Could not prepare credential prompts: {e}"))
            };
            let dir =
                std::env::temp_dir().join(format!("headspace-askpass-{}", std::process::id()));
            if !dir.is_dir() {
                std::fs::DirBuilder::new()
                    .mode(0o700)
                    .recursive(true)
                    .create(&dir)
                    .map_err(fail)?;
            }
            std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o700)).map_err(fail)?;
            let path = dir.join(format!(
                "{}.sock",
                NEXT_SOCKET.fetch_add(1, Ordering::SeqCst)
            ));
            let _ = std::fs::remove_file(&path);
            let listener = UnixListener::bind(&path).map_err(fail)?;
            let token = random_token();
            let stop = Arc::new(AtomicBool::new(false));

            let (t, s) = (token.clone(), stop.clone());
            std::thread::spawn(move || {
                for stream in listener.incoming() {
                    if s.load(Ordering::SeqCst) {
                        break;
                    }
                    if let Ok(stream) = stream {
                        // One prompt at a time: git asks for the username, then the password.
                        let _ = serve(&askpass, &t, stream);
                    }
                }
            });
            Ok(Self { path, token, stop })
        }

        /// Environment for git so its prompts (and ssh's) come here.
        pub fn env(&self) -> Vec<(String, String)> {
            let exe = std::env::current_exe()
                .map(|p| p.to_string_lossy().into_owned())
                .unwrap_or_default();
            let mut env = vec![
                (
                    SOCKET_ENV.to_owned(),
                    self.path.to_string_lossy().into_owned(),
                ),
                (TOKEN_ENV.to_owned(), self.token.clone()),
                ("GIT_ASKPASS".to_owned(), exe.clone()),
                ("SSH_ASKPASS".to_owned(), exe),
                ("SSH_ASKPASS_REQUIRE".to_owned(), "force".to_owned()),
            ];
            // Older ssh only uses SSH_ASKPASS when DISPLAY is set.
            if std::env::var_os("DISPLAY").is_none() {
                env.push(("DISPLAY".to_owned(), ":0".to_owned()));
            }
            env
        }
    }

    impl Drop for Session {
        fn drop(&mut self) {
            self.stop.store(true, Ordering::SeqCst);
            // Wake the accept loop so its thread ends.
            let _ = UnixStream::connect(&self.path);
            let _ = std::fs::remove_file(&self.path);
        }
    }

    fn serve(askpass: &Askpass, token: &str, stream: UnixStream) -> std::io::Result<()> {
        let mut reader = BufReader::new(stream.try_clone()?);
        let (mut got, mut prompt) = (String::new(), String::new());
        reader.read_line(&mut got)?;
        if got.trim_end() != token {
            return Ok(());
        }
        reader.read_line(&mut prompt)?;
        let mut stream = stream;
        match askpass.ask(&prompt) {
            Some(a) => writeln!(stream, "OK {a}"),
            None => writeln!(stream, "CANCEL"),
        }
    }
}

/// Without Unix sockets (Windows, until phase 4) prompts are not forwarded; credential
/// helpers still work.
#[cfg(not(unix))]
pub struct Session;

#[cfg(not(unix))]
impl Session {
    pub fn start(_: Arc<Askpass>) -> CmdResult<Self> {
        Ok(Self)
    }
    pub fn env(&self) -> Vec<(String, String)> {
        Vec::new()
    }
}

#[cfg(not(unix))]
pub fn run_helper() -> Option<i32> {
    None
}

#[cfg(test)]
mod tests {
    use super::is_secret;

    #[test]
    fn secret_prompts() {
        assert!(is_secret("Password for 'https://me@github.com': "));
        assert!(is_secret(
            "Enter passphrase for key '/Users/me/.ssh/id_ed25519': "
        ));
        assert!(!is_secret("Username for 'https://github.com': "));
        assert!(!is_secret(
            "Are you sure you want to continue connecting (yes/no/[fingerprint])? "
        ));
    }
}
