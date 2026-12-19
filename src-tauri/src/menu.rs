//! Native macOS menu bar. Custom items emit a `menu` event carrying the item id; the UI maps
//! ids to actions (ui/src/lib/commands.ts).

use tauri::menu::{Menu, MenuItemBuilder, SubmenuBuilder};
use tauri::{AppHandle, Emitter, Runtime};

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
    ("quick-launch", "Quick Launch…", Some("CmdOrCtrl+P")),
    ("find", "Search Commits…", Some("CmdOrCtrl+F")),
    ("toggle-sidebar", "Toggle Sidebar", Some("CmdOrCtrl+Alt+S")),
];

const REPOSITORY_ITEMS: &[(&str, &str, Option<&str>)] = &[
    ("fetch", "Fetch…", Some("CmdOrCtrl+Shift+F")),
    ("pull", "Pull…", Some("CmdOrCtrl+Shift+L")),
    ("push", "Push…", Some("CmdOrCtrl+Shift+P")),
    ("sync", "Sync", None),
    ("new-branch", "New Branch…", Some("CmdOrCtrl+Shift+B")),
    ("stash", "Stash Changes…", Some("CmdOrCtrl+Shift+S")),
    ("new-pull-request", "Create Pull Request…", None),
    ("open-terminal", "Open in Terminal", Some("CmdOrCtrl+Alt+T")),
];

pub fn build<R: Runtime>(app: &AppHandle<R>) -> tauri::Result<Menu<R>> {
    let item = |(id, label, accel): &(&str, &str, Option<&str>)| {
        let b = MenuItemBuilder::with_id(*id, *label);
        match accel {
            Some(a) => b.accelerator(*a).build(app),
            None => b.build(app),
        }
    };

    let settings = MenuItemBuilder::with_id("settings", "Settings…")
        .accelerator("CmdOrCtrl+,")
        .build(app)?;
    let app_menu = SubmenuBuilder::new(app, "Headspace")
        .about(None)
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
        // Network actions, then branch and stash, then pull requests, then the terminal.
        if n == 4 || n == 6 || n == 7 {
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
