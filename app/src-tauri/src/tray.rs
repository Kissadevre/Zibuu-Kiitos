//! System tray icon and menu.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager};

use crate::state::AppState;

static AVAILABLE: AtomicBool = AtomicBool::new(false);

pub fn available() -> bool {
    AVAILABLE.load(Ordering::Relaxed)
}

/// Quits, unless unsaved editor text is open: then the window comes back
/// and the interface asks (and calls `app_quit` to confirm).
pub fn request_quit(app: &AppHandle) {
    use tauri::Emitter;
    let unsaved = app.state::<Arc<AppState>>().unsaved.load(Ordering::SeqCst);
    if unsaved {
        show(app);
        let _ = app.emit("app://quit-requested", ());
    } else {
        app.exit(0);
    }
}

fn show(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.unminimize();
        let _ = w.show();
        let _ = w.set_focus();
    }
}

fn menu(app: &AppHandle) -> tauri::Result<Menu<tauri::Wry>> {
    let show_i = MenuItem::with_id(
        app,
        "show",
        kiitos_i18n::t!("tray.show"),
        true,
        None::<&str>,
    )?;
    let lock_i = MenuItem::with_id(
        app,
        "lock",
        kiitos_i18n::t!("tray.lock"),
        true,
        None::<&str>,
    )?;
    let quit_i = MenuItem::with_id(
        app,
        "quit",
        kiitos_i18n::t!("tray.quit"),
        true,
        None::<&str>,
    )?;
    let sep = PredefinedMenuItem::separator(app)?;
    Menu::with_items(app, &[&show_i, &lock_i, &sep, &quit_i])
}

/// Writes the menus again after a change of language.
pub fn translate(app: &AppHandle) -> tauri::Result<()> {
    if let Some(tray) = app.tray_by_id("main") {
        tray.set_menu(Some(menu(app)?))?;
    }
    if cfg!(target_os = "macos") {
        app.set_menu(crate::menu::macos(app)?)?;
    }
    Ok(())
}

pub fn create(app: &AppHandle) -> tauri::Result<()> {
    let menu = menu(app)?;
    let mut builder = TrayIconBuilder::with_id("main")
        .tooltip("Kiitos")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id.as_ref() {
            "show" => show(app),
            "lock" => {
                let state = app.state::<Arc<AppState>>().inner().clone();
                tauri::async_runtime::spawn(async move { state.lock().await });
            }
            "quit" => request_quit(app),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                show(tray.app_handle());
            }
        });
    // macOS recolors a one-ink template for its menu bar. Elsewhere the panel
    // may be light or dark, so the small app icon brings its own background.
    builder = if cfg!(target_os = "macos") {
        builder.icon_templated(tauri::include_image!("icons/tray-template.png"))
    } else {
        builder.icon(tauri::include_image!("icons/tray.png"))
    };
    match builder.build(app) {
        Ok(_) => AVAILABLE.store(true, Ordering::Relaxed),
        Err(e) => tracing::warn!("system tray unavailable: {e}"),
    }
    Ok(())
}

/// Updates the tray tooltip with the monitoring summary.
#[allow(dead_code)]
pub fn set_tooltip(app: &AppHandle, text: &str) {
    if let Some(t) = app.tray_by_id("main") {
        let _ = t.set_tooltip(Some(text));
    }
}
