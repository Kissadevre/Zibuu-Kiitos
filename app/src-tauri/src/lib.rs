//! Kiitos desktop application.

mod commands;
mod connect;
mod error;
mod menu;
mod monitoring;
mod paths;
mod remote;
mod settings;
mod state;
mod tray;

use std::sync::Arc;

use tauri::{Emitter, Manager, WindowEvent};

use crate::state::AppState;

/// Full display version, e.g. `26W52A-MAIN-0.1.0-abc1234` (see docs/RELEASES.md).
pub const VERSION: &str = env!("KIITOS_VERSION");

fn init_logging() -> Option<tracing_appender::non_blocking::WorkerGuard> {
    let dirs = paths::dirs();
    std::fs::create_dir_all(&dirs.logs).ok()?;
    let appender = tracing_appender::rolling::Builder::new()
        .rotation(tracing_appender::rolling::Rotation::DAILY)
        .filename_prefix("kiitos")
        .filename_suffix("log")
        .max_log_files(14)
        .build(&dirs.logs)
        .ok()?;
    let (writer, guard) = tracing_appender::non_blocking(appender);
    let filter = tracing_subscriber::EnvFilter::try_from_env("KIITOS_LOG")
        .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info,russh=warn,sqlx=warn"));
    let _ = tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_writer(writer)
        .with_ansi(false)
        .try_init();
    Some(guard)
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let _log_guard = init_logging();
    kiitos_monitor::init_crypto();
    tracing::info!("starting Kiitos {VERSION}");

    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            if let Some(w) = app.get_webview_window("main") {
                let _ = w.unminimize();
                let _ = w.show();
                let _ = w.set_focus();
            }
        }))
        .plugin(tauri_plugin_window_state::Builder::default().build())
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_process::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_autostart::Builder::new().build())
        // A (re)load of the interface drops every channel it held: close the
        // VNC sessions and log streams that fed it, so none stays orphaned.
        .on_page_load(|webview, payload| {
            if payload.event() == tauri::webview::PageLoadEvent::Started
                && let Some(state) = webview.try_state::<Arc<AppState>>()
            {
                let state = state.inner().clone();
                tauri::async_runtime::spawn(async move {
                    commands::vnc::close_all(&state).await;
                    commands::server::stop_all_streams(&state).await;
                });
            }
        })
        .setup(|app| {
            let db_path = paths::database();
            if let Some(dir) = db_path.parent() {
                std::fs::create_dir_all(dir)?;
                paths::restrict(dir, &db_path);
            }
            let handle = app.handle().clone();
            let mut restore_failed: Option<String> = None;
            let state = tauri::async_runtime::block_on(async {
                let db = kiitos_core::Db::open(&db_path).await?;
                if let Some(dir) = db_path.parent() {
                    // Again now that the database files exist (first launch).
                    paths::restrict(dir, &db_path);
                    if let Some(err) = commands::backup::apply_pending_restore(&db, dir).await {
                        restore_failed = Some(err);
                    }
                }
                if let Err(e) = db.close_interrupted_runs().await {
                    tracing::warn!("could not close interrupted automation runs: {e}");
                }
                let state = Arc::new(AppState::new(handle, db, VERSION.to_string()).await);
                settings::apply_language(&state.settings().await.language);
                state.try_unlock_from_keyring().await;
                Ok::<_, kiitos_core::CoreError>(state)
            })?;
            AppState::spawn_autolock(state.clone());
            monitoring::spawn(state.clone());
            commands::zabbix::spawn_poller(state.clone());
            commands::automations::spawn_scheduler(state.clone());
            app.manage(state);
            tray::create(app.handle())?;
            if cfg!(target_os = "macos") {
                app.set_menu(menu::macos(app.handle())?)?;
            }
            if let Some(err) = restore_failed {
                use tauri_plugin_dialog::{DialogExt, MessageDialogKind};
                app.dialog()
                    .message(kiitos_i18n::t!("restore.failed", error = err))
                    .title(kiitos_i18n::t!("restore.title"))
                    .kind(MessageDialogKind::Error)
                    .show(|_| {});
            }
            Ok(())
        })
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                let app = window.app_handle();
                let state = app.state::<Arc<AppState>>();
                let close_to_tray =
                    tauri::async_runtime::block_on(async { state.settings().await.close_to_tray });
                if close_to_tray && tray::available() {
                    api.prevent_close();
                    let _ = window.hide();
                } else if state.unsaved.load(std::sync::atomic::Ordering::SeqCst) {
                    // Unsaved editor text: the interface asks first.
                    api.prevent_close();
                    let _ = window.emit("app://quit-requested", ());
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            commands::vault::vault_status,
            commands::backup::backup_create,
            commands::backup::backup_pick,
            commands::backup::backup_unlock,
            commands::backup::backup_restore,
            commands::backup::backup_cancel,
            commands::server::sudo_status,
            commands::server::sudo_set_password,
            commands::server::sudo_forget,
            commands::server::audit_list,
            commands::server::log_stream_start,
            commands::server::log_stream_stop,
            commands::server::log_stream_stop_all,
            commands::minecraft::mc_list,
            commands::minecraft::mc_save,
            commands::minecraft::mc_delete,
            commands::minecraft::mc_command,
            commands::minecraft::mc_status,
            commands::minecraft::mc_history,
            commands::minecraft::mc_history_clear,
            commands::minecraft::mc_completions,
            commands::vnc::vnc_list,
            commands::vnc::vnc_save,
            commands::vnc::vnc_delete,
            commands::vnc::vnc_mosaic_list,
            commands::vnc::vnc_mosaic_save,
            commands::vnc::vnc_mosaic_delete,
            commands::vnc::vnc_open,
            commands::vnc::vnc_send,
            commands::vnc::vnc_ack,
            commands::vnc::vnc_close,
            commands::vnc::vnc_close_all,
            commands::vnc::vnc_save_screenshot,
            commands::workspace::session_last,
            commands::workspace::session_save,
            commands::workspace::workspace_list,
            commands::workspace::workspace_save,
            commands::workspace::workspace_delete,
            commands::system::system_units,
            commands::system::system_stats,
            commands::system::system_unit_status,
            commands::system::system_unit_action,
            commands::system::log_favorites,
            commands::system::log_favorite_save,
            commands::system::log_favorite_delete,
            commands::docker::docker_overview,
            commands::docker::docker_stats,
            commands::docker::docker_container_action,
            commands::docker::docker_project_action,
            commands::docker::docker_compose_update,
            commands::docker::terminal_open_docker,
            commands::editor::editor_open,
            commands::editor::editor_save,
            commands::editor::editor_restore_backup,
            commands::editor::editor_validate,
            commands::vault::vault_create,
            commands::vault::vault_unlock,
            commands::vault::vault_lock,
            commands::vault::vault_change_password,
            commands::vault::vault_touch,
            commands::vault::prompt_answer,
            commands::vault::settings_get,
            commands::vault::settings_save,
            commands::vault::system_locale,
            commands::vault::app_info,
            commands::vault::app_set_unsaved,
            commands::vault::app_quit,
            commands::vault::app_diagnostics,
            commands::hosts::hosts_list,
            commands::hosts::host_get,
            commands::hosts::host_save,
            commands::hosts::host_delete,
            commands::hosts::host_set_favorite,
            commands::hosts::hosts_move,
            commands::hosts::host_duplicate,
            commands::hosts::groups_list,
            commands::hosts::group_save,
            commands::hosts::group_delete,
            commands::hosts::tags_list,
            commands::hosts::identities_list,
            commands::hosts::identity_save,
            commands::hosts::identity_delete,
            commands::hosts::forwards_list,
            commands::hosts::forward_save,
            commands::hosts::forward_delete,
            commands::hosts::known_hosts_list,
            commands::hosts::known_host_delete,
            commands::terminal::terminal_open_ssh,
            commands::terminal::terminal_open_local,
            commands::terminal::terminal_write,
            commands::terminal::terminal_broadcast,
            commands::terminal::terminal_resize,
            commands::terminal::terminal_close,
            commands::terminal::terminal_sessions,
            commands::terminal::host_exec,
            commands::terminal::host_test_connection,
            commands::tunnels::tunnel_start,
            commands::tunnels::tunnel_stop,
            commands::tunnels::tunnels_autostart,
            commands::tunnels::tunnels_status,
            commands::portable::export_to_file,
            commands::portable::import_pick_file,
            commands::portable::import_kiitos,
            commands::portable::import_ssh_config_read,
            commands::portable::import_ssh_config_apply,
            commands::portable::csv_template,
            commands::portable::csv_template_save,
            commands::portable::import_csv_parse,
            commands::portable::import_csv_apply,
            commands::portable::import_known_hosts,
            commands::keys::keys_list,
            commands::keys::key_generate,
            commands::keys::key_inspect,
            commands::keys::key_import,
            commands::keys::key_pick_file,
            commands::keys::key_forget_file,
            commands::keys::key_rename,
            commands::keys::key_delete,
            commands::keys::key_export_private,
            commands::keys::key_export_public,
            commands::keys::key_deploy,
            commands::keys::agent_keys,
            commands::sftp::sftp_home,
            commands::sftp::sftp_list,
            commands::sftp::sftp_stat,
            commands::sftp::sftp_mkdir,
            commands::sftp::sftp_rename,
            commands::sftp::sftp_remove,
            commands::sftp::sftp_chmod,
            commands::sftp::sftp_transfer,
            commands::sftp::sftp_pause,
            commands::sftp::sftp_pause_all,
            commands::sftp::sftp_cancel,
            commands::sftp::sftp_active,
            commands::sftp::sftp_close,
            commands::sftp::sftp_history,
            commands::sftp::bookmarks_list,
            commands::sftp::bookmark_add,
            commands::sftp::bookmark_delete,
            commands::monitors::monitors_list,
            commands::monitors::monitor_detail,
            commands::monitors::monitor_save,
            commands::monitors::monitor_delete,
            commands::monitors::monitor_set_enabled,
            commands::monitors::monitor_maintenance,
            commands::monitors::monitor_check_now,
            commands::monitors::monitor_test,
            commands::monitors::monitor_events,
            commands::monitors::channels_list,
            commands::monitors::channel_save,
            commands::monitors::channel_delete,
            commands::monitors::channel_test,
            commands::zabbix::zabbix_servers_list,
            commands::zabbix::zabbix_server_save,
            commands::zabbix::zabbix_server_delete,
            commands::zabbix::zabbix_problems,
            commands::zabbix::zabbix_host_problems,
            commands::zabbix::zabbix_update_problems,
            commands::zabbix::zabbix_hosts,
            commands::zabbix::zabbix_items,
            commands::zabbix::zabbix_series,
            commands::zabbix::zabbix_links_list,
            commands::zabbix::zabbix_link_set,
            commands::zabbix::zabbix_auto_link,
            commands::automations::snippets_list,
            commands::automations::snippet_save,
            commands::automations::snippet_delete,
            commands::automations::snippet_render,
            commands::automations::automations_list,
            commands::automations::automation_save,
            commands::automations::automation_delete,
            commands::automations::cron_preview,
            commands::automations::automation_preview,
            commands::automations::automation_run,
            commands::automations::automation_cancel,
            commands::automations::automation_runs,
            commands::automations::automation_run_hosts,
            commands::updates::update_check,
            commands::updates::update_install,
        ])
        .build(tauri::generate_context!())
        .expect("error while building Kiitos")
        .run(|app, event| {
            // Cmd+Q, the macOS app menu and other system quits: with unsaved
            // editor text, ask first (`app_quit` exits with a code and passes).
            if let tauri::RunEvent::ExitRequested { api, code, .. } = event
                && code.is_none()
                && app
                    .state::<Arc<AppState>>()
                    .unsaved
                    .load(std::sync::atomic::Ordering::SeqCst)
            {
                api.prevent_exit();
                tray::request_quit(app);
            }
        });
}
