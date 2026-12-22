// Prevents an extra console window on Windows in release builds.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod accounts;
mod askpass;
mod commands;
mod config;
mod history;
mod linked;
mod manager;
mod markdown;
#[cfg(target_os = "macos")]
mod menu;
mod ops;
mod platform;
mod pulls;
mod repo;
mod state;
mod watcher;
mod working;

use tauri::Manager;
use tracing_subscriber::EnvFilter;

fn main() {
    // Started by git or ssh to ask for credentials: answer and exit, no window.
    if let Some(code) = askpass::run_helper() {
        std::process::exit(code);
    }

    #[cfg(target_os = "linux")]
    webkit_workarounds();

    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_env("HEADSPACE_LOG").unwrap_or_else(|_| EnvFilter::new("info")),
        )
        .init();

    let builder = tauri::Builder::default();
    // macOS has a menu bar; on Windows and Linux the same commands are in the title bar's
    // menu button and bound as shortcuts in the UI (a native menu bar there would sit inside
    // the frameless window).
    #[cfg(target_os = "macos")]
    let builder = builder
        .menu(menu::build)
        .on_menu_event(|app, event| menu::forward_event(app, event.id().as_ref()));

    builder
        .plugin(
            // Only the main window's size and position are remembered; diff windows each get
            // a new label and would otherwise pile up in the saved state.
            tauri_plugin_window_state::Builder::default()
                .with_filter(|label| label == "main")
                .build(),
        )
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_process::init())
        .manage(config::AppConfig::load())
        .manage(state::StateStore::load())
        .manage(repo::Repos::default())
        .manage(accounts::Hosting::load())
        .setup(|app| {
            let handle = app.handle().clone();
            let accounts = app.handle().clone();
            app.manage(askpass::Askpass::new(
                move |p| tauri::Emitter::emit(&handle, "askpass", p).is_ok(),
                // HTTPS sign-in for hosts with an account: its login and token.
                move |field, host| {
                    let (login, token) = accounts.state::<accounts::Hosting>().credentials(host)?;
                    Some(match field {
                        askpass::Field::Username => login,
                        askpass::Field::Password => token,
                    })
                },
            ));
            Ok(())
        })
        // Diff, tool and Preferences windows belong to the main window: closing it quits the app.
        .on_window_event(|window, event| {
            if !matches!(event, tauri::WindowEvent::Destroyed) {
                return;
            }
            if window.label() == "main" {
                window.app_handle().exit(0);
            }
            // Closed while recording a shortcut: the menu bar gets its shortcuts back.
            #[cfg(target_os = "macos")]
            if window.label() == "preferences" {
                if let Ok(menu) = menu::build(window.app_handle()) {
                    let _ = window.app_handle().set_menu(menu);
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            commands::app_info,
            commands::git_check,
            commands::open_url,
            accounts::accounts_list,
            accounts::account_add_token,
            accounts::account_sign_in_start,
            accounts::account_sign_in_finish,
            accounts::account_sign_in_cancel,
            accounts::account_remove,
            accounts::repo_hosted_remotes,
            pulls::repo_pull_requests,
            pulls::repo_pull_request,
            pulls::repo_create_pull_request,
            pulls::repo_merge_pull_request,
            pulls::repo_set_pull_request_open,
            pulls::repo_pull_request_comment,
            pulls::repo_pull_request_line_comment,
            pulls::repo_pull_request_review,
            pulls::repo_branch_pull_requests,
            pulls::repo_pull_request_defaults,
            ops::repo_checkout_pull_request,
            config::settings_get,
            config::settings_save,
            state::state_get,
            state::state_save_tabs,
            state::recent_remove,
            state::library_save,
            state::workspace_create,
            state::workspace_rename,
            state::workspace_switch,
            state::workspace_delete,
            manager::repo_summary,
            manager::repo_statistics,
            manager::repos_scan,
            manager::repo_init,
            manager::git_identity,
            manager::git_set_identity,
            manager::repo_identity,
            manager::repo_set_identity,
            manager::repos_status,
            markdown::markdown_render,
            config::menu_shortcuts,
            config::shortcuts_export,
            config::shortcuts_import,
            linked::repo_submodule_update,
            linked::repo_submodule_add,
            linked::repo_submodule_sync,
            linked::repo_submodule_remove,
            linked::repo_worktree_folder,
            linked::repo_worktree_add,
            linked::repo_worktree_remove,
            linked::repo_worktree_prune,
            linked::repo_worktree_lock,
            linked::repo_lfs_info,
            linked::repo_lfs_install,
            linked::repo_lfs_pull,
            linked::repo_lfs_locks,
            linked::repo_lfs_lock,
            linked::repo_lfs_track,
            linked::repo_flow_config,
            linked::repo_flow_init,
            linked::repo_flow_start,
            linked::repo_flow_finish,
            repo::repo_open,
            repo::repo_close,
            repo::repo_save_branch_prefs,
            repo::repo_info,
            repo::repo_change_count,
            repo::repo_refs,
            repo::repo_history,
            repo::repo_history_page,
            repo::repo_find_commit,
            repo::repo_commit,
            repo::repo_file_diff,
            repo::repo_tree,
            repo::repo_blob,
            repo::repo_blob_bytes,
            repo::clone_default_name,
            repo::repo_clone,
            history::repo_cherry_pick,
            history::repo_revert,
            history::repo_reset,
            history::repo_rebase_plan,
            history::repo_rebase_interactive,
            history::repo_blame,
            history::repo_file_history,
            history::repo_search,
            history::repo_contributors,
            history::repo_read_file,
            history::repo_resolve_file,
            working::repo_status,
            working::repo_case_problems,
            working::repo_case_rename,
            working::repo_working_diff,
            working::repo_working_bytes,
            working::repo_stage,
            working::repo_unstage,
            working::repo_discard,
            working::repo_apply_lines,
            working::repo_create_commit,
            working::repo_head_message,
            working::repo_recent_messages,
            working::repo_stash_save,
            working::repo_stash_apply,
            working::repo_stash_drop,
            working::repo_switch_branch,
            working::repo_ignore,
            working::repo_reveal,
            askpass::askpass_answer,
            ops::repo_fetch,
            ops::repo_fetch_quietly,
            ops::repo_pull,
            ops::repo_push,
            ops::repo_push_refs,
            ops::repo_cancel,
            ops::repo_create_branch,
            ops::repo_delete_branch,
            ops::repo_fast_forward_branch,
            ops::repo_rename_branch,
            ops::repo_set_upstream,
            ops::repo_switch_detached,
            ops::repo_switch_stashing,
            ops::repo_merge,
            ops::repo_rebase,
            ops::repo_operation,
            ops::repo_continue,
            ops::repo_skip,
            ops::repo_abort,
            ops::repo_conflict,
            ops::repo_take_side,
            ops::repo_conflict_bytes,
            ops::repo_keep_both,
            ops::repo_resolve_with_file,
            ops::repo_merge_tool,
            ops::repo_create_tag,
            ops::repo_delete_tag,
            ops::repo_add_remote,
            ops::repo_edit_remote,
            ops::repo_remove_remote,
            ops::repo_open_terminal,
        ])
        .build(tauri::generate_context!())
        .expect("error while starting Headspace")
        .run(|_, event| {
            if let tauri::RunEvent::Exit = event {
                askpass::cleanup();
            }
        });
}

/// WebKitGTK on Wayland draws a blank or flickering window, or fails with "Error 71
/// (Protocol error)", with NVIDIA's driver and in AppImages (whose bundled libraries don't
/// match the system's graphics stack). Rendering without DMA-BUF avoids it there. Setting
/// WEBKIT_DISABLE_DMABUF_RENDERER yourself (to 0 or 1) overrides this.
#[cfg(target_os = "linux")]
fn webkit_workarounds() {
    const VAR: &str = "WEBKIT_DISABLE_DMABUF_RENDERER";
    let wayland = std::env::var_os("WAYLAND_DISPLAY").is_some()
        || std::env::var("XDG_SESSION_TYPE").is_ok_and(|t| t == "wayland");
    let nvidia = std::path::Path::new("/proc/driver/nvidia/version").exists();
    let appimage = std::env::var_os("APPIMAGE").is_some();
    if wayland && (nvidia || appimage) && std::env::var_os(VAR).is_none() {
        // SAFETY: first thing in main, before any other thread exists.
        unsafe { std::env::set_var(VAR, "1") };
    }
}
