//! Menu bar of macOS.
//!
//! The one Tauri adds by default without «Close Window»: its ⌘W would hide
//! the whole window before the interface could close the active tab.

use tauri::menu::{
    AboutMetadata, HELP_SUBMENU_ID, Menu, PredefinedMenuItem as Item, Submenu, WINDOW_SUBMENU_ID,
};
use tauri::{AppHandle, Wry};

pub fn macos(app: &AppHandle) -> tauri::Result<Menu<Wry>> {
    let info = app.package_info();
    let about = AboutMetadata {
        name: Some(info.name.clone()),
        version: Some(info.version.to_string()),
        copyright: app.config().bundle.copyright.clone(),
        ..Default::default()
    };
    let separator = || Item::separator(app);
    Menu::with_items(
        app,
        &[
            &Submenu::with_items(
                app,
                info.name.clone(),
                true,
                &[
                    &Item::about(app, None, Some(about))?,
                    &separator()?,
                    &Item::services(app, None)?,
                    &separator()?,
                    &Item::hide(app, None)?,
                    &Item::hide_others(app, None)?,
                    &separator()?,
                    &Item::quit(app, None)?,
                ],
            )?,
            // Without it, copy and paste do not work in the text fields.
            &Submenu::with_items(
                app,
                kiitos_i18n::t!("menu.edit"),
                true,
                &[
                    &Item::undo(app, None)?,
                    &Item::redo(app, None)?,
                    &separator()?,
                    &Item::cut(app, None)?,
                    &Item::copy(app, None)?,
                    &Item::paste(app, None)?,
                    &Item::select_all(app, None)?,
                ],
            )?,
            &Submenu::with_items(
                app,
                kiitos_i18n::t!("menu.view"),
                true,
                &[&Item::fullscreen(app, None)?],
            )?,
            &Submenu::with_id_and_items(
                app,
                WINDOW_SUBMENU_ID,
                kiitos_i18n::t!("menu.window"),
                true,
                &[&Item::minimize(app, None)?, &Item::maximize(app, None)?],
            )?,
            &Submenu::with_id_and_items(
                app,
                HELP_SUBMENU_ID,
                kiitos_i18n::t!("menu.help"),
                true,
                &[],
            )?,
        ],
    )
}
