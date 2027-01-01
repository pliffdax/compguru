//! Windows. Each is a full editor and owns nothing.
use crate::{Result, checking, fault, files, lock, menu, plugin, trying};
use compguru_editor::Store;
use std::{
    collections::HashMap,
    path::Path,
    sync::{
        Arc, Mutex,
        atomic::{AtomicU32, Ordering},
    },
};
use tauri::{
    AppHandle, Emitter, Manager, State, WebviewUrl, WebviewWindow, WebviewWindowBuilder, Window,
    WindowEvent, Wry, async_runtime::spawn_blocking,
};
use tauri_plugin_dialog::{DialogExt, MessageDialogButtons};

/// The project in each window, by the label of the window.
pub type Showing = Mutex<HashMap<String, u32>>;

/// Held while the windows of one start are made, so that two starts do not both find none.
#[derive(Default)]
pub struct Beginning(Mutex<()>);

/// `address` is what stands after the name of the page: `?project=1`.
pub(crate) fn create(app: &AppHandle, address: &str) -> tauri::Result<WebviewWindow> {
    sized(app, address, [1280.0, 820.0])
}

fn sized(app: &AppHandle, address: &str, size: [f64; 2]) -> tauri::Result<WebviewWindow> {
    builder(app, &label("window"), address, size).build()
}

/// A label that no window has had, of any kind. By its beginning `capabilities` know what it may do.
pub(crate) fn label(kind: &str) -> String {
    static LAST: AtomicU32 = AtomicU32::new(0);
    format!("{kind}-{}", LAST.fetch_add(1, Ordering::Relaxed) + 1)
}

pub(crate) fn builder<'a>(
    app: &'a AppHandle,
    label: &str,
    address: &str,
    size: [f64; 2],
) -> WebviewWindowBuilder<'a, Wry, AppHandle> {
    let url = WebviewUrl::App(format!("index.html{address}").into());
    let n = app.webview_windows().len();
    let step = (n.saturating_sub(1) % 8) as f64 * 28.0;
    let builder = WebviewWindowBuilder::new(app, label, url)
        .title("Comp Guru")
        .inner_size(size[0], size[1])
        .min_inner_size(size[0].min(720.0) / 2.0, 240.0)
        // A trial leaves nothing behind in the folder of the program.
        .incognito(trying())
        .visible(!checking());
    match n {
        0 => builder.center(),
        _ => builder.position(80.0 + step, 60.0 + step),
    }
}

/// The window to show to a person who starts the program again. That of a plugin leads
/// to no project.
pub(crate) fn front(app: &AppHandle) -> Option<WebviewWindow> {
    let mut windows = app.webview_windows();
    windows.retain(|label, _| label.starts_with("window-"));
    let focused = windows.values().find(|w| w.is_focused().unwrap_or(false));
    focused.or_else(|| windows.values().next()).cloned()
}

/// A window for each file, or one with the start screen.
///
/// It is never done on the main thread. While Windows makes a window, it hands over a second start of the
/// program, and a window that is made inside of another one never ends.
pub fn begin(app: &AppHandle, paths: Vec<String>) {
    let app = app.clone();
    std::thread::spawn(move || open(&app, &paths));
}

fn open(app: &AppHandle, paths: &[String]) {
    let beginning = app.state::<Beginning>();
    let _alone = lock(&beginning.0);
    let opened = paths.iter().filter(|p| !p.starts_with('-'));
    let opened: Vec<_> = opened.map(|p| files::open(app, Path::new(p))).collect();
    if opened.is_empty() {
        match front(app) {
            Some(window) => {
                let _ = window.unminimize();
                let _ = window.set_focus();
            }
            None => {
                let _ = create(app, "");
            }
        }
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
        if done.is_err() && front(app).is_none() {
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
    let before = match project {
        Some(id) => lock(&showing).insert(label, id),
        None => lock(&showing).remove(&label),
    };
    if let Some(id) = before.filter(|b| project != Some(*b)) {
        left(&app, id);
    }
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

/// A window shows another project now, or is gone. What nobody shows is closed,
/// so that its file is read again. Unsaved work refuses that and waits in the list.
fn left(app: &AppHandle, id: u32) {
    let shown = lock(&app.state::<Showing>()).values().any(|&p| p == id);
    if !shown {
        let _ = app.state::<Arc<Store>>().close(id, false);
    }
}

pub fn event(window: &Window, event: &WindowEvent) {
    match event {
        WindowEvent::CloseRequested { api, .. } if last(window) => {
            api.prevent_close();
            let _ = window.emit_to(window.label(), "menu", "close-window");
        }
        WindowEvent::Destroyed => {
            let app = window.app_handle();
            plugin::closed(app, window.label());
            crate::closed(app, window.label());
            let gone = lock(&app.state::<Showing>()).remove(window.label());
            if let Some(id) = gone {
                left(app, id);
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
