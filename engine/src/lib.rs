pub mod source_url;
pub mod config_assistant;
use serde::Serialize;
use serde_json::{json, Value};
use std::{fs, path::{Path, PathBuf}};

#[derive(Debug, Default, Serialize)]
pub struct WindowSettings {
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub title: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct Report {
    pub name: String,
    pub files: usize,
    pub framework: String,
    pub warnings: Vec<String>,
    pub features: Vec<String>,
    pub adjustments: Vec<String>,
    pub window: WindowSettings,
}

fn excluded(name: &str) -> bool {
    name.starts_with('.') || matches!(name, "node_modules" | "dist" | "build" | "out" | "release" | "target" | "coverage" | "src-tauri")
}
fn electron_file(path: &Path) -> bool {
    let name = path.file_name().and_then(|s| s.to_str()).unwrap_or("").to_lowercase();
    matches!(name.as_str(), "main.js" | "main.ts" | "main.cjs" | "main.mjs" | "preload.js" | "preload.ts" | "preload.cjs" | "preload.mjs" | "electron.js" | "electron.ts")
}
fn package(root: &Path) -> Result<Value, String> {
    let data = fs::read_to_string(root.join("package.json")).map_err(|e| format!("Cannot read package.json: {e}"))?;
    serde_json::from_str(&data).map_err(|e| format!("Invalid package.json: {e}"))
}
fn walk(root: &Path, relative: &Path, files: &mut Vec<PathBuf>, depth: usize) -> Result<(), String> {
    if depth > 32 { return Err("Project directory nesting exceeds 32 levels".into()); }
    for entry in fs::read_dir(root.join(relative)).map_err(|e| e.to_string())? {
        let entry = entry.map_err(|e| e.to_string())?;
        let name = entry.file_name();
        if excluded(&name.to_string_lossy()) { continue; }
        let kind = entry.file_type().map_err(|e| e.to_string())?;
        let rel = relative.join(name);
        if kind.is_symlink() { continue; }
        if kind.is_dir() { walk(root, &rel, files, depth + 1)?; }
        else if kind.is_file() {
            files.push(rel);
            if files.len() > 50000 { return Err("Project exceeds 50,000 files".into()); }
        }
    }
    Ok(())
}
fn window_settings(source: &str) -> Option<WindowSettings> {
    let options = source.split_once("new BrowserWindow(")?.1.trim_start().strip_prefix('{')?.split('}').next()?;
    let mut settings = WindowSettings::default();
    for field in options.split(',') {
        let Some((key, value)) = field.split_once(':') else { continue };
        let value = value.trim();
        match key.trim() {
            "width" | "height" => {
                if let Ok(number) = value.parse::<u32>() {
                    if (100..=10000).contains(&number) {
                        if key.trim() == "width" { settings.width = Some(number); }
                        else { settings.height = Some(number); }
                    }
                }
            }
            "title" if value.len() >= 2 => {
                let quote = value.as_bytes()[0];
                if (quote == b'\'' || quote == b'"') && value.as_bytes().last() == Some(&quote) {
                    settings.title = Some(value[1..value.len()-1].to_string());
                }
            }
            _ => {}
        }
    }
    Some(settings)
}
fn dependency(pkg: &Value, key: &str) -> bool {
    ["dependencies", "devDependencies"].iter().any(|group| pkg[*group].get(key).is_some())
}
pub fn analyze(root: &Path) -> Result<Report, String> {
    if !root.is_dir() { return Err("Select an existing project directory".into()); }
    let pkg = package(root)?;
    let mut files = Vec::new();
    walk(root, Path::new(""), &mut files, 0)?;
    let name = root.file_name().and_then(|x| x.to_str()).unwrap_or("project").to_string();
    let framework = if dependency(&pkg, "vite") { "Vite" } else if root.join("index.html").is_file() { "Static HTML" } else { "Unknown" }.to_string();
    let mut features = Vec::new();
    let patterns = [("BrowserWindow", "Windows"), ("ipcMain", "Main IPC"), ("ipcRenderer", "Renderer IPC"), ("contextBridge", "Preload bridge"), ("dialog.", "Dialogs"), ("Menu.", "Menus"), ("Tray", "Tray"), ("child_process", "Child processes")];
    let mut found = [false; 8];
    let mut electron = dependency(&pkg, "electron");
    let mut window = None;
    for file in &files {
        if !matches!(file.extension().and_then(|x| x.to_str()), Some("js" | "ts" | "jsx" | "tsx" | "mjs" | "cjs")) { continue; }
        let full = root.join(file);
        if fs::metadata(&full).map(|m| m.len()).unwrap_or(u64::MAX) > 524288 { continue; }
        if let Ok(content) = fs::read_to_string(full) {
            if window.is_none() { window = window_settings(&content); }
            electron |= content.contains("from 'electron'") || content.contains("from \"electron\"") || content.contains("require('electron')") || content.contains("require(\"electron\")");
            for (i, (pattern, _)) in patterns.iter().enumerate() { found[i] |= content.contains(pattern); }
        }
    }
    if !electron { return Err("No Electron dependency or import detected in this project".into()); }
    for (i, (_, label)) in patterns.iter().enumerate() { if found[i] { features.push(label.to_string()); } }
    let mut warnings = vec!["Electron main and preload code require manual migration to Rust commands.".into()];
    if !root.join("index.html").is_file() { warnings.push("A root index.html is required by this version.".into()); }
    if found[1] || found[2] || found[3] { warnings.push("IPC and preload bridges need manual replacement with Tauri commands.".into()); }
    if found[4..].iter().any(|x| *x) { warnings.push("System integrations need manual migration and Tauri permissions.".into()); }
    if pkg.get("dependencies").and_then(Value::as_object).map(|d| d.keys().any(|k| k.ends_with(".node") || k.starts_with("@electron/"))).unwrap_or(false) {
        warnings.push("Electron-specific dependencies may need replacements.".into());
    }
    warnings.push("Review copied frontend imports and build configuration before building.".into());
    Ok(Report { name, files: files.len(), framework, warnings, features, adjustments: config_assistant::plan(root).notes, window: window.unwrap_or_default() })
}
fn slug(name: &str) -> String {
    let s: String = name.chars().map(|c| if c.is_ascii_alphanumeric() { c.to_ascii_lowercase() } else { '-' }).collect();
    let s = s.trim_matches('-');
    if s.is_empty() { "app".into() } else { s.into() }
}
fn write(root: &Path, path: &str, content: impl AsRef<[u8]>) -> Result<(), String> {
    let file = root.join(path);
    if let Some(parent) = file.parent() { fs::create_dir_all(parent).map_err(|e| e.to_string())?; }
    fs::write(file, content).map_err(|e| e.to_string())
}

fn simple_bridge(root: &Path, files: &[PathBuf]) -> Option<(String, Vec<(String, String)>, Vec<(String, Value)>)> {
    use regex::Regex;
    let handlers = Regex::new(r#"ipcMain\.handle\(\s*['"]([A-Za-z][A-Za-z0-9_]*)['"]\s*,\s*(?:async\s*)?\(\s*(?:_?event)?\s*\)\s*=>\s*(?:\{\s*return\s+)?(true|false|null|-?\d+(?:\.\d+)?|'[^'\\\r\n]*'|"[^"\\\r\n]*")\s*;?\s*\}?\s*\)"#).ok()?;
    let expose = Regex::new(r#"contextBridge\.exposeInMainWorld\(\s*['"]([A-Za-z_$][A-Za-z0-9_$]*)['"]\s*,\s*\{([^{}]*)\}\s*\)"#).ok()?;
    let method = Regex::new(r#"^\s*([A-Za-z_$][A-Za-z0-9_$]*)\s*:\s*\(\s*\)\s*=>\s*ipcRenderer\.invoke\(\s*['"]([A-Za-z][A-Za-z0-9_]*)['"]\s*\)\s*$"#).ok()?;
    let mut values = std::collections::BTreeMap::new();
    let mut bridges = Vec::new();
    for file in files {
        if !matches!(file.extension().and_then(|s| s.to_str()), Some("js" | "ts" | "mjs" | "cjs")) { continue; }
        let full = root.join(file);
        if fs::metadata(&full).map(|m| m.len()).unwrap_or(u64::MAX) > 524288 { continue; }
        let Ok(source) = fs::read_to_string(full) else { continue };
        for capture in handlers.captures_iter(&source) {
            let literal = &capture[2];
            let value = if literal.starts_with('\'') {
                Some(json!(&literal[1..literal.len()-1]))
            } else { serde_json::from_str::<Value>(literal).ok() };
            if let Some(value) = value { values.insert(capture[1].to_string(), value); }
        }
        if let Some(capture) = expose.captures(&source) {
            let mut methods = Vec::new();
            let mut valid = true;
            for field in capture[2].split(',').filter(|s| !s.trim().is_empty()) {
                if let Some(m) = method.captures(field) { methods.push((m[1].to_string(), m[2].to_string())); }
                else { valid = false; break; }
            }
            if valid && !methods.is_empty() { bridges.push((capture[1].to_string(), methods)); }
        }
    }
    // Only migrate a complete, simple bridge with a matching constant handler for every method.
    if bridges.len() != 1 { return None; }
    let (name, methods) = bridges.pop()?;
    if methods.iter().any(|(_, channel)| !values.contains_key(channel)) { return None; }
    let mut used = std::collections::BTreeMap::new();
    for (_, channel) in &methods { used.insert(channel.clone(), values.get(channel)?.clone()); }
    Some((name, methods, used.into_iter().collect()))
}

fn generate(root: &Path, out: &Path, report: &Report, emit: &mut impl FnMut(&str)) -> Result<(), String> {
    macro_rules! write_logged {
        ($root:expr, $path:expr, $content:expr) => {{
            emit(&format!("[fs::write] {}", $root.join($path).display()));
            write($root, $path, $content)
        }};
    }
    let mut files = Vec::new();
    walk(root, Path::new(""), &mut files, 0)?;
    let bridge = simple_bridge(root, &files);
    for file in files {
        let name = file.file_name().and_then(|x| x.to_str()).unwrap_or("");
        if (electron_file(&file) && fs::read_to_string(root.join(&file)).map(|text| text.contains("electron") || text.contains("contextBridge") || text.contains("ipcRenderer")).unwrap_or(false)) || file.components().any(|c| c.as_os_str() == "electron") ||
          matches!(name, "package.json" | "package-lock.json" | "yarn.lock" | "pnpm-lock.yaml" | "bun.lockb") { continue; }
        let dest = out.join(&file);
        if let Some(p) = dest.parent() { fs::create_dir_all(p).map_err(|e| e.to_string())?; }
        emit(&format!("[fs::copy] {} -> {}", root.join(&file).display(), dest.display()));
        fs::copy(root.join(&file), dest).map_err(|e| format!("Copy {}: {e}", file.display()))?;
    }
    let mut pkg = package(root)?;
    let obj = pkg.as_object_mut().ok_or("package.json must be an object")?;
    if bridge.is_some() {
        if !obj.get("dependencies").map(Value::is_object).unwrap_or(false) { obj.insert("dependencies".into(), json!({})); }
        obj.get_mut("dependencies").unwrap().as_object_mut().unwrap().insert("@tauri-apps/api".into(), json!("^2.0.0"));
    }
    for group in ["dependencies", "devDependencies", "optionalDependencies"] {
        if let Some(deps) = obj.get_mut(group).and_then(Value::as_object_mut) {
            deps.retain(|k, _| !matches!(k.as_str(), "electron" | "electron-builder" | "electron-forge") && !k.starts_with("@electron/") && !k.starts_with("@electron-forge/"));
        }
    }
    obj.insert("name".into(), json!(slug(&report.name)));
    obj.insert("private".into(), json!(true));
    obj.remove("main");
    obj.remove("build");
    obj.insert("scripts".into(), json!({"dev":"vite --config vite.tauri.config.mjs","build":"vite build --config vite.tauri.config.mjs","tauri":"tauri"}));
    if !obj.get("devDependencies").map(Value::is_object).unwrap_or(false) { obj.insert("devDependencies".into(), json!({})); }
    let dev = obj.get_mut("devDependencies").unwrap().as_object_mut().unwrap();
    dev.entry("vite").or_insert(json!("^6.0.0"));
    dev.insert("@tauri-apps/cli".into(), json!("^2.0.0"));
    write_logged!(out, "package.json", serde_json::to_string_pretty(&pkg).map_err(|e| e.to_string())?)?;
    let config = json!({"$schema":"https://schema.tauri.app/config/2","productName":report.name,"version":"0.1.0","identifier":format!("dev.etr.{}", slug(&report.name)),
        "build":{"beforeDevCommand":"npm run dev","devUrl":"http://127.0.0.1:5173","beforeBuildCommand":"npm run build","frontendDist":"../dist"},
        "app":{"windows":[{"title":report.window.title.as_deref().unwrap_or(&report.name),"width":report.window.width.unwrap_or(1000),"height":report.window.height.unwrap_or(720)}],"security":{"csp":"default-src 'self'; style-src 'self' 'unsafe-inline'; img-src 'self' data: blob:; connect-src ipc: http://ipc.localhost"}},
        "bundle":{"active":true,"targets":"all","icon":["icons/icon.png","icons/icon.ico"]}});
    write_logged!(out, "src-tauri/tauri.conf.json", serde_json::to_string_pretty(&config).map_err(|e| e.to_string())?)?;
    write_logged!(out, "src-tauri/Cargo.toml", "[package]\nname = \"etr-generated\"\nversion = \"0.1.0\"\nedition = \"2021\"\n\n[lib]\nname = \"etr_generated_lib\"\ncrate-type = [\"staticlib\", \"cdylib\", \"rlib\"]\n\n[build-dependencies]\ntauri-build = { version = \"2\", features = [] }\n\n[dependencies]\ntauri = { version = \"2\", features = [] }\nserde_json = \"1\"\n")?;
    write_logged!(out, "src-tauri/build.rs", "fn main() { tauri_build::build() }\n")?;
    write_logged!(out, "src-tauri/src/main.rs", "#![cfg_attr(not(debug_assertions), windows_subsystem = \"windows\")]\nfn main() { etr_generated_lib::run(); }\n")?;
    let mut rust = String::new();
    if let Some((name, methods, values)) = &bridge {
        for (channel, value) in values {
            rust.push_str(&format!("#[tauri::command]\nfn etr_cmd_{channel}() -> serde_json::Value {{ serde_json::from_str({:?}).expect(\"valid JSON\") }}\n", value.to_string()));
        }
        let commands = values.iter().map(|(channel, _)| format!("etr_cmd_{channel}")).collect::<Vec<_>>().join(", ");
        rust.push_str(&format!("#[cfg_attr(mobile, tauri::mobile_entry_point)]\npub fn run() {{ tauri::Builder::default().invoke_handler(tauri::generate_handler![{commands}]).run(tauri::generate_context!()).expect(\"error running app\"); }}\n"));
        let mut js = String::from("import { invoke } from '@tauri-apps/api/core';\n");
        js.push_str(&format!("window[{name:?}] = {{\n"));
        for (method, channel) in methods {
            js.push_str(&format!("  {method:?}: () => invoke(\"etr_cmd_{channel}\"),\n"));
        }
        js.push_str("};\n");
        write_logged!(out, "etr-bridge.js", js)?;
        let html = fs::read_to_string(out.join("index.html")).map_err(|e| e.to_string())?;
        let script = "<script type=\"module\" src=\"/etr-bridge.js\"></script>";
        let html = if let Some(i) = html.find("<head>") { let end = i + 6; format!("{}{script}{}", &html[..end], &html[end..]) } else { format!("{script}{html}") };
        write_logged!(out, "index.html", html)?;
    } else {
        rust.push_str("#[cfg_attr(mobile, tauri::mobile_entry_point)]\npub fn run() { tauri::Builder::default().run(tauri::generate_context!()).expect(\"error running app\"); }\n");
    }
    write_logged!(out, "src-tauri/src/lib.rs", rust)?;
    write_logged!(out, "src-tauri/capabilities/default.json", "{\"identifier\":\"default\",\"windows\":[\"main\"],\"permissions\":[\"core:default\"]}")?;
    write_logged!(out, "vite.tauri.config.mjs", config_assistant::vite_config(root))?;
    write_logged!(out, ".github/workflows/build-windows.yml", include_str!("../templates/build-windows.yml"))?;
    write_logged!(out, ".gitignore", "node_modules/\ndist/\nsrc-tauri/target/\nsrc-tauri/gen/\n!/.github/\n!/.github/workflows/\n!/.github/workflows/**\n")?;
    write_logged!(out, "src-tauri/icons/icon.png", include_bytes!("../../src-tauri/icons/icon.png"))?;
    write_logged!(out, "src-tauri/icons/icon.ico", include_bytes!("../../src-tauri/icons/icon.ico"))?;
    let mut text = format!("# Migration report\n\nSource: {}\n\nFrontend: {}\n\n## Review required\n\n", report.name, report.framework);
    if bridge.is_some() { text.push_str("- A simple constant IPC bridge was migrated to Tauri commands. Verify its behavior.\n"); }
    for warning in &report.warnings { text.push_str(&format!("- {warning}\n")); }
    text.push_str("\nRun npm install, then npm run tauri dev. Port Electron APIs before relying on this app.\n");
    text.push_str("\n## Windows builds\n\nCommit this project to a GitHub repository and run Actions → Build Windows executable. The workflow uploads the portable executable and installers as artifacts. Review and port Electron APIs before relying on the build.\n");
    text.push_str("\nThe generated Vite configuration skips Electron plugins. Port renderer-specific aliases, environment definitions and plugins from the original Vite configuration as needed.\n");
    write_logged!(out, "MIGRATION.md", text)?;
    Ok(())
}
pub fn convert(root: &Path, mut emit: impl FnMut(&str)) -> Result<PathBuf, String> {
    let root = fs::canonicalize(root).map_err(|e| e.to_string())?;
    emit(&format!("[etr_engine::analyze] {}", root.display()));
    let report = analyze(&root)?;
    if !root.join("index.html").is_file() { return Err("A root index.html is required for conversion".into()); }
    let parent = root.parent().ok_or("Cannot convert a filesystem root")?;
    let out = parent.join(format!("{}-etr", report.name));
    fs::create_dir(&out).map_err(|e| format!("Cannot create {}. Existing outputs are never overwritten. {e}", out.display()))?;
    if let Err(error) = generate(&root, &out, &report, &mut emit) {
        let _ = fs::remove_dir_all(&out);
        return Err(error);
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn fixture() -> PathBuf {
        let unique = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
        let base = std::env::temp_dir().join(format!("etr-test-{}-{unique}", std::process::id()));
        let root = base.join("sample");
        fs::create_dir_all(root.join("src")).unwrap();
        fs::write(root.join("package.json"), r#"{"name":"sample","devDependencies":{"electron":"^30","vite":"^6"}}"#).unwrap();
        fs::write(root.join("index.html"), "<html></html>").unwrap();
        fs::write(root.join("main.js"), "const {BrowserWindow} = require('electron'); new BrowserWindow({ width: 800, height: 600 });").unwrap();
        fs::write(root.join("src/app.js"), "console.log('hello')").unwrap();
        root
    }
    #[test]
    fn scans_and_generates_without_modifying_source() {
        let root = fixture();
        let report = analyze(&root).unwrap();
        assert!(report.features.contains(&"Windows".to_string()));
        assert_eq!(report.window.width, Some(800));
        let out = convert(&root, |_| {}).unwrap();
        assert!(root.join("main.js").exists());
        assert!(!out.join("main.js").exists());
        assert!(out.join("src/app.js").exists());
        assert!(out.join("src-tauri/tauri.conf.json").exists());
        assert!(convert(&root, |_| {}).is_err());
        fs::remove_dir_all(root.parent().unwrap()).unwrap();
    }
    #[test]
    fn includes_windows_build_workflow() {
        let root = fixture();
        let out = convert(&root, |_| {}).unwrap();
        let workflow = fs::read_to_string(out.join(".github/workflows/build-windows.yml")).unwrap();
        assert!(workflow.contains("npm run tauri build"));
        assert!(workflow.contains("node-version: 24"));
        assert!(workflow.contains("artifacts/portable.exe"));
        assert!(out.join(".gitignore").is_file());
        fs::remove_dir_all(root.parent().unwrap()).unwrap();
    }

    #[test]
    fn migrates_simple_constant_bridge() {
        let root = fixture();
        fs::write(root.join("main.js"), "ipcMain.handle('ping', () => 'pong');").unwrap();
        fs::write(root.join("preload.js"), "contextBridge.exposeInMainWorld('api', { ping: () => ipcRenderer.invoke('ping') });").unwrap();
        let out = convert(&root, |_| {}).unwrap();
        assert!(out.join("etr-bridge.js").is_file());
        assert!(fs::read_to_string(out.join("src-tauri/src/lib.rs")).unwrap().contains("etr_cmd_ping"));
        assert!(fs::read_to_string(out.join("src-tauri/Cargo.toml")).unwrap().contains("serde_json"));
        fs::remove_dir_all(root.parent().unwrap()).unwrap();
    }
    #[test]
    fn rejects_non_electron() {
        let root = fixture();
        fs::write(root.join("package.json"), "{}").unwrap();
        fs::remove_file(root.join("main.js")).unwrap();
        assert!(analyze(&root).is_err());
        fs::remove_dir_all(root.parent().unwrap()).unwrap();
    }
}
