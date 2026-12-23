use std::{fs, path::PathBuf, process::Command};
use tauri::{AppHandle, Emitter};

#[tauri::command]
pub async fn fetch_source(app: AppHandle, url: String, parent: String) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let name = etr_engine::source_url::repository_name(&url)?;
        let parent = PathBuf::from(parent).canonicalize().map_err(|e| format!("Invalid download folder: {e}"))?;
        if !parent.is_dir() { return Err("Select a download folder".into()); }
        let target = parent.join(name);
        fs::create_dir(&target).map_err(|e| format!("Cannot create {}. Existing folders are never overwritten. {e}", target.display()))?;
        let result = (|| {
            let mut git = Command::new("git");
            git.args(["-c", "protocol.allow=never", "-c", "protocol.https.allow=always",
                "-c", "http.followRedirects=false", "clone", "--depth", "1", "--single-branch",
                "--no-tags", "--no-recurse-submodules", "--template=", "--", &url, "."])
                .current_dir(&target)
                .env("GIT_TERMINAL_PROMPT", "0")
                .env("GIT_LFS_SKIP_SMUDGE", "1")
                .env("GIT_CONFIG_NOSYSTEM", "1")
                .env("GIT_CONFIG_GLOBAL", if cfg!(windows) { "NUL" } else { "/dev/null" });
            #[cfg(windows)]
            {
                use std::os::windows::process::CommandExt;
                git.creation_flags(0x08000000);
            }
            let args = git.get_args().map(|arg| format!("{:?}", arg)).collect::<Vec<_>>().join(" ");
            let _ = app.emit("conversion-progress", format!("git {args}"));
            let output = git.output().map_err(|e| format!("Git could not be started. Install Git and add it to PATH. {e}"))?;
            if !output.status.success() {
                let message: String = String::from_utf8_lossy(&output.stderr).chars().take(1500).collect();
                return Err(format!("Git clone failed. Use a public repository root URL. {message}"));
            }
            Ok(target.to_string_lossy().into_owned())
        })();
        if result.is_err() { let _ = fs::remove_dir_all(&target); }
        result
    }).await.map_err(|e| e.to_string())?
}
