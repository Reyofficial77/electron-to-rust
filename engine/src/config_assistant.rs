use serde::Serialize;
use serde_json::Value;
use std::{fs, path::Path};

#[derive(Serialize)]
struct Alias {
    find: String,
    replacement: String,
}

pub struct Plan {
    aliases: Vec<Alias>,
    pub notes: Vec<String>,
}

// Strip comments and trailing commas without changing quoted strings.
fn jsonc(input: &str) -> Option<Value> {
    let chars: Vec<char> = input.chars().collect();
    let mut clean = String::new();
    let (mut i, mut quoted, mut escaped) = (0, false, false);
    while i < chars.len() {
        let c = chars[i];
        if !quoted && c == '/' && chars.get(i + 1) == Some(&'/') {
            i += 2;
            while i < chars.len() && chars[i] != '\n' { i += 1; }
            continue;
        }
        if !quoted && c == '/' && chars.get(i + 1) == Some(&'*') {
            i += 2;
            while i + 1 < chars.len() && !(chars[i] == '*' && chars[i + 1] == '/') { i += 1; }
            i = (i + 2).min(chars.len());
            clean.push(' ');
            continue;
        }
        if !quoted && c == ',' {
            let next = chars[i + 1..].iter().find(|c| !c.is_whitespace());
            if matches!(next, Some('}' | ']')) { i += 1; continue; }
        }
        clean.push(c);
        if quoted {
            if escaped { escaped = false; }
            else if c == '\\' { escaped = true; }
            else if c == '"' { quoted = false; }
        } else if c == '"' { quoted = true; }
        i += 1;
    }
    // Comments may appear between a trailing comma and its closing delimiter.
    let chars: Vec<char> = clean.chars().collect();
    let (mut quoted, mut escaped) = (false, false);
    let mut normalized = String::new();
    for (i, &c) in chars.iter().enumerate() {
        if !quoted && c == ',' && matches!(chars[i + 1..].iter().find(|c| !c.is_whitespace()), Some('}' | ']')) { continue; }
        normalized.push(c);
        if quoted {
            if escaped { escaped = false; }
            else if c == '\\' { escaped = true; }
            else if c == '"' { quoted = false; }
        } else if c == '"' { quoted = true; }
    }
    serde_json::from_str(&normalized).ok()
}

fn safe_relative(value: &str) -> Option<String> {
    let value = value.replace('\\', "/");
    if value.starts_with('/') || value.contains(':') || value.contains('*') ||
        value.split('/').any(|part| part == "..") { return None; }
    Some(value.trim_start_matches("./").trim_end_matches('/').to_string())
}

pub fn plan(root: &Path) -> Plan {
    let mut aliases = Vec::new();
    let mut notes = vec!["Use a standalone Vite configuration without Electron plugins.".into()];
    let tsconfig = fs::read_to_string(root.join("tsconfig.json")).ok().and_then(|s| jsonc(&s));
    if let Some(config) = tsconfig {
        let options = &config["compilerOptions"];
        let base = options["baseUrl"].as_str().unwrap_or(".");
        if let Some(paths) = options["paths"].as_object() {
            for (key, targets) in paths {
                let Some(target) = targets.as_array().and_then(|a| a.first()).and_then(Value::as_str) else { continue };
                let wildcard = key.ends_with("/*");
                if key.contains('*') && !wildcard { continue; }
                if wildcard != target.ends_with("/*") { continue; }
                let find = key.strip_suffix("/*").unwrap_or(key);
                let target = target.strip_suffix("/*").unwrap_or(target);
                let Some(replacement) = safe_relative(&format!("{base}/{target}")) else { continue };
                if find.is_empty() || replacement.is_empty() { continue; }
                notes.push(format!("Mapped TypeScript alias {find} to {replacement}."));
                aliases.push(Alias { find: find.into(), replacement });
            }
        }
        if config.get("extends").is_some() {
            notes.push("Inherited TypeScript settings require manual review.".into());
        }
    }
    if aliases.is_empty() && root.join("src").is_dir() {
        aliases.push(Alias { find: "@".into(), replacement: "src".into() });
        notes.push("Added the common @ alias for src.".into());
    }
    Plan { aliases, notes }
}

pub fn vite_config(root: &Path) -> String {
    let aliases = serde_json::to_string(&plan(root).aliases).unwrap_or_else(|_| "[]".into());
    include_str!("../templates/vite.tauri.config.mjs").replace("__ETR_ALIASES__", &aliases)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn parses_jsonc_without_damaging_strings() {
        let value = jsonc(r#"{
            // comment
            "url": "https://example.com/a,}",
            "paths": { "@/*": ["./src/*",], }, /* note */
        }"#).unwrap();
        assert_eq!(value["url"], "https://example.com/a,}");
        assert_eq!(value["paths"]["@/*"][0], "./src/*");
    }
    #[test]
    fn rejects_external_alias_paths() {
        assert!(safe_relative("../outside").is_none());
        assert!(safe_relative("C:\\outside").is_none());
        assert_eq!(safe_relative("./src").as_deref(), Some("src"));
    }
}
