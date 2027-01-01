//! The menu of the system. What is chosen there goes to the window in front.
use crate::windows;
use tauri::{
    AppHandle, Emitter, Manager,
    menu::{Menu, MenuEvent, MenuItemBuilder, PredefinedMenuItem, SubmenuBuilder},
};

/// The command for the page, its keys, and its words in English and Ukrainian.
const FILE: [(&str, &str, [&str; 2]); 6] = [
    ("new", "CmdOrCtrl+N", ["New project", "Новий проєкт"]),
    ("open", "CmdOrCtrl+O", ["Open…", "Відкрити…"]),
    ("circuit", "CmdOrCtrl+T", ["New circuit", "Нова схема"]),
    ("save", "CmdOrCtrl+S", ["Save", "Зберегти"]),
    ("save-as", "CmdOrCtrl+Shift+S", ["Save as…", "Зберегти як…"]),
    ("close", "", ["Close the project", "Закрити проєкт"]),
];

pub fn build(app: &AppHandle, language: &str) -> tauri::Result<()> {
    // Windows and Linux would show it over each page, which has all of it.
    if !cfg!(target_os = "macos") {
        return Ok(());
    }
    let own = usize::from(language == "uk");
    let menu = Menu::new(app)?;
    let program = SubmenuBuilder::new(app, "Comp Guru")
        .about(None)
        .separator()
        .hide()
        .hide_others()
        .separator()
        .quit()
        .build()?;
    let mut file = SubmenuBuilder::new(app, ["File", "Файл"][own]);
    for (id, keys, words) in FILE {
        let item = MenuItemBuilder::with_id(id, words[own]);
        let item = if keys.is_empty() {
            item
        } else {
            item.accelerator(keys)
        };
        file = file.item(&item.build(app)?);
    }
    let file = file.separator().close_window().build()?;
    // Undo belongs to the circuit, so the page hears its keys by itself.
    let edit = SubmenuBuilder::new(app, ["Edit", "Редагування"][own])
        .cut()
        .copy()
        .paste()
        .select_all()
        .build()?;
    let window = SubmenuBuilder::new(app, ["Window", "Вікно"][own])
        .minimize()
        .item(&PredefinedMenuItem::fullscreen(app, None)?)
        .build()?;
    for submenu in [&program, &file, &edit, &window] {
        menu.append(submenu)?;
    }
    app.set_menu(menu)?;
    // The system then lists the open windows in it.
    #[cfg(target_os = "macos")]
    window.set_as_windows_menu_for_nsapp()?;
    Ok(())
}

pub fn chosen(app: &AppHandle, event: MenuEvent) {
    let id = event.id().0.as_str();
    if FILE.iter().all(|f| f.0 != id) {
        return;
    }
    let windows = app.webview_windows();
    let front = windows.values().find(|w| w.is_focused().unwrap_or(false));
    let Some(window) = front else { return };
    if !window.label().starts_with("plugin-") {
        let _ = window.emit_to(window.label(), "menu", id);
    } else if matches!(id, "new" | "open") {
        // A project is begun in another window than that of a plugin.
        match windows::front(app) {
            Some(window) => {
                let _ = window.set_focus();
                let _ = window.emit_to(window.label(), "menu", id);
            }
            None => windows::begin(app, vec![]),
        }
    }
}
