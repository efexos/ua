//! Linux and BSD browser and default-browser detection.

use crate::types::{BrowserInfo, BrowserKind};
#[cfg(any(
    target_os = "linux",
    target_os = "freebsd",
    target_os = "openbsd",
    target_os = "netbsd"
))]
use crate::util::{cmd_output, cmd_output_allow_stderr};

#[cfg(any(
    target_os = "linux",
    target_os = "freebsd",
    target_os = "openbsd",
    target_os = "netbsd"
))]
const UNIX_CANDIDATES: &[(BrowserKind, &str, &str)] = &[
    (BrowserKind::Chrome, "google-chrome", "Google Chrome"),
    (BrowserKind::Chrome, "google-chrome-stable", "Google Chrome"),
    (
        BrowserKind::Chrome,
        "google-chrome-beta",
        "Google Chrome Beta",
    ),
    (BrowserKind::Chromium, "chromium", "Chromium"),
    (BrowserKind::Chromium, "chromium-browser", "Chromium"),
    (BrowserKind::Edge, "microsoft-edge", "Microsoft Edge"),
    (
        BrowserKind::Edge,
        "microsoft-edge-stable",
        "Microsoft Edge",
    ),
    (BrowserKind::Firefox, "firefox", "Firefox"),
    (BrowserKind::Firefox, "firefox-esr", "Firefox ESR"),
    (BrowserKind::Brave, "brave-browser", "Brave"),
    (BrowserKind::Brave, "brave", "Brave"),
    (BrowserKind::Opera, "opera", "Opera"),
    (BrowserKind::Opera, "opera-stable", "Opera"),
    (BrowserKind::Vivaldi, "vivaldi", "Vivaldi"),
    (BrowserKind::Vivaldi, "vivaldi-stable", "Vivaldi"),
    (BrowserKind::LibreWolf, "librewolf", "LibreWolf"),
    (BrowserKind::Waterfox, "waterfox", "Waterfox"),
    (BrowserKind::Zen, "zen-browser", "Zen Browser"),
];

#[cfg(any(
    target_os = "linux",
    target_os = "freebsd",
    target_os = "openbsd",
    target_os = "netbsd"
))]
pub(super) fn detect_browsers() -> Vec<BrowserInfo> {
    use std::collections::HashSet;
    use std::path::PathBuf;

    let mut seen_paths = HashSet::new();
    let mut out = Vec::new();

    for &(kind, bin, name) in UNIX_CANDIDATES {
        if let Some(path) = which_executable(bin) {
            let canonical = std::fs::canonicalize(&path).unwrap_or_else(|_| PathBuf::from(&path));
            if !seen_paths.insert(canonical) {
                continue;
            }
            out.push(BrowserInfo {
                name: name.to_string(),
                kind,
                version: cmd_output_allow_stderr(&path, &["--version"]),
                path: Some(path),
                is_default: false,
            });
        }
    }

    #[cfg(target_os = "linux")]
    {
        if let Some(list) = cmd_output(
            "flatpak",
            &["list", "--app", "--columns=application,version"],
        ) {
            out.extend(parse_flatpak_list(&list));
        }

        if let Some(list) = cmd_output("snap", &["list"]) {
            out.extend(parse_snap_list(&list));
        }
    }

    out
}

#[cfg(any(
    target_os = "linux",
    target_os = "freebsd",
    target_os = "openbsd",
    target_os = "netbsd"
))]
fn which_executable(bin: &str) -> Option<String> {
    use std::env;
    use std::os::unix::fs::PermissionsExt;

    let path_var = env::var_os("PATH")?;
    for dir in env::split_paths(&path_var) {
        let full = dir.join(bin);
        if full.is_file()
            && let Ok(meta) = std::fs::metadata(&full)
            && (meta.permissions().mode() & 0o111 != 0)
        {
            return Some(full.to_string_lossy().to_string());
        }
    }
    None
}

#[cfg(any(target_os = "linux", test))]
fn parse_flatpak_list(list: &str) -> Vec<BrowserInfo> {
    const KNOWN: &[(&str, BrowserKind, &str)] = &[
        ("com.google.Chrome", BrowserKind::Chrome, "Google Chrome"),
        ("org.chromium.Chromium", BrowserKind::Chromium, "Chromium"),
        ("com.microsoft.Edge", BrowserKind::Edge, "Microsoft Edge"),
        ("org.mozilla.firefox", BrowserKind::Firefox, "Firefox"),
        ("com.brave.Browser", BrowserKind::Brave, "Brave Browser"),
        ("com.opera.Opera", BrowserKind::Opera, "Opera"),
        ("com.vivaldi.Vivaldi", BrowserKind::Vivaldi, "Vivaldi"),
        (
            "io.gitlab.librewolf-community",
            BrowserKind::LibreWolf,
            "LibreWolf",
        ),
        ("app.zen_browser.zen", BrowserKind::Zen, "Zen Browser"),
    ];

    let mut out = Vec::new();
    for line in list.lines() {
        let mut parts = line.split_whitespace();
        let app_id = parts.next().unwrap_or("");
        let ver = parts.next().map(ToString::to_string);

        for &(id, kind, name) in KNOWN {
            if app_id == id {
                out.push(BrowserInfo {
                    name: name.to_string(),
                    kind,
                    path: Some(format!("flatpak:{id}")),
                    version: ver.clone(),
                    is_default: false,
                });
            }
        }
    }
    out
}

#[cfg(any(target_os = "linux", test))]
fn parse_snap_list(list: &str) -> Vec<BrowserInfo> {
    let mut out = Vec::new();
    for line in list.lines().skip(1) {
        let cols: Vec<&str> = line.split_whitespace().collect();
        if cols.len() < 2 {
            continue;
        }
        let name = cols[0];
        let version = cols[1].to_string();

        let (kind, pretty) = match name {
            "chromium" => (BrowserKind::Chromium, "Chromium"),
            "firefox" => (BrowserKind::Firefox, "Firefox"),
            "brave" | "brave-browser" => (BrowserKind::Brave, "Brave Browser"),
            "opera" => (BrowserKind::Opera, "Opera"),
            "vivaldi" => (BrowserKind::Vivaldi, "Vivaldi"),
            _ => continue,
        };

        out.push(BrowserInfo {
            name: pretty.to_string(),
            kind,
            path: Some(format!("snap:{name}")),
            version: Some(version),
            is_default: false,
        });
    }
    out
}

#[cfg(any(
    target_os = "linux",
    target_os = "freebsd",
    target_os = "openbsd",
    target_os = "netbsd"
))]
pub(super) fn detect_default_browser() -> Option<BrowserKind> {
    if let Some(desktop) = cmd_output("xdg-settings", &["get", "default-web-browser"])
        && let Some(kind) = map_desktop_entry(&desktop)
    {
        return Some(kind);
    }

    if let Some(home) = std::env::var_os("HOME") {
        let mimeapps = std::path::PathBuf::from(home).join(".config/mimeapps.list");
        if let Ok(contents) = std::fs::read_to_string(mimeapps)
            && let Some(desktop) = parse_mimeapps_https(&contents)
        {
            return map_desktop_entry(&desktop);
        }
    }

    None
}

#[cfg(any(
    target_os = "linux",
    target_os = "freebsd",
    target_os = "openbsd",
    target_os = "netbsd",
    test
))]
fn parse_mimeapps_https(contents: &str) -> Option<String> {
    let mut in_default_section = false;
    for line in contents.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with('[') && trimmed.ends_with(']') {
            in_default_section = trimmed == "[Default Applications]";
            continue;
        }
        if in_default_section
            && let Some(val) = trimmed
                .strip_prefix("x-scheme-handler/https=")
                .or_else(|| trimmed.strip_prefix("x-scheme-handler/http="))
        {
            let first = val.split(';').next()?.trim();
            if !first.is_empty() {
                return Some(first.to_string());
            }
        }
    }
    None
}

#[cfg(any(
    target_os = "linux",
    target_os = "freebsd",
    target_os = "openbsd",
    target_os = "netbsd",
    test
))]
fn map_desktop_entry(entry: &str) -> Option<BrowserKind> {
    let lower = entry.to_ascii_lowercase();
    if lower.contains("google-chrome") || lower.contains("com.google.chrome") {
        Some(BrowserKind::Chrome)
    } else if lower.contains("microsoft-edge") || lower.contains("com.microsoft.edge") {
        Some(BrowserKind::Edge)
    } else if lower.contains("firefox") {
        Some(BrowserKind::Firefox)
    } else if lower.contains("brave") {
        Some(BrowserKind::Brave)
    } else if lower.contains("opera") {
        Some(BrowserKind::Opera)
    } else if lower.contains("vivaldi") {
        Some(BrowserKind::Vivaldi)
    } else if lower.contains("librewolf") {
        Some(BrowserKind::LibreWolf)
    } else if lower.contains("waterfox") {
        Some(BrowserKind::Waterfox)
    } else if lower.contains("zen") {
        Some(BrowserKind::Zen)
    } else if lower.contains("chromium") {
        Some(BrowserKind::Chromium)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_flatpak_and_snap_outputs() {
        let fp = "com.google.Chrome\t131.0.6778.85\norg.mozilla.firefox\t133.0\n";
        let fp_res = parse_flatpak_list(fp);
        assert_eq!(fp_res.len(), 2);
        assert_eq!(fp_res[0].kind, BrowserKind::Chrome);
        assert_eq!(fp_res[0].path.as_deref(), Some("flatpak:com.google.Chrome"));

        let snap = "Name Version Rev Tracking Publisher Notes\nfirefox 133.0-1 5361 latest/stable mozilla -\n";
        let snap_res = parse_snap_list(snap);
        assert_eq!(snap_res.len(), 1);
        assert_eq!(snap_res[0].kind, BrowserKind::Firefox);
        assert_eq!(snap_res[0].path.as_deref(), Some("snap:firefox"));
    }

    #[test]
    fn parses_mimeapps_default_browser() {
        let mimeapps = "[Default Applications]\nx-scheme-handler/https=firefox.desktop;\n";
        let desktop = parse_mimeapps_https(mimeapps).unwrap();
        assert_eq!(map_desktop_entry(&desktop), Some(BrowserKind::Firefox));
    }
}
