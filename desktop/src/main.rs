#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]
mod scan;
use std::{
    path::PathBuf,
    sync::{Arc, Mutex},
};
use tauri::Manager;

#[tauri::command]
async fn choose() -> Option<String> {
    rfd::AsyncFileDialog::new()
        .pick_folder()
        .await
        .map(|p| p.path().to_string_lossy().into_owned())
}

fn report_path(app: &tauri::AppHandle) -> Result<PathBuf, &'static str> {
    Ok(app
        .path()
        .app_local_data_dir()
        .map_err(|_| "save")?
        .join("latest.html"))
}

#[tauri::command]
async fn analyze(
    app: tauri::AppHandle,
    folder: String,
    fa: bool,
) -> Result<scan::Outcome, &'static str> {
    let dest = report_path(&app)?;
    let lock = app.state::<Arc<Mutex<()>>>().inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let _guard = lock.try_lock().map_err(|_| "busy")?;
        let mut result = scan::generate(&PathBuf::from(folder), &dest, fa)?;
        result.opened = open::that_detached(&dest).is_ok();
        Ok(result)
    })
    .await
    .map_err(|_| "scan")?
}

#[tauri::command]
async fn reopen(app: tauri::AppHandle) -> Result<(), &'static str> {
    let dest = report_path(&app)?;
    if !dest.is_file() {
        return Err("save");
    }
    tauri::async_runtime::spawn_blocking(move || open::that_detached(dest).map_err(|_| "browser"))
        .await
        .map_err(|_| "browser")?
}
fn main() {
    tauri::Builder::default()
        .manage(Arc::new(Mutex::new(())))
        .invoke_handler(tauri::generate_handler![choose, analyze, reopen])
        .run(tauri::generate_context!())
        .expect("Cannot start VibeLint");
}
