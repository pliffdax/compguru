//! The program around the page: its window, and the way of its questions to
//! the core.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use base64::prelude::{BASE64_STANDARD, Engine as _};
use compguru_net::Diagnostic;
use std::{
    collections::HashMap,
    sync::{
        Arc, Mutex, PoisonError,
        atomic::{AtomicBool, Ordering},
    },
};
use tauri::{
    App, AppHandle, State, WebviewWindow, WebviewWindowBuilder, async_runtime::spawn_blocking,
};
use tauri_plugin_dialog::DialogExt;

/// Questions that are being answered, by their window and number.
#[derive(Debug, Default)]
struct Asked(Mutex<HashMap<(String, u32), Arc<AtomicBool>>>);

impl Asked {
    fn with<T>(&self, act: impl FnOnce(&mut HashMap<(String, u32), Arc<AtomicBool>>) -> T) -> T {
        act(&mut self.0.lock().unwrap_or_else(PoisonError::into_inner))
    }
}

/// `compguru --check` shows nothing and ends well once the page has started and
/// got its first answer. So a build can be tried without a person.
fn checking() -> bool {
    std::env::args().any(|a| a == "--check")
}

const PATIENCE: std::time::Duration = std::time::Duration::from_secs(30);

/// Every question has a thread of its own, so a long run holds nobody up.
#[tauri::command]
async fn ask(
    app: AppHandle,
    window: WebviewWindow,
    asked: State<'_, Asked>,
    id: u32,
    command: String,
    body: String,
) -> Result<String, Diagnostic> {
    let key = (window.label().to_owned(), id);
    let stop = Arc::new(AtomicBool::new(false));
    asked.with(|all| all.insert(key.clone(), stop.clone()));
    let work = move || compguru_editor::call(&command, &body, &|| stop.load(Ordering::Relaxed));
    let done = spawn_blocking(work).await;
    asked.with(|all| all.remove(&key));
    let done = done.unwrap_or_else(|_| Err(Diagnostic::new("fault", "")));
    if checking() {
        println!("the page asked, and the core answered: {}", done.is_ok());
        app.exit(done.is_err().into());
    }
    done
}

/// The page does not want this answer any more.
#[tauri::command]
fn forget(window: WebviewWindow, asked: State<'_, Asked>, id: u32) {
    asked.with(|all| {
        if let Some(stop) = all.get(&(window.label().to_owned(), id)) {
            stop.store(true, Ordering::Relaxed);
        }
    });
}

/// Says no when the person closes the dialog.
#[tauri::command]
async fn save(
    app: AppHandle,
    window: WebviewWindow,
    name: String,
    data: String,
) -> Result<bool, Diagnostic> {
    let bytes = BASE64_STANDARD
        .decode(data)
        .map_err(|_| Diagnostic::new("invalid_request", "data"))?;
    let kind = name.rsplit('.').next().unwrap_or_default().to_owned();
    let dialog = app.dialog().file().set_parent(&window);
    let dialog = dialog.set_file_name(&name).add_filter(&kind, &[&kind]);
    let failed = || Diagnostic::new("file_write_failed", "");
    spawn_blocking(move || {
        let Some(path) = dialog.blocking_save_file() else {
            return Ok(false);
        };
        let path = path.into_path().map_err(|_| failed())?;
        std::fs::write(path, bytes).map_err(|_| failed())?;
        Ok(true)
    })
    .await
    .unwrap_or_else(|_| Err(Diagnostic::new("fault", "")))
}

fn open(app: &mut App) -> Result<(), Box<dyn std::error::Error>> {
    for config in &app.config().app.windows {
        WebviewWindowBuilder::from_config(app.handle(), config)?
            .visible(!checking())
            .build()?;
    }
    if checking() {
        std::thread::spawn(|| {
            std::thread::sleep(PATIENCE);
            eprintln!("the page has not asked anything");
            std::process::exit(1);
        });
    }
    Ok(())
}

fn main() {
    #[allow(unused_mut)]
    let mut app = tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(Asked::default())
        .invoke_handler(tauri::generate_handler![ask, forget, save])
        .setup(open)
        .build(tauri::generate_context!())
        .expect("the program starts");
    #[cfg(target_os = "macos")]
    if checking() {
        app.set_activation_policy(tauri::ActivationPolicy::Prohibited);
    }
    app.run(|_, _| {});
}
