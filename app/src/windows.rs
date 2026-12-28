//! Windows. Each is a full editor and owns nothing.
use crate::{Result, checking, fault, files, lock, menu};
use compguru_editor::Store;
use std::{
    collections::HashMap,
    path::Path,
    sync::{Arc, Mutex},
};
use tauri::{
    AppHandle, Emitter, Manager, State, WebviewUrl, WebviewWindow, WebviewWindowBuilder, Window,
    WindowEvent, async_runtime::spawn_blocking,
};
use tauri_plugin_dialog::{DialogExt, MessageDialogButtons};

/// The project in each window, by the label of the window.
pub type Showing = Mutex<HashMap<String, u32>>;

/// `address` is what stands after the name of the page: `?project=1`.
fn create(app: &AppHandle, address: &str) -> tauri::Result<WebviewWindow> {
    sized(app, address, [1280.0, 820.0])
}

fn sized(app: &AppHandle, address: &str, size: [f64; 2]) -> tauri::Result<WebviewWindow> {
    let free = |n: &u32| app.get_webview_window(&format!("window-{n}")).is_none();
    let n = (1..).find(free).expect("numbers do not end");
    let url = WebviewUrl::App(format!("index.html{address}").into());
    let step = f64::from((n - 1) % 8) * 28.0;
    let builder = WebviewWindowBuilder::new(app, format!("window-{n}"), url)
        .title("Comp Guru")
        .inner_size(size[0], size[1])
        .min_inner_size(size[0].min(720.0) / 2.0, 240.0)
        .visible(!checking());
    let builder = match n {
        1 => builder.center(),
        _ => builder.position(80.0 + step, 60.0 + step),
    };
    builder.build()
}

/// A window for each file, or one with the start screen.
pub fn begin(app: &AppHandle, paths: &[String]) {
    let opened = paths.iter().filter(|p| !p.starts_with('-'));
    let opened: Vec<_> = opened.map(|p| files::open(app, Path::new(p))).collect();
    if opened.is_empty() && app.webview_windows().is_empty() {
        let _ = create(app, "");
    }
    for project in opened {
        let done = match project {
            Ok(id) => {
                let showing = app.state::<Showing>();
                let there = lock(&showing)
                    .iter()
                    .find(|s| *s.1 == id)
                    .map(|s| s.0.clone());
                match there.and_then(|label| app.get_webview_window(&label)) {
                    Some(window) => window.set_focus(),
                    None => create(app, &format!("?project={id}")).map(|_| ()),
                }
            }
            // The page has the words for what is wrong with the file.
            Err(e) => create(app, &format!("?refused={}", e.code)).map(|_| ()),
        };
        if done.is_err() && app.webview_windows().is_empty() {
            app.exit(1);
        }
    }
}

/// `panel` is the only thing of the circuit in the window: `diagram`, `table`.
#[tauri::command]
pub async fn open_window(
    app: AppHandle,
    project: u32,
    circuit: String,
    panel: Option<String>,
    time: f64,
) -> Result<()> {
    let mut address = format!("?project={project}&circuit={circuit}");
    let size = match panel.as_deref() {
        None => [1280.0, 820.0],
        Some("table") => [380.0, 620.0],
        Some(_) => [960.0, 360.0],
    };
    if let Some(panel) = panel {
        address += &format!("&panel={panel}&time={time}");
    }
    sized(&app, &address, size).map(|_| ()).map_err(fault)
}

/// The page tells what it shows, and the language of the person.
#[tauri::command]
pub async fn showing(
    app: AppHandle,
    window: WebviewWindow,
    showing: State<'_, Showing>,
    project: Option<u32>,
    language: String,
    title: String,
) -> Result<()> {
    let label = window.label().to_owned();
    match project {
        Some(id) => lock(&showing).insert(label, id),
        None => lock(&showing).remove(&label),
    };
    window.set_title(&title).map_err(fault)?;
    menu::build(&app, &language).map_err(fault)
}

/// The person has answered what to do with unsaved work, and the window goes.
#[tauri::command]
pub async fn leave(window: WebviewWindow) -> Result<()> {
    window.destroy().map_err(fault)
}

/// Whether this is the last window with a project that is not saved.
fn last(window: &Window) -> bool {
    let app = window.app_handle();
    let showing = app.state::<Showing>();
    let showing = lock(&showing);
    let Some(id) = showing.get(window.label()) else {
        return false;
    };
    let others = showing.iter().filter(|s| s.0 != window.label());
    let alone = others.filter(|s| s.1 == id).count() == 0;
    let project = app.state::<Arc<Store>>().overview(*id);
    alone && project.is_ok_and(|p| p.unsaved)
}

pub fn event(window: &Window, event: &WindowEvent) {
    match event {
        WindowEvent::CloseRequested { api, .. } if last(window) => {
            api.prevent_close();
            let _ = window.emit_to(window.label(), "menu", "close-window");
        }
        WindowEvent::Destroyed => {
            let app = window.app_handle();
            let gone = lock(&app.state::<Showing>()).remove(window.label());
            let still = |id| {
                lock(&app.state::<Showing>())
                    .values()
                    .any(|&other| other == id)
            };
            if let Some(id) = gone
                && !still(id)
            {
                // Refused if it has unsaved work, which then waits in the list.
                let _ = app.state::<Arc<Store>>().close(id, false);
            }
        }
        _ => {}
    }
}

/// A question of the system with two answers.
#[tauri::command]
pub async fn question(
    app: AppHandle,
    window: WebviewWindow,
    question: String,
    yes: String,
    no: String,
) -> Result<bool> {
    let ask = move || {
        app.dialog()
            .message(question)
            .title("Comp Guru")
            .parent(&window)
            .buttons(MessageDialogButtons::OkCancelCustom(yes, no))
            .blocking_show()
    };
    spawn_blocking(ask).await.map_err(fault)
}
