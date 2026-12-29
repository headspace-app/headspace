//! Native macOS menu bar. Custom items emit a `menu` event carrying the item id; the UI maps
//! ids to actions (ui/src/lib/commands.ts). Shortcuts changed in Preferences replace the
//! defaults here; the menu is rebuilt when they change.

use tauri::menu::{Menu, MenuItemBuilder, SubmenuBuilder};
use tauri::{AppHandle, Emitter, Manager, Runtime};

use crate::config::AppConfig;

/// Custom menu items: id, label, accelerator.
const FILE_ITEMS: &[(&str, &str, Option<&str>)] = &[
    ("new-tab", "New Tab", Some("CmdOrCtrl+T")),
    ("open-repository", "Open Repository…", Some("CmdOrCtrl+O")),
    (
        "clone-repository",
        "Clone Repository…",
        Some("CmdOrCtrl+Shift+N"),
    ),
    ("close-tab", "Close Tab", Some("CmdOrCtrl+W")),
];

const VIEW_ITEMS: &[(&str, &str, Option<&str>)] = &[
    ("show-changes", "Local Changes", Some("CmdOrCtrl+1")),
    ("show-history", "History", Some("CmdOrCtrl+2")),
    ("quick-launch", "Quick Launch…", Some("CmdOrCtrl+P")),
    ("find", "Search Commits…", Some("CmdOrCtrl+F")),
    ("toggle-sidebar", "Toggle Sidebar", Some("CmdOrCtrl+Alt+S")),
    ("toggle-details", "Switch Commit Details Right/Below", None),
];

const REPOSITORY_ITEMS: &[(&str, &str, Option<&str>)] = &[
    ("fetch", "Fetch…", Some("CmdOrCtrl+Shift+F")),
    ("pull", "Pull…", Some("CmdOrCtrl+Shift+L")),
    ("push", "Push…", Some("CmdOrCtrl+Shift+P")),
    ("sync", "Sync", None),
    ("new-branch", "New Branch…", Some("CmdOrCtrl+Shift+B")),
    ("stash", "Stash Changes…", Some("CmdOrCtrl+Shift+S")),
    ("git-flow", "Git Flow…", None),
    ("new-pull-request", "Create Pull Request…", None),
    ("open-terminal", "Open in Terminal", Some("CmdOrCtrl+Alt+T")),
    ("repo-identity", "Name and Email…", None),
];

/// The accelerator for a command: the user's (empty: none), else the default.
fn accelerator(
    overrides: &std::collections::BTreeMap<String, String>,
    id: &str,
    default: Option<&str>,
) -> Option<String> {
    match overrides.get(id) {
        Some(a) if a.is_empty() => None,
        Some(a) => Some(a.clone()),
        None => default.map(str::to_owned),
    }
}

pub fn build<R: Runtime>(app: &AppHandle<R>) -> tauri::Result<Menu<R>> {
    build_with(app, true)
}

/// The menu; without the commands' shortcuts while Preferences records a new one (the menu
/// bar would take the keys first).
pub fn build_with<R: Runtime>(app: &AppHandle<R>, shortcuts: bool) -> tauri::Result<Menu<R>> {
    let overrides = app
        .try_state::<AppConfig>()
        .map(|c| c.settings().shortcuts)
        .unwrap_or_default();
    let item = |(id, label, accel): &(&str, &str, Option<&str>)| {
        let b = || MenuItemBuilder::with_id(*id, *label);
        match accelerator(&overrides, id, *accel).filter(|_| shortcuts) {
            // A shortcut the menu can't parse is left off rather than failing the menu.
            Some(a) => b().accelerator(&a).build(app).or_else(|_| b().build(app)),
            None => b().build(app),
        }
    };

    let settings = item(&("settings", "Preferences…", Some("CmdOrCtrl+,")))?;
    let check_updates = item(&("check-updates", "Check for Updates…", None))?;
    let app_menu = SubmenuBuilder::new(app, "Headspace")
        .about(None)
        .item(&check_updates)
        .separator()
        .item(&settings)
        .separator()
        .services()
        .separator()
        .hide()
        .hide_others()
        .show_all()
        .separator()
        .quit()
        .build()?;

    let mut file = SubmenuBuilder::new(app, "File");
    for i in FILE_ITEMS {
        file = file.item(&item(i)?);
    }
    let file = file.build()?;

    let edit = SubmenuBuilder::new(app, "Edit")
        .undo()
        .redo()
        .separator()
        .cut()
        .copy()
        .paste()
        .select_all()
        .build()?;

    let mut view = SubmenuBuilder::new(app, "View");
    for i in VIEW_ITEMS {
        view = view.item(&item(i)?);
    }
    let view = view.separator().fullscreen().build()?;

    let mut repository = SubmenuBuilder::new(app, "Repository");
    for (n, i) in REPOSITORY_ITEMS.iter().enumerate() {
        // Network actions, then branch, stash and git flow, then pull requests, then the
        // terminal and the repository's name and email.
        if n == 4 || n == 7 || n == 8 {
            repository = repository.separator();
        }
        repository = repository.item(&item(i)?);
    }
    let repository = repository.build()?;

    let window = SubmenuBuilder::new(app, "Window")
        .minimize()
        .maximize()
        .separator()
        .close_window()
        .build()?;

    Menu::with_items(app, &[&app_menu, &file, &edit, &view, &repository, &window])
}

pub fn forward_event<R: Runtime>(app: &AppHandle<R>, id: &str) {
    if let Err(e) = app.emit("menu", id) {
        tracing::warn!(error = %e, id, "could not forward menu event");
    }
}
