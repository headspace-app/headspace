//! What differs between macOS, Windows and Linux when handing things to other apps: showing
//! a file in the file manager and opening a terminal. The commands are built by pure
//! functions (tested for every platform on any machine) and run by [`run`].

use std::path::{Path, PathBuf};

use crate::commands::{CmdResult, CommandError};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Os {
    Mac,
    Windows,
    Linux,
}

pub const CURRENT: Os = if cfg!(target_os = "macos") {
    Os::Mac
} else if cfg!(windows) {
    Os::Windows
} else {
    Os::Linux
};

/// A program to start.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Launch {
    pub program: String,
    pub args: Vec<String>,
    /// Passed to the program exactly as written (Windows Explorer's `/select,"…"`).
    pub raw_args: Vec<String>,
    pub cwd: Option<PathBuf>,
    /// Windows: a console program that needs its own console window (PowerShell, cmd).
    pub new_console: bool,
    /// Wait for it and treat a failure as "try the next one" (for fallbacks).
    pub wait: bool,
}

impl Launch {
    fn new(program: &str, args: &[&str]) -> Self {
        Self {
            program: program.to_owned(),
            args: args.iter().map(|a| (*a).to_owned()).collect(),
            raw_args: Vec::new(),
            cwd: None,
            new_console: false,
            wait: false,
        }
    }
    fn arg(mut self, a: impl Into<String>) -> Self {
        self.args.push(a.into());
        self
    }
    fn cwd(mut self, dir: &Path) -> Self {
        self.cwd = Some(dir.to_path_buf());
        self
    }
}

/// Show `path` in Finder, File Explorer or the Linux file manager (selected when it exists,
/// otherwise its folder is opened). Alternatives in order of preference.
pub fn reveal(os: Os, path: &Path, exists: bool) -> Vec<Launch> {
    let shown = path.display().to_string();
    let folder = path.parent().unwrap_or(path);
    match os {
        Os::Mac if exists => vec![Launch::new("open", &["-R"]).arg(shown)],
        Os::Mac => vec![Launch::new("open", &[]).arg(folder.display().to_string())],
        Os::Windows if exists => {
            // Explorer wants `/select,"C:\path"` as one unquoted argument.
            let mut l = Launch::new("explorer.exe", &[]);
            l.raw_args
                .push(format!("/select,\"{}\"", shown.replace('/', "\\")));
            vec![l]
        }
        Os::Windows => vec![
            Launch::new("explorer.exe", &[]).arg(folder.display().to_string().replace('/', "\\")),
        ],
        Os::Linux => {
            let mut out = Vec::new();
            if exists {
                // Most file managers (Files, Dolphin, Nemo, Caja, Thunar) select the item.
                let mut l = Launch::new(
                    "dbus-send",
                    &[
                        "--session",
                        "--print-reply",
                        "--dest=org.freedesktop.FileManager1",
                        "--type=method_call",
                        "/org/freedesktop/FileManager1",
                        "org.freedesktop.FileManager1.ShowItems",
                    ],
                )
                .arg(format!("array:string:{}", file_uri(path)))
                .arg("string:");
                l.wait = true;
                out.push(l);
            }
            out.push(Launch::new("xdg-open", &[]).arg(folder.display().to_string()));
            out
        }
    }
}

/// Open a web page in the default browser. Only `https://` (and `http://`) URLs, so a link
/// from a commit message or GitHub can't start a program or open a local file.
pub fn browser(os: Os, url: &str) -> Option<Vec<Launch>> {
    let lower = url.to_ascii_lowercase();
    let web = lower.starts_with("https://") || lower.starts_with("http://");
    // Email links open the mail app.
    let mail = lower
        .strip_prefix("mailto:")
        .is_some_and(|to| to.contains('@'));
    if !(web || mail)
        || url
            .chars()
            .any(|c| c.is_whitespace() || c.is_control() || c == '"')
    {
        return None;
    }
    Some(match os {
        Os::Mac => vec![Launch::new("open", &[]).arg(url)],
        // Not `cmd /c start`: cmd would treat `&` in the URL as a command separator.
        Os::Windows => vec![Launch::new("rundll32.exe", &["url.dll,FileProtocolHandler"]).arg(url)],
        Os::Linux => vec![Launch::new("xdg-open", &[]).arg(url)],
    })
}

/// `file://` URI with everything but unreserved characters and `/` percent-encoded.
fn file_uri(path: &Path) -> String {
    let mut out = String::from("file://");
    for b in path.to_string_lossy().bytes() {
        if b.is_ascii_alphanumeric() || b"-._~/".contains(&b) {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

/// Terminals tried, in order, when none is set on Linux.
const LINUX_TERMINALS: &[&str] = &[
    "x-terminal-emulator",
    "gnome-terminal",
    "kgx",
    "konsole",
    "xfce4-terminal",
    "tilix",
    "kitty",
    "alacritty",
    "wezterm",
    "foot",
    "xterm",
];

/// The default terminal app for the platform, as shown in Settings.
pub fn default_terminal(os: Os) -> &'static str {
    match os {
        Os::Mac => "Terminal",
        Os::Windows => "Windows Terminal",
        Os::Linux => "",
    }
}

/// Open `app` (from Settings; empty for the default) in `dir`. `found` says whether a program
/// is on `PATH`; `env_terminal` is `$TERMINAL` on Linux.
pub fn terminal(
    os: Os,
    app: &str,
    dir: &Path,
    found: impl Fn(&str) -> bool,
    env_terminal: Option<&str>,
) -> Result<Launch, String> {
    let app = app.trim();
    let d = dir.display().to_string();
    match os {
        Os::Mac => {
            let app = if app.is_empty() {
                default_terminal(os)
            } else {
                app
            };
            // `open` returns at once; waiting tells us if the app doesn't exist.
            let mut l = Launch::new("open", &["-a", app]).arg(d);
            l.wait = true;
            Ok(l)
        }
        Os::Windows => {
            let app = if app.is_empty() {
                default_terminal(os)
            } else {
                app
            };
            let console = |program: &str, args: &[&str]| {
                let mut l = Launch::new(program, args).cwd(dir);
                l.new_console = true;
                l
            };
            Ok(match app.to_lowercase().as_str() {
                "windows terminal" | "wt" | "wt.exe" if found("wt.exe") => {
                    Launch::new("wt.exe", &["-d"]).arg(d)
                }
                // Without Windows Terminal (older Windows 10), PowerShell.
                "windows terminal" | "wt" | "wt.exe" | "powershell" | "windows powershell" => {
                    console("powershell.exe", &["-NoExit"])
                }
                "pwsh" | "powershell 7" => console("pwsh.exe", &["-NoExit"]),
                "command prompt" | "cmd" | "cmd.exe" => console("cmd.exe", &["/K"]),
                "git bash" => Launch::new("git-bash.exe", &[]).arg(format!("--cd={d}")),
                // Anything else: start it in the folder.
                _ => console(app, &[]),
            })
        }
        Os::Linux => {
            let chosen = if !app.is_empty() {
                app.to_owned()
            } else if let Some(t) = env_terminal.filter(|t| !t.trim().is_empty()) {
                t.trim().to_owned()
            } else {
                LINUX_TERMINALS
                    .iter()
                    .find(|t| found(t))
                    .map(|t| (*t).to_owned())
                    .ok_or("No terminal app found. Set one in Settings.")?
            };
            let name = Path::new(&chosen)
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_else(|| chosen.clone());
            // Each one also starts in its working directory; these flags make sure.
            let l = Launch::new(&chosen, &[]).cwd(dir);
            Ok(match name.as_str() {
                "gnome-terminal" | "xfce4-terminal" | "tilix" | "kgx" | "foot" => {
                    l.arg(format!("--working-directory={d}"))
                }
                "konsole" => l.arg("--workdir").arg(d),
                "kitty" => l.arg("--directory").arg(d),
                "alacritty" => l.arg("--working-directory").arg(d),
                "wezterm" => l.arg("start").arg("--cwd").arg(d),
                _ => l,
            })
        }
    }
}

/// Whether `program` can be found on `PATH`.
pub fn on_path(program: &str) -> bool {
    let Some(paths) = std::env::var_os("PATH") else {
        return false;
    };
    std::env::split_paths(&paths).any(|dir| {
        let p = dir.join(program);
        p.is_file() || (cfg!(windows) && p.with_extension("exe").is_file())
    })
}

/// Start the first launch that works.
pub fn run(launches: &[Launch]) -> CmdResult {
    let mut last = String::from("nothing to run");
    for l in launches {
        let mut cmd = std::process::Command::new(&l.program);
        cmd.args(&l.args)
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null());
        if let Some(d) = &l.cwd {
            cmd.current_dir(d);
        }
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            for a in &l.raw_args {
                cmd.raw_arg(a);
            }
            const CREATE_NEW_CONSOLE: u32 = 0x0000_0010;
            if l.new_console {
                cmd.creation_flags(CREATE_NEW_CONSOLE);
            } else {
                headspace_git::cli::hide_console(&mut cmd);
            }
        }
        #[cfg(not(windows))]
        cmd.args(&l.raw_args);
        let result = if l.wait {
            cmd.status().map(|s| s.success())
        } else {
            cmd.spawn().map(|_| true)
        };
        match result {
            Ok(true) => return Ok(()),
            Ok(false) => last = format!("{} did not succeed", l.program),
            Err(e) => last = format!("could not run {}: {e}", l.program),
        }
    }
    Err(CommandError::Other(format!("Could not open it: {last}.")))
}

#[cfg(test)]
mod tests {
    use super::*;

    const NONE: fn(&str) -> bool = |_| false;
    const ALL: fn(&str) -> bool = |_| true;

    #[test]
    fn opens_only_web_links() {
        let url = "https://github.com/o/r/pull/1?a=1&b=2";
        assert_eq!(
            browser(Os::Mac, url).unwrap()[0].args,
            ["https://github.com/o/r/pull/1?a=1&b=2"]
        );
        let w = &browser(Os::Windows, url).unwrap()[0];
        assert_eq!((w.program.as_str(), w.args.len()), ("rundll32.exe", 2));
        assert_eq!(
            browser(Os::Linux, "HTTP://x.example").unwrap()[0].program,
            "xdg-open"
        );
        assert!(browser(Os::Mac, "mailto:me@example.com?subject=Hi").is_some());
        for bad in [
            "file:///etc/passwd",
            "javascript:alert(1)",
            "/Applications/Calculator.app",
            "https://a b",
            "https://x\"\"",
            "mailto:",
            "mailto:a b@c.d",
        ] {
            assert!(browser(Os::Mac, bad).is_none(), "{bad}");
        }
    }

    #[test]
    fn reveal_on_each_platform() {
        let p = Path::new("/repo/src/a b.rs");
        assert_eq!(reveal(Os::Mac, p, true)[0].args, ["-R", "/repo/src/a b.rs"]);
        assert_eq!(reveal(Os::Mac, p, false)[0].args, ["/repo/src"]);

        let w = Path::new("C:/repo/src/a b.rs");
        let l = &reveal(Os::Windows, w, true)[0];
        assert_eq!(
            (l.program.as_str(), l.raw_args.as_slice()),
            (
                "explorer.exe",
                &[r#"/select,"C:\repo\src\a b.rs""#.to_owned()][..]
            )
        );

        let linux = reveal(Os::Linux, p, true);
        assert_eq!(linux[0].program, "dbus-send");
        assert!(
            linux[0]
                .args
                .contains(&"array:string:file:///repo/src/a%20b.rs".to_owned())
        );
        assert_eq!(linux[1].args, ["/repo/src"]);
        assert_eq!(reveal(Os::Linux, p, false).len(), 1);
    }

    #[test]
    fn terminals_on_each_platform() {
        let d = Path::new("/work/repo");
        let mac = terminal(Os::Mac, "", d, NONE, None).unwrap();
        assert_eq!(mac.args, ["-a", "Terminal", "/work/repo"]);
        assert_eq!(
            terminal(Os::Mac, "iTerm", d, NONE, None).unwrap().args[1],
            "iTerm"
        );

        let wt = terminal(Os::Windows, "", d, ALL, None).unwrap();
        assert_eq!(
            (wt.program.as_str(), wt.args.as_slice()),
            ("wt.exe", &["-d".to_owned(), "/work/repo".to_owned()][..])
        );
        let ps = terminal(Os::Windows, "Windows Terminal", d, NONE, None).unwrap();
        assert_eq!(ps.program, "powershell.exe");
        assert!(ps.new_console && ps.cwd.as_deref() == Some(d));
        assert_eq!(
            terminal(Os::Windows, "Command Prompt", d, NONE, None)
                .unwrap()
                .args,
            ["/K"]
        );

        let found = |t: &str| t == "konsole";
        let k = terminal(Os::Linux, "", d, found, None).unwrap();
        assert_eq!(
            (k.program.as_str(), k.args.as_slice()),
            (
                "konsole",
                &["--workdir".to_owned(), "/work/repo".to_owned()][..]
            )
        );
        let g = terminal(Os::Linux, "", d, ALL, Some("gnome-terminal")).unwrap();
        assert_eq!(g.args, ["--working-directory=/work/repo"]);
        assert!(terminal(Os::Linux, "", d, NONE, None).is_err());
        let custom = terminal(Os::Linux, "/opt/bin/myterm", d, NONE, None).unwrap();
        assert!(custom.args.is_empty() && custom.cwd.as_deref() == Some(d));
    }
}
