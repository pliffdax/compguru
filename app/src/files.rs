//! Files of the person: the dialogs of the system, and what was open lately.
use crate::{Result, fault};
use base64::prelude::{BASE64_STANDARD, Engine as _};
use compguru_editor::Store;
use compguru_net::Diagnostic;
use serde::{Deserialize, Serialize};
use std::{
    path::{Path, PathBuf},
    sync::Arc,
};
use tauri::{AppHandle, Manager, State, WebviewWindow, async_runtime::spawn_blocking};
use tauri_plugin_dialog::{DialogExt, FilePath};

const RECENT: usize = 8;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Recent {
    name: String,
    path: PathBuf,
}

fn failed(e: impl std::fmt::Display) -> Diagnostic {
    Diagnostic::new("file_write_failed", e.to_string())
}

fn list(app: &AppHandle) -> Option<PathBuf> {
    Some(app.path().app_config_dir().ok()?.join("recent.json"))
}

fn read(app: &AppHandle) -> Vec<Recent> {
    let text = list(app).and_then(|p| std::fs::read(p).ok());
    let all: Option<Vec<Recent>> = text.and_then(|t| serde_json::from_slice(&t).ok());
    all.unwrap_or_default()
}

/// Puts a project before the others in the list.
fn remember(app: &AppHandle, store: &Store, id: u32) {
    let Ok(project) = store.overview(id) else {
        return;
    };
    let (Some(path), Some(list)) = (project.path, list(app)) else {
        return;
    };
    let name = project.name;
    let mut all = read(app);
    all.retain(|r| r.path != path);
    all.insert(0, Recent { name, path });
    all.truncate(RECENT);
    // Without the list everything else still works.
    let _ = list.parent().map(std::fs::create_dir_all);
    let _ = std::fs::write(list, serde_json::to_vec(&all).unwrap_or_default());
}

/// Shows the page with the files of every release in the browser of the person.
/// The address is not for the page to choose.
#[tauri::command]
pub async fn downloads() -> Result<()> {
    const PAGE: &str = "https://github.com/pliffdax/compguru/releases";
    let (program, before): (_, &[&str]) = if cfg!(target_os = "macos") {
        ("open", &[])
    } else if cfg!(windows) {
        ("rundll32", &["url.dll,FileProtocolHandler"])
    } else {
        ("xdg-open", &[])
    };
    let mut child = std::process::Command::new(program)
        .args(before)
        .arg(PAGE)
        // An AppImage brings libraries that are not for other programs.
        .env_remove("LD_LIBRARY_PATH")
        .spawn()
        .map_err(fault)?;
    // It may stay as long as the browser does.
    std::thread::spawn(move || child.wait());
    Ok(())
}

#[tauri::command]
pub async fn recent(app: AppHandle) -> Vec<Recent> {
    let there = |r: &Recent| r.path.exists();
    read(&app).into_iter().filter(there).collect()
}

/// Opens a file that the person names or chooses.
pub fn open(app: &AppHandle, path: &Path) -> Result<u32> {
    let store = app.state::<Arc<Store>>();
    let id = store.open(path)?;
    remember(app, &store, id);
    Ok(id)
}

#[tauri::command]
pub async fn open_project(
    app: AppHandle,
    window: WebviewWindow,
    path: Option<PathBuf>,
) -> Result<Option<u32>> {
    let work = move || {
        let chosen = match path {
            Some(path) => Some(FilePath::Path(path)),
            None => {
                let dialog = app.dialog().file().set_parent(&window);
                dialog
                    .add_filter("Comp Guru", &["cg", "zip"])
                    .blocking_pick_file()
            }
        };
        let Some(path) = chosen else { return Ok(None) };
        let path = path
            .into_path()
            .map_err(|e| Diagnostic::new("file_read_failed", e.to_string()))?;
        open(&app, &path).map(Some)
    };
    spawn_blocking(work).await.unwrap_or_else(|e| Err(fault(e)))
}

/// `to` asks for a place even if the project has one.
#[tauri::command]
pub async fn save_project(
    app: AppHandle,
    window: WebviewWindow,
    store: State<'_, Arc<Store>>,
    project: u32,
    name: String,
    to: bool,
    force: bool,
) -> Result<bool> {
    let store = store.inner().clone();
    let work = move || {
        let named = store.overview(project)?.path.is_some();
        let path = if named && !to {
            None
        } else {
            let dialog = app.dialog().file().set_parent(&window);
            let dialog = dialog
                .set_file_name(format!("{name}.cg"))
                .add_filter("Comp Guru", &["cg"]);
            let Some(path) = dialog.blocking_save_file() else {
                return Ok(false);
            };
            Some(path.into_path().map_err(failed)?)
        };
        // The dialog has asked already whether to write over a file.
        store.save(project, path.as_deref(), force || path.is_some())?;
        remember(&app, &store, project);
        Ok(true)
    };
    spawn_blocking(work).await.unwrap_or_else(|e| Err(fault(e)))
}

/// Says no when the person closes the dialog.
#[tauri::command]
pub async fn save(
    app: AppHandle,
    window: WebviewWindow,
    name: String,
    data: String,
) -> Result<bool> {
    #[cfg(feature = "trial")]
    if crate::trying() {
        crate::trial::dialog(&name);
        return Ok(false);
    }
    let work = move || {
        let bytes = BASE64_STANDARD.decode(data).map_err(fault)?;
        let kind = name.rsplit('.').next().unwrap_or_default().to_owned();
        let dialog = app.dialog().file().set_parent(&window);
        let dialog = dialog.set_file_name(&name).add_filter(&kind, &[&kind]);
        let Some(path) = dialog.blocking_save_file() else {
            return Ok(false);
        };
        std::fs::write(path.into_path().map_err(failed)?, bytes).map_err(failed)?;
        Ok(true)
    };
    spawn_blocking(work).await.unwrap_or_else(|e| Err(fault(e)))
}
