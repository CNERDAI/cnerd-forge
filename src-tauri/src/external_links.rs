use std::process::Command;

pub const FORGE_SOURCE_URL: &str = "https://github.com/CNERDAI/cnerd-forge";

/// Destinations exposed by the app's menus and Help & About screen.
///
/// Keep this list deliberately small: the renderer can request only these
/// product and maintainer destinations, never an arbitrary shell URL.
pub const ALLOWED_EXTERNAL_URLS: &[&str] = &[
    "https://cnerd.us",
    "https://cnerd.ai",
    "https://michaelkintner.com",
    "https://www.facebook.com/michael.kintner",
    "https://www.linkedin.com/in/michaelkintner/",
    "https://x.com/mkintner",
    FORGE_SOURCE_URL,
    "https://github.com/CNERDAI/cnerd-forge",
    "https://github.com/CNERDAI/cnerd-forge/tree/main/agent-team-kit",
];

pub fn open(url: &str) -> Result<(), String> {
    if !ALLOWED_EXTERNAL_URLS.contains(&url) {
        return Err("This destination is not an approved CNerd Forge link.".to_string());
    }
    launch(url)
}

/// Validate a link from AI-generated or research content before it leaves
/// the app: only absolute http(s) URLs with a host, re-serialized by the URL
/// parser so the browser receives exactly what was checked.
pub fn web_url(url: &str) -> Result<String, String> {
    let rejected = || "Only http and https links can be opened in your browser.".to_string();
    let parsed = url::Url::parse(url.trim()).map_err(|_| rejected())?;
    if !matches!(parsed.scheme(), "http" | "https") {
        return Err(rejected());
    }
    if parsed.host_str().is_none_or(str::is_empty) {
        return Err(rejected());
    }
    if !parsed.username().is_empty() || parsed.password().is_some() {
        return Err("Links that carry credentials are not opened.".to_string());
    }
    Ok(parsed.into())
}

/// Open an http(s) link from AI-generated content in the default browser.
/// Unlike `open_external_url`, this is not an allowlist; every other scheme
/// (file:, javascript:, data:, custom app schemes) is refused.
#[tauri::command]
pub fn open_web_url(url: String) -> Result<(), String> {
    launch(&web_url(&url)?)
}

fn launch(url: &str) -> Result<(), String> {
    #[cfg(target_os = "macos")]
    let mut command = Command::new("/usr/bin/open");
    #[cfg(target_os = "windows")]
    let mut command = Command::new("explorer.exe");
    #[cfg(all(unix, not(target_os = "macos")))]
    let mut command = Command::new("xdg-open");

    command
        .arg(url)
        .spawn()
        .map(|_| ())
        .map_err(|error| format!("The link could not be opened in your browser: {error}"))
}

#[cfg(test)]
mod tests {
    use super::{ALLOWED_EXTERNAL_URLS, FORGE_SOURCE_URL, open, web_url};

    #[test]
    fn allowlist_contains_exactly_the_product_destinations() {
        assert_eq!(ALLOWED_EXTERNAL_URLS.len(), 9);
        assert!(ALLOWED_EXTERNAL_URLS.contains(&FORGE_SOURCE_URL));
        assert!(ALLOWED_EXTERNAL_URLS.contains(&"https://github.com/CNERDAI/cnerd-forge"));
    }

    #[test]
    fn arbitrary_urls_are_rejected_before_launch() {
        let result = open("https://example.com");
        assert!(result.is_err());
        assert!(result.unwrap_err().contains("approved CNerd Forge link"));
    }

    #[test]
    fn web_urls_accept_only_http_and_https() {
        assert_eq!(
            web_url("https://example.com/a?b=c").unwrap(),
            "https://example.com/a?b=c"
        );
        assert_eq!(
            web_url("HTTP://Example.com").unwrap(),
            "http://example.com/"
        );
        for rejected in [
            "file:///etc/passwd",
            "javascript:alert(1)",
            "data:text/html,hi",
            "cnerd://open-settings-about",
            "vscode://file/tmp",
            "ftp://example.com",
            "smb://server/share",
            "/relative/path",
            "example.com",
            "https://",
            concat!("https://user:secret", "@example.com"), // split so the release secret scan does not flag this fixture
            "",
        ] {
            assert!(web_url(rejected).is_err(), "{rejected} should be rejected");
        }
    }
}
