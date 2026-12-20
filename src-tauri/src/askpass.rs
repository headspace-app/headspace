//! Credential prompts. `git` (GIT_ASKPASS) and `ssh` (SSH_ASKPASS) run this app's own
//! executable with the question as its argument. In that mode (see [`run_helper`]) the process
//! forwards the question to the running app, which asks the user and sends the answer back,
//! then exits. The connection is a Unix socket in a private folder on macOS and Linux, and a
//! loopback TCP port on Windows (where Rust has no Unix sockets).
//!
//! Each git operation gets its own socket and a random token, so only the git started by
//! that operation can ask. Answers are never stored here; git's credential helper (e.g. the
//! macOS keychain) remembers them if it is configured to.
//!
//! git's HTTPS questions for a host with a signed-in account (Settings → Accounts) are
//! answered without asking: the account's login and token.

use std::collections::HashMap;
use std::hash::{BuildHasher, Hasher};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
#[cfg(unix)]
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc;
use std::time::Duration;

use parking_lot::Mutex;
use serde::Serialize;
use tauri::State;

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

/// Shows a prompt to the user (the app emits the `askpass` event); false if it couldn't.
type Show = Box<dyn Fn(&Prompt) -> bool + Send + Sync>;

/// What git asks for over HTTPS.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Field {
    Username,
    Password,
}

/// Answers a question without asking (from a signed-in account), given the field and host.
type Known = Box<dyn Fn(Field, &str) -> Option<String> + Send + Sync>;

/// `Username for 'https://github.com': ` and `Password for 'https://me@github.com': `: which
/// field, for which host (lowercase, without user or port). Only HTTPS.
pub fn git_question(prompt: &str) -> Option<(Field, String)> {
    let p = prompt.trim();
    let (field, rest) = if let Some(r) = p.strip_prefix("Username for '") {
        (Field::Username, r)
    } else {
        (Field::Password, p.strip_prefix("Password for '")?)
    };
    let url = rest.split('\'').next()?;
    let authority = url.strip_prefix("https://")?.split('/').next()?;
    let host = authority
        .rsplit('@')
        .next()?
        .split(':')
        .next()?
        .to_lowercase();
    (!host.is_empty()).then_some((field, host))
}

pub struct Askpass {
    show: Show,
    known: Known,
    pending: Mutex<HashMap<u64, mpsc::Sender<Option<String>>>>,
    next: AtomicU64,
}

impl Askpass {
    pub fn new(
        show: impl Fn(&Prompt) -> bool + Send + Sync + 'static,
        known: impl Fn(Field, &str) -> Option<String> + Send + Sync + 'static,
    ) -> Arc<Self> {
        Arc::new(Self {
            show: Box::new(show),
            known: Box::new(known),
            pending: Mutex::new(HashMap::new()),
            next: AtomicU64::new(1),
        })
    }

    /// Answer from a signed-in account, or ask the user and wait for the answer (`None` when
    /// cancelled or timed out).
    fn ask(&self, prompt: &str, interactive: bool) -> Option<String> {
        if let Some(answer) = git_question(prompt).and_then(|(f, host)| (self.known)(f, &host)) {
            return Some(answer);
        }
        if !interactive {
            return None;
        }
        let request = self.next.fetch_add(1, Ordering::SeqCst);
        let (tx, rx) = mpsc::channel();
        self.pending.lock().insert(request, tx);
        let p = Prompt {
            request,
            prompt: prompt.trim().to_owned(),
            secret: is_secret(prompt),
        };
        if !(self.show)(&p) {
            self.pending.lock().remove(&request);
            return None;
        }
        let answer = rx.recv_timeout(ANSWER_TIMEOUT).ok().flatten();
        self.pending.lock().remove(&request);
        answer
    }

    pub fn answer(&self, request: u64, answer: Option<String>) {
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

/// Where the running app listens, as passed to the helper (`unix:<path>` or `tcp:<addr>`).
#[derive(Debug, Clone)]
enum Address {
    #[cfg(unix)]
    Unix(PathBuf),
    Tcp(std::net::SocketAddr),
}

impl Address {
    fn encode(&self) -> String {
        match self {
            #[cfg(unix)]
            Address::Unix(p) => format!("unix:{}", p.display()),
            Address::Tcp(a) => format!("tcp:{a}"),
        }
    }

    fn decode(s: &str) -> Option<Self> {
        if let Some(a) = s.strip_prefix("tcp:") {
            return a.parse().ok().map(Address::Tcp);
        }
        #[cfg(unix)]
        if let Some(p) = s.strip_prefix("unix:") {
            return Some(Address::Unix(p.into()));
        }
        None
    }

    /// Connect and ask: the token, then the prompt; the reply is `OK <answer>` or `CANCEL`.
    fn ask(&self, token: &str, prompt: &str) -> std::io::Result<Option<String>> {
        match self {
            #[cfg(unix)]
            Address::Unix(p) => {
                exchange(std::os::unix::net::UnixStream::connect(p)?, token, prompt)
            }
            Address::Tcp(a) => exchange(TcpStream::connect(a)?, token, prompt),
        }
    }

    /// Unblock the accept loop (it then sees the stop flag).
    fn wake(&self) {
        match self {
            #[cfg(unix)]
            Address::Unix(p) => {
                let _ = std::os::unix::net::UnixStream::connect(p);
                let _ = std::fs::remove_file(p);
            }
            Address::Tcp(a) => {
                let _ = TcpStream::connect(a);
            }
        }
    }
}

fn exchange(
    mut stream: impl Read + Write,
    token: &str,
    prompt: &str,
) -> std::io::Result<Option<String>> {
    let prompt = prompt.replace(['\n', '\r'], " ");
    write!(stream, "{token}\n{prompt}\n")?;
    stream.flush()?;
    let mut reply = String::new();
    BufReader::new(stream).read_line(&mut reply)?;
    Ok(reply
        .strip_prefix("OK ")
        .map(|a| a.trim_end_matches(['\n', '\r']).to_owned()))
}

/// Run as the askpass helper if git or ssh started us as one. Returns the exit code.
pub fn run_helper() -> Option<i32> {
    let address = std::env::var(SOCKET_ENV).ok()?;
    let token = std::env::var(TOKEN_ENV).unwrap_or_default();
    let prompt = std::env::args().nth(1).unwrap_or_default();
    match Address::decode(&address).map(|a| a.ask(&token, &prompt)) {
        Some(Ok(Some(answer))) => {
            println!("{answer}");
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

/// Answer one connection: check the token, ask the user, reply.
fn serve(
    askpass: &Askpass,
    token: &str,
    interactive: bool,
    stream: impl Read + Write,
) -> std::io::Result<()> {
    let mut reader = BufReader::new(stream);
    let (mut got, mut prompt) = (String::new(), String::new());
    // Read the whole request before answering, even with a wrong token: on Windows, closing
    // a socket with unread data resets the connection instead of closing it.
    reader.read_line(&mut got)?;
    reader.read_line(&mut prompt)?;
    let answer = if got.trim_end() == token {
        askpass.ask(&prompt, interactive)
    } else {
        None
    };
    let reply = match answer {
        Some(a) => format!("OK {a}\n"),
        None => "CANCEL\n".to_owned(),
    };
    let stream = reader.get_mut();
    stream.write_all(reply.as_bytes())?;
    stream.flush()
}

/// Accept connections one at a time (git asks for the username, then the password) until
/// stopped.
fn accept_loop<S: Read + Write>(
    askpass: Arc<Askpass>,
    token: String,
    interactive: bool,
    stop: Arc<AtomicBool>,
    mut accept: impl FnMut() -> std::io::Result<S> + Send + 'static,
) {
    std::thread::spawn(move || {
        loop {
            let stream = accept();
            if stop.load(Ordering::SeqCst) {
                break;
            }
            if let Ok(s) = stream {
                let _ = serve(&askpass, &token, interactive, s);
            }
        }
    });
}

#[cfg(unix)]
static NEXT_SOCKET: AtomicU64 = AtomicU64::new(1);

/// Where one operation's prompts are received; dropped when the operation ends.
pub struct Session {
    address: Address,
    token: String,
    /// False for background work: only signed-in accounts answer, nobody is asked.
    interactive: bool,
    stop: Arc<AtomicBool>,
}

fn fail(e: std::io::Error) -> CommandError {
    CommandError::Other(format!("Could not prepare credential prompts: {e}"))
}

impl Session {
    pub fn start(askpass: Arc<Askpass>) -> CmdResult<Self> {
        Self::start_as(askpass, true)
    }

    /// For background work (automatic fetch): never shows a prompt.
    pub fn start_quiet(askpass: Arc<Askpass>) -> CmdResult<Self> {
        Self::start_as(askpass, false)
    }

    fn start_as(askpass: Arc<Askpass>, interactive: bool) -> CmdResult<Self> {
        #[cfg(unix)]
        return Self::start_unix(askpass, interactive);
        #[cfg(not(unix))]
        return Self::start_tcp(askpass, interactive);
    }

    /// A socket in a folder only this user can open.
    #[cfg(unix)]
    fn start_unix(askpass: Arc<Askpass>, interactive: bool) -> CmdResult<Self> {
        use std::os::unix::fs::{DirBuilderExt, PermissionsExt};
        let dir = std::env::temp_dir().join(format!("headspace-askpass-{}", std::process::id()));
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
        let listener = std::os::unix::net::UnixListener::bind(&path).map_err(fail)?;
        let session = Self::new(Address::Unix(path), interactive);
        accept_loop(
            askpass,
            session.token.clone(),
            session.interactive,
            session.stop.clone(),
            move || listener.accept().map(|(s, _)| s),
        );
        Ok(session)
    }

    /// A loopback port; the token keeps other programs out.
    #[cfg_attr(unix, allow(dead_code))]
    fn start_tcp(askpass: Arc<Askpass>, interactive: bool) -> CmdResult<Self> {
        let listener = TcpListener::bind(("127.0.0.1", 0)).map_err(fail)?;
        let session = Self::new(
            Address::Tcp(listener.local_addr().map_err(fail)?),
            interactive,
        );
        accept_loop(
            askpass,
            session.token.clone(),
            session.interactive,
            session.stop.clone(),
            move || listener.accept().map(|(s, _)| s),
        );
        Ok(session)
    }

    fn new(address: Address, interactive: bool) -> Self {
        Self {
            address,
            token: random_token(),
            interactive,
            stop: Arc::new(AtomicBool::new(false)),
        }
    }

    /// Environment for git so its prompts (and ssh's) come here.
    pub fn env(&self) -> Vec<(String, String)> {
        let exe = std::env::current_exe()
            .map(|p| p.to_string_lossy().into_owned())
            .unwrap_or_default();
        let mut env = vec![
            (SOCKET_ENV.to_owned(), self.address.encode()),
            (TOKEN_ENV.to_owned(), self.token.clone()),
            ("GIT_ASKPASS".to_owned(), exe.clone()),
            ("SSH_ASKPASS".to_owned(), exe),
            ("SSH_ASKPASS_REQUIRE".to_owned(), "force".to_owned()),
        ];
        // Older ssh only uses SSH_ASKPASS when DISPLAY is set.
        if cfg!(unix) && std::env::var_os("DISPLAY").is_none() {
            env.push(("DISPLAY".to_owned(), ":0".to_owned()));
        }
        env
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        self.address.wake();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_git_questions() {
        let gh = |f| Some((f, "github.com".to_owned()));
        assert_eq!(
            git_question("Username for 'https://github.com': "),
            gh(Field::Username)
        );
        assert_eq!(
            git_question("Password for 'https://imraheel@github.com': "),
            gh(Field::Password)
        );
        assert_eq!(
            git_question("Password for 'https://me@Git.Corp.example:8443': "),
            Some((Field::Password, "git.corp.example".to_owned()))
        );
        assert_eq!(git_question("Password for 'http://github.com': "), None);
        assert_eq!(
            git_question("Enter passphrase for key '/Users/me/.ssh/id_ed25519': "),
            None
        );
        assert_eq!(git_question("Username for 'https://': "), None);
    }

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

    /// An askpass whose "user" answers every prompt with `reply` (None = Cancel).
    fn answering(reply: Option<&'static str>) -> Arc<Askpass> {
        let slot: Arc<Mutex<Option<Arc<Askpass>>>> = Arc::new(Mutex::new(None));
        let s = slot.clone();
        let a = Askpass::new(
            move |p| {
                let (s, request) = (s.clone(), p.request);
                std::thread::spawn(move || {
                    let a = s.lock().clone().unwrap();
                    a.answer(request, reply.map(str::to_owned));
                });
                true
            },
            |f, host| match (f, host) {
                (Field::Password, "github.com") => Some("account-token".to_owned()),
                _ => None,
            },
        );
        *slot.lock() = Some(a.clone());
        a
    }

    #[test]
    fn answers_from_accounts_without_asking() {
        // The user would answer "typed"; the account answers first for github.com only.
        let a = answering(Some("typed"));
        let ask = |p, interactive| a.ask(p, interactive);
        let gh = "Password for 'https://me@github.com': ";
        let other = "Password for 'https://gitlab.com': ";
        assert_eq!(ask(gh, true).as_deref(), Some("account-token"));
        assert_eq!(
            ask("Username for 'https://github.com': ", true).as_deref(),
            Some("typed")
        );
        assert_eq!(ask(other, true).as_deref(), Some("typed"));
        // In the background, only accounts answer.
        assert_eq!(ask(gh, false).as_deref(), Some("account-token"));
        assert_eq!(ask(other, false), None);
    }

    fn round_trip(session: &Session) -> (Option<String>, Option<String>) {
        let env: HashMap<_, _> = session.env().into_iter().collect();
        let address = Address::decode(&env[SOCKET_ENV]).unwrap();
        let ok = address
            .ask(&env[TOKEN_ENV], "Password for 'https://x': ")
            .unwrap();
        let wrong = address.ask("not-the-token", "Password: ").unwrap();
        (ok, wrong)
    }

    #[test]
    fn tcp_round_trip() {
        let s = Session::start_tcp(answering(Some("s3cret pass")), true).unwrap();
        assert_eq!(round_trip(&s), (Some("s3cret pass".into()), None));
        let cancelled = Session::start_tcp(answering(None), true).unwrap();
        assert_eq!(round_trip(&cancelled).0, None);
    }

    #[cfg(unix)]
    #[test]
    fn unix_round_trip() {
        let s = Session::start(answering(Some("pw"))).unwrap();
        assert_eq!(round_trip(&s), (Some("pw".into()), None));
    }
}
