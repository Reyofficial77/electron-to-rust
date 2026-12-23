mod source;
use std::path::PathBuf;
use tauri::{AppHandle, Emitter};

#[tauri::command]
async fn analyze(path: String) -> Result<etr_engine::Report, String> {
    tauri::async_runtime::spawn_blocking(move || etr_engine::analyze(&PathBuf::from(path)))
        .await.map_err(|e| e.to_string())?
}

#[tauri::command]
async fn convert(app: AppHandle, path: String) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || {
        etr_engine::convert(&PathBuf::from(path), |message| {
            let _ = app.emit("conversion-progress", message);
        }).map(|p| p.to_string_lossy().into_owned())
    }).await.map_err(|e| e.to_string())?
}

#[tauri::command]
fn open_directory(path: String) -> Result<(), String> {
    let directory = PathBuf::from(path).canonicalize().map_err(|e| e.to_string())?;
    if !directory.is_dir() { return Err("Not a directory".into()); }
    #[cfg(target_os = "windows")]
    let mut command = std::process::Command::new("explorer.exe");
    #[cfg(target_os = "macos")]
    let mut command = std::process::Command::new("open");
    #[cfg(target_os = "linux")]
    let mut command = std::process::Command::new("xdg-open");
    command.arg(directory).spawn().map_err(|e| e.to_string())?;
    Ok(())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .invoke_handler(tauri::generate_handler![analyze, convert, open_directory, source::fetch_source])
        .run(tauri::generate_context!())
        .expect("failed to run converter");
}
