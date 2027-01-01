//! The program around the page: its windows, menus and files, and the way of
//! its questions to the core.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod files;
mod menu;
mod plugin;
#[cfg(feature = "trial")]
mod trial;
mod windows;

use compguru_editor::Store;
use compguru_net::Diagnostic;
use std::{
    collections::HashMap,
    sync::{
        Arc, Mutex, MutexGuard, PoisonError,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};
use tauri::{
    App, AppHandle, Emitter, Manager, RunEvent, State, WebviewWindow, async_runtime::spawn_blocking,
};

type Result<T> = std::result::Result<T, Diagnostic>;

/// Questions that are being answered, by their window and number.
type Asked = Mutex<HashMap<(String, u32), Arc<AtomicBool>>>;

/// How often unsaved work is copied.
const EVERY: Duration = Duration::from_secs(3);
/// How long `--check` waits for the page.
const PATIENCE: Duration = Duration::from_secs(30);

pub(crate) fn lock<T>(of: &Mutex<T>) -> MutexGuard<'_, T> {
    of.lock().unwrap_or_else(PoisonError::into_inner)
}

pub(crate) fn fault<T>(_: T) -> Diagnostic {
    Diagnostic::new("fault", "")
}

/// `compguru --check` shows nothing and ends well once the page has started and
/// got its first answer. So a build can be tried without a person.
pub(crate) fn checking() -> bool {
    std::env::args().any(|a| a == "--check") || trying()
}

/// `compguru --trial FILE` shows nothing either.
pub(crate) fn trying() -> bool {
    cfg!(feature = "trial") && std::env::args().any(|a| a == "--trial")
}

/// Every question has a thread of its own, so a long run holds nobody up.
#[tauri::command]
async fn ask(
    app: AppHandle,
    window: WebviewWindow,
    store: State<'_, Arc<Store>>,
    asked: State<'_, Asked>,
    id: u32,
    command: String,
    body: String,
) -> Result<String> {
    #[cfg(feature = "trial")]
    trial::asked(window.label(), &command, &body);
    plugin::may(&app, window.label(), &command, &body)?;
    let key = (window.label().to_owned(), id);
    let stop = Arc::new(AtomicBool::new(false));
    lock(&asked).insert(key.clone(), stop.clone());
    let store = store.inner().clone();
    let work =
        move || compguru_editor::ask(&store, &command, &body, &|| stop.load(Ordering::Relaxed));
    let done = spawn_blocking(work).await;
    lock(&asked).remove(&key);
    let done = done.unwrap_or_else(|e| Err(fault(e)));
    if checking() && !trying() {
        println!("the page asked, and the core answered: {}", done.is_ok());
        app.exit(done.is_err().into());
    }
    done
}

/// The page does not want this answer any more.
#[tauri::command]
fn forget(window: WebviewWindow, asked: State<'_, Asked>, id: u32) {
    if let Some(stop) = lock(&asked).get(&(window.label().to_owned(), id)) {
        stop.store(true, Ordering::Relaxed);
    }
}

/// Nobody waits any more for what a window has asked.
pub(crate) fn closed(app: &AppHandle, label: &str) {
    lock(&app.state::<Asked>()).retain(|(window, _), stop| {
        let gone = window == label;
        if gone {
            stop.store(true, Ordering::Relaxed);
        }
        !gone
    });
}

fn start(app: &mut App) -> std::result::Result<(), Box<dyn std::error::Error>> {
    // A check must not touch the work of the person.
    let data = app.path().app_data_dir()?;
    let store = Store::new((!checking()).then_some(data.join("unsaved")));
    let store = Arc::new(match trying() {
        true => store,
        false => store.with_libraries(data.join("libraries")),
    });
    app.manage(store.clone());
    menu::build(app.handle(), "en")?;
    #[cfg(feature = "trial")]
    if trying() {
        trial::begin(app.handle().clone());
        return Ok(());
    }
    if checking() {
        std::thread::spawn(|| {
            std::thread::sleep(PATIENCE);
            eprintln!("the page has not asked anything");
            std::process::exit(1);
        });
    }
    let handle = app.handle().clone();
    std::thread::spawn({
        let store = store.clone();
        move || {
            let mut seen = 0;
            loop {
                let now = store.wait(seen, Duration::MAX / 4);
                if now != seen {
                    seen = now;
                    let _ = handle.emit("changed", ());
                }
            }
        }
    });
    std::thread::spawn(move || {
        loop {
            std::thread::sleep(EVERY);
            store.copy();
        }
    });
    let files = std::env::args().skip(1).filter(|a| !a.starts_with('-'));
    windows::begin(app.handle(), files.collect());
    Ok(())
}

fn main() {
    let mut builder = tauri::Builder::default();
    if !checking() {
        // Two programs would copy unsaved work into one folder.
        builder = builder.plugin(tauri_plugin_single_instance::init(|app, args, _| {
            windows::begin(app, args.into_iter().skip(1).collect());
        }));
    }
    #[allow(unused_mut)]
    let mut app = builder
        .plugin(tauri_plugin_dialog::init())
        .manage(Asked::default())
        .manage(windows::Showing::default())
        .manage(windows::Beginning::default())
        .manage(plugin::Open::default())
        .manage(plugin::Opening::default())
        .manage(plugin::Given::default())
        .register_asynchronous_uri_scheme_protocol(plugin::SCHEME, plugin::answer)
        .invoke_handler(tauri::generate_handler![
            ask,
            forget,
            files::save,
            files::downloads,
            files::open_project,
            files::save_project,
            files::recent,
            windows::open_window,
            plugin::open_plugin,
            plugin::give,
            plugin::taken,
            plugin::look,
            windows::showing,
            windows::leave,
            windows::question,
        ])
        .on_menu_event(menu::chosen)
        .on_window_event(windows::event)
        .setup(start)
        .build(tauri::generate_context!())
        .expect("the program starts");
    #[cfg(target_os = "macos")]
    if checking() {
        app.set_activation_policy(tauri::ActivationPolicy::Prohibited);
    }
    app.run(|app, event| match event {
        // The files of a double click on macOS.
        #[cfg(target_os = "macos")]
        RunEvent::Opened { urls } => {
            let files = urls.iter().filter_map(|u| u.to_file_path().ok());
            let files = files.map(|p| p.to_string_lossy().into_owned()).collect();
            windows::begin(app, files);
        }
        // What is not saved comes back the next time.
        RunEvent::Exit => app.state::<Arc<Store>>().copy(),
        _ => {}
    });
}
