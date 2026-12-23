/// Validate a public HTTPS Git repository URL and return its local directory name.
pub fn repository_name(url: &str) -> Result<String, String> {
    let rest = url.strip_prefix("https://").ok_or("Use an HTTPS Git repository URL")?;
    if rest.contains(['?', '#', '\\', '@']) || rest.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return Err("Credentials, query strings and fragments are not supported".into());
    }
    let (host, path) = rest.split_once('/').ok_or("Repository URL needs a path")?;
    let host_parts: Vec<_> = host.split(':').collect();
    if host_parts.len() > 2 || host_parts[0].is_empty() ||
        !host_parts[0].chars().all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-') ||
        (host_parts.len() == 2 && host_parts[1].parse::<u16>().is_err()) {
        return Err("Invalid repository host".into());
    }
    let path = path.trim_end_matches('/');
    let parts: Vec<_> = path.split('/').collect();
    if parts.iter().any(|p| p.is_empty() || *p == "." || *p == ".." ||
        !p.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))) {
        return Err("Use a repository URL without encoded or special path characters".into());
    }
    if matches!(host_parts[0].to_ascii_lowercase().as_str(), "github.com" | "bitbucket.org") && parts.len() != 2 {
        return Err("Use the repository root URL, without a branch or file path".into());
    }
    let last = parts.last().ok_or("Missing repository name")?;
    let name = last.strip_suffix(".git").unwrap_or(last);
    let stem = name.split('.').next().unwrap_or("").to_ascii_uppercase();
    let reserved = matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL") ||
        (stem.len() == 4 && (stem.starts_with("COM") || stem.starts_with("LPT")) &&
         matches!(stem.as_bytes()[3], b'1'..=b'9'));
    if name.is_empty() || name.len() > 100 || name.starts_with('.') || name.ends_with('.') || reserved {
        return Err("Repository name cannot be used as a local folder".into());
    }
    Ok(name.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn accepts_public_git_urls() {
        assert_eq!(repository_name("https://github.com/owner/demo.git").unwrap(), "demo");
        assert_eq!(repository_name("https://gitlab.com/group/sub/demo/").unwrap(), "demo");
    }
    #[test]
    fn rejects_unsafe_urls() {
        for url in ["file:///tmp/demo", "https://user:token@github.com/a/b", "https://github.com/a/b/tree/main",
            "https://example.com/a/../b", "https://example.com/a/CON", "https://example.com/a/b?token=x"] {
            assert!(repository_name(url).is_err(), "{url}");
        }
    }
}
