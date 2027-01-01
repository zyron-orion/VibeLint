#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]
mod scan;

use serde::{Deserialize, Serialize};
use std::{
    io::Write,
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
    time::{SystemTime, UNIX_EPOCH},
};
use tauri::{Emitter, Manager};
use tokio_util::sync::CancellationToken;
use vibelint::archive::ArchiveLimits;
use vibelint::progress::Reporter;

/// Single active desktop job. The cancellation token is published before the
/// blocking worker starts and cleared when it finishes.
#[derive(Clone, Default)]
struct ScanState {
    active: Arc<Mutex<Option<CancellationToken>>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct HistoryEntry {
    name: String,
    path: String,
    kind: String,
    analyzed: u32,
    failed: u32,
    findings: usize,
    health_score: Option<u32>,
    mode: String,
    at: u64,
    report: String,
}

fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn history_path(app: &tauri::AppHandle) -> Result<PathBuf, &'static str> {
    Ok(app
        .path()
        .app_local_data_dir()
        .map_err(|_| "save")?
        .join("history.json"))
}

fn load_history_from(path: &Path) -> Vec<HistoryEntry> {
    std::fs::read(path)
        .ok()
        .and_then(|bytes| serde_json::from_slice::<Vec<HistoryEntry>>(&bytes).ok())
        .unwrap_or_default()
}

fn save_history_to(path: &Path, list: &[HistoryEntry]) -> Result<(), &'static str> {
    let dir = path.parent().ok_or("save")?;
    std::fs::create_dir_all(dir).map_err(|_| "save")?;
    let bytes = serde_json::to_vec_pretty(list).map_err(|_| "save")?;
    let mut tmp = tempfile::NamedTempFile::new_in(dir).map_err(|_| "save")?;
    tmp.write_all(&bytes).map_err(|_| "save")?;
    tmp.flush().map_err(|_| "save")?;
    tmp.persist(path).map_err(|_| "save")?;
    Ok(())
}

fn record_history(app: &tauri::AppHandle, target: &Path, mode: &str, outcome: &scan::Outcome) {
    let Ok(path) = history_path(app) else { return };
    let mut list = load_history_from(&path);
    let name = target
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| "project".into());
    let kind = if target.is_dir() { "folder" } else { "archive" };
    let path_s = target.to_string_lossy().into_owned();
    list.retain(|e| e.path != path_s);
    list.push(HistoryEntry {
        name,
        path: path_s,
        kind: kind.to_string(),
        analyzed: outcome.analyzed,
        failed: outcome.failed,
        findings: outcome.findings,
        health_score: outcome.health_score,
        mode: mode.to_string(),
        at: now_secs(),
        report: outcome.report.clone(),
    });
    if list.len() > 20 {
        let drop = list.len() - 20;
        list.drain(0..drop);
    }
    let _ = save_history_to(&path, &list);
}

fn archive_filters() -> Vec<&'static str> {
    vec!["zip", "7z", "tar", "tgz", "gz", "xz", "bz2", "zst"]
}

#[tauri::command]
async fn choose_folder() -> Option<String> {
    rfd::AsyncFileDialog::new()
        .pick_folder()
        .await
        .map(|p| p.path().to_string_lossy().into_owned())
}

#[tauri::command]
async fn choose_archive() -> Option<String> {
    // Archive filters are only picker hints; extraction always validates the
    // real file signature. "All Files" remains available for unusual names.
    rfd::AsyncFileDialog::new()
        .set_title("Open archive")
        .add_filter(
            "Archives (zip, 7z, tar, gz, xz, bz2, zst)",
            &archive_filters(),
        )
        .add_filter("All Files", &["*"])
        .pick_file()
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

fn limits_for(profile: Option<&str>) -> ArchiveLimits {
    let mut limits = ArchiveLimits::default();
    match profile {
        Some("small") => {
            limits.max_files = 25_000;
            limits.max_total_bytes = 256 << 20;
        }
        Some("large") => {
            limits.max_files = 200_000;
            limits.max_total_bytes = 2_u64 << 30;
        }
        _ => {}
    }
    limits.apply_env();
    limits
}

fn overrides(
    mode: Option<String>,
    include: Option<Vec<String>>,
    languages: Option<Vec<String>>,
    memory_mb: Option<u64>,
    threads: Option<u16>,
) -> scan::ScanOverrides {
    scan::ScanOverrides {
        baseline: None,
        scan_mode: mode,
        include: include.unwrap_or_default(),
        languages: languages.unwrap_or_default(),
        ignore: Vec::new(),
        memory_mb,
        threads,
    }
}

#[tauri::command]
async fn inspect_target(
    path: String,
    profile: Option<String>,
    mode: Option<String>,
    include: Option<Vec<String>>,
    languages: Option<Vec<String>>,
) -> Result<scan::TargetPreview, String> {
    let limits = limits_for(profile.as_deref());
    let ov = overrides(mode, include, languages, None, None);
    tauri::async_runtime::spawn_blocking(move || {
        scan::inspect_with(&PathBuf::from(path), &limits, &ov)
    })
    .await
    .map_err(|_| "scan".to_string())?
    .map_err(|code| code.to_string())
}

#[tauri::command]
#[allow(clippy::too_many_arguments)]
async fn analyze_target(
    app: tauri::AppHandle,
    state: tauri::State<'_, ScanState>,
    path: String,
    fa: bool,
    baseline: Option<String>,
    remember: Option<bool>,
    profile: Option<String>,
    mode: Option<String>,
    include: Option<Vec<String>>,
    languages: Option<Vec<String>>,
    memory_mb: Option<u64>,
    threads: Option<u16>,
) -> Result<scan::Outcome, String> {
    let dest = report_path(&app).map_err(|e| e.to_string())?;
    let token = CancellationToken::new();
    {
        let mut active = state.active.lock().map_err(|_| "busy".to_string())?;
        if active.is_some() {
            return Err("busy".to_string());
        }
        *active = Some(token.clone());
    }
    let shared = state.inner().clone();
    let app_for_events = app.clone();
    let reporter: Reporter = Arc::new(move |event| {
        let _ = app_for_events.emit("scan-progress", event);
    });
    let limits = limits_for(profile.as_deref());
    let target = PathBuf::from(&path);
    let mut ov = overrides(mode.clone(), include, languages, memory_mb, threads);
    ov.baseline = baseline.filter(|s| !s.is_empty()).map(PathBuf::from);
    let job = tauri::async_runtime::spawn_blocking(move || {
        let mut result = scan::analyze_with_overrides(
            &target,
            &dest,
            fa,
            &limits,
            Some(reporter),
            Some(token),
            &ov,
        )
        .map_err(|code| code.to_string())?;
        result.opened = open::that_detached(&dest).is_ok();
        Ok::<scan::Outcome, String>(result)
    })
    .await;
    if let Ok(mut active) = shared.active.lock() {
        *active = None;
    }
    let outcome = job.map_err(|_| "scan".to_string())??;
    let mode_label = mode.unwrap_or_else(|| "smart".to_string());
    if remember.unwrap_or(false) {
        record_history(&app, Path::new(&path), &mode_label, &outcome);
    }
    Ok(outcome)
}

#[tauri::command]
async fn check_share(
    app: tauri::AppHandle,
    state: tauri::State<'_, ScanState>,
    path: String,
    profile: Option<String>,
) -> Result<scan::ShareOutcome, String> {
    let token = CancellationToken::new();
    {
        let mut active = state.active.lock().map_err(|_| "busy".to_string())?;
        if active.is_some() {
            return Err("busy".into());
        }
        *active = Some(token.clone());
    }
    let reporter: Reporter = Arc::new(move |event| {
        let _ = app.emit("scan-progress", event);
    });
    let job = tauri::async_runtime::spawn_blocking(move || {
        scan::check_share(
            Path::new(&path),
            &limits_for(profile.as_deref()),
            Some(reporter),
            token,
        )
    })
    .await;
    let active = state.active.lock().map_err(|_| "busy".to_string())?.take();
    if active.is_some_and(|t| t.is_cancelled()) {
        return Err("cancelled".into());
    }
    job.map_err(|_| "scan".to_string())?.map_err(str::to_string)
}

#[tauri::command]
fn clear_history(app: tauri::AppHandle) -> Result<(), String> {
    let path = history_path(&app).map_err(str::to_string)?;
    match std::fs::remove_file(path) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(_) => Err("save".into()),
    }
}

#[tauri::command]
fn scan_history(app: tauri::AppHandle) -> Vec<HistoryEntry> {
    history_path(&app)
        .map(|p| load_history_from(&p))
        .unwrap_or_default()
}

#[tauri::command]
fn cancel_scan(state: tauri::State<'_, ScanState>) -> bool {
    if let Ok(active) = state.active.lock() {
        if let Some(token) = active.as_ref() {
            token.cancel();
            return true;
        }
    }
    false
}

#[tauri::command]
async fn reopen(app: tauri::AppHandle) -> Result<(), String> {
    let dest = report_path(&app).map_err(|e| e.to_string())?;
    if !dest.is_file() {
        return Err("save".to_string());
    }
    tauri::async_runtime::spawn_blocking(move || {
        open::that_detached(dest).map_err(|_| "browser".to_string())
    })
    .await
    .map_err(|_| "browser".to_string())?
}

fn main() {
    tauri::Builder::default()
        .manage(ScanState::default())
        .invoke_handler(tauri::generate_handler![
            choose_folder,
            choose_archive,
            inspect_target,
            analyze_target,
            check_share,
            cancel_scan,
            reopen,
            scan_history,
            clear_history
        ])
        .run(tauri::generate_context!())
        .expect("Cannot start VibeLint");
}
