//! Shared IPC types. Commands are `async` (or cheap) so they never block the UI thread.

use serde::{Serialize, Serializer};

#[derive(Debug, thiserror::Error)]
pub enum CommandError {
    #[error(transparent)]
    Git(#[from] headspace_git::Error),
    #[error(transparent)]
    Hosting(#[from] headspace_hosting::HostingError),
    #[error("{0}")]
    Other(String),
}

impl Serialize for CommandError {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&self.to_string())
    }
}

pub type CmdResult<T = ()> = Result<T, CommandError>;

/// Run blocking repository work off the async runtime's worker threads.
pub async fn blocking<T: Send + 'static>(
    f: impl FnOnce() -> CmdResult<T> + Send + 'static,
) -> CmdResult<T> {
    tauri::async_runtime::spawn_blocking(f)
        .await
        .map_err(|e| CommandError::Other(format!("task failed: {e}")))?
}

#[derive(Debug, Serialize)]
pub struct AppInfo {
    pub name: String,
    pub version: String,
}

#[tauri::command]
pub fn app_info(app: tauri::AppHandle) -> AppInfo {
    let pkg = app.package_info();
    AppInfo {
        name: pkg.name.clone(),
        version: pkg.version.to_string(),
    }
}

/// The git version, or why git can't be run (not installed, wrong path in Settings).
#[tauri::command]
pub async fn git_check(config: tauri::State<'_, crate::config::AppConfig>) -> CmdResult<String> {
    let git = headspace_git::cli::Git::new(config.settings().git.executable.as_deref());
    blocking(move || Ok(git.version()?)).await
}

/// Open a web page (a pull request, a remote's page) in the default browser.
#[tauri::command]
pub fn open_url(url: String) -> CmdResult {
    let launches = crate::platform::browser(crate::platform::CURRENT, &url)
        .ok_or_else(|| CommandError::Other("Only web links can be opened.".into()))?;
    crate::platform::run(&launches)
}
