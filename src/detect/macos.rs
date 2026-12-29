//! macOS browser and default-browser detection.

use crate::types::BrowserKind;
#[cfg(target_os = "macos")]
use crate::types::BrowserInfo;
#[cfg(target_os = "macos")]
use crate::util::{cmd_output, extract_plist_xml_string};

#[cfg(target_os = "macos")]
const MACOS_APPS: &[(BrowserKind, &str, &str)] = &[
    (BrowserKind::Safari, "Safari", "Safari.app"),
    (BrowserKind::Chrome, "Google Chrome", "Google Chrome.app"),
    (
        BrowserKind::Chrome,
        "Google Chrome Beta",
        "Google Chrome Beta.app",
    ),
    (
        BrowserKind::Chrome,
        "Google Chrome Canary",
        "Google Chrome Canary.app",
    ),
    (BrowserKind::Edge, "Microsoft Edge", "Microsoft Edge.app"),
    (
        BrowserKind::Edge,
        "Microsoft Edge Beta",
        "Microsoft Edge Beta.app",
    ),
    (BrowserKind::Firefox, "Firefox", "Firefox.app"),
    (
        BrowserKind::Firefox,
        "Firefox Developer Edition",
        "Firefox Developer Edition.app",
    ),
    (
        BrowserKind::Firefox,
        "Firefox Nightly",
        "Firefox Nightly.app",
    ),
    (BrowserKind::Brave, "Brave Browser", "Brave Browser.app"),
    (BrowserKind::Opera, "Opera", "Opera.app"),
    (BrowserKind::Opera, "Opera GX", "Opera GX.app"),
    (BrowserKind::Chromium, "Chromium", "Chromium.app"),
    (BrowserKind::Vivaldi, "Vivaldi", "Vivaldi.app"),
    (BrowserKind::Arc, "Arc", "Arc.app"),
    (BrowserKind::Zen, "Zen Browser", "Zen Browser.app"),
    (BrowserKind::Zen, "Zen", "Zen.app"),
    (BrowserKind::LibreWolf, "LibreWolf", "LibreWolf.app"),
    (BrowserKind::Waterfox, "Waterfox", "Waterfox.app"),
    (BrowserKind::Orion, "Orion", "Orion.app"),
];

#[cfg(target_os = "macos")]
pub(super) fn detect_browsers() -> Vec<BrowserInfo> {
    use std::path::PathBuf;

    let mut roots = vec![PathBuf::from("/Applications")];
    if let Some(home) = std::env::var_os("HOME") {
        roots.push(PathBuf::from(home).join("Applications"));
    }

    let mut out = Vec::new();
    for root in roots {
        for &(kind, name, bundle) in MACOS_APPS {
            let app_path = root.join(bundle);
            if app_path.exists() {
                let path_str = app_path.to_string_lossy().to_string();
                let version = macos_app_version(&path_str);
                out.push(BrowserInfo {
                    name: name.to_string(),
                    kind,
                    path: Some(path_str),
                    version,
                    is_default: false,
                });
            }
        }
    }
    out
}

#[cfg(target_os = "macos")]
fn macos_app_version(app_path: &str) -> Option<String> {
    let plist = format!("{app_path}/Contents/Info.plist");

    if let Ok(bytes) = std::fs::read(&plist)
        && (bytes.starts_with(b"<?xml") || bytes.starts_with(b"<!DOCTYPE"))
        && let Ok(xml) = std::str::from_utf8(&bytes)
        && let Some(ver) = extract_plist_xml_string(xml, "CFBundleShortVersionString")
    {
        return Some(ver);
    }

    if let Some(v) = cmd_output(
        "plutil",
        &[
            "-extract",
            "CFBundleShortVersionString",
            "raw",
            "-o",
            "-",
            &plist,
        ],
    ) {
        return Some(v);
    }

    cmd_output(
        "/usr/libexec/PlistBuddy",
        &["-c", "Print :CFBundleShortVersionString", &plist],
    )
}

#[cfg(target_os = "macos")]
pub(super) fn detect_default_browser() -> Option<BrowserKind> {
    let home = std::env::var_os("HOME")?;
    let plist = std::path::PathBuf::from(home)
        .join("Library/Preferences/com.apple.LaunchServices/com.apple.launchservices.secure.plist");
    if !plist.exists() {
        return None;
    }

    let xml = cmd_output(
        "plutil",
        &["-convert", "xml1", "-o", "-", &plist.to_string_lossy()],
    )?;
    parse_macos_launchservices_https_handler(&xml)
}

/// Parse `LSHandlerRoleAll` for the `https` `LSHandlerURLScheme` from `LaunchServices` XML plist.
#[cfg(any(target_os = "macos", test))]
fn parse_macos_launchservices_https_handler(xml: &str) -> Option<BrowserKind> {
    let section = xml
        .find("<key>LSHandlers</key>")
        .map_or(xml, |idx| &xml[idx..]);

    let mut pos = 0;
    while let Some(rel_start) = section[pos..].find("<dict>") {
        let dict_start = pos + rel_start;
        let mut depth = 0usize;
        let mut scan = dict_start;
        let mut dict_end = None;

        while scan < section.len() {
            if section[scan..].starts_with("<dict>") {
                depth += 1;
                scan += "<dict>".len();
            } else if section[scan..].starts_with("</dict>") {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    dict_end = Some(scan);
                    break;
                }
                scan += "</dict>".len();
            } else {
                let next_open = section[scan + 1..].find("<dict>");
                let next_close = section[scan + 1..].find("</dict>");
                let step = match (next_open, next_close) {
                    (Some(a), Some(b)) => a.min(b) + 1,
                    (Some(a), None) => a + 1,
                    (None, Some(b)) => b + 1,
                    (None, None) => break,
                };
                scan += step;
            }
        }

        let Some(end) = dict_end else {
            break;
        };

        let block = &section[dict_start + "<dict>".len()..end];
        if let Some((scheme, role)) = extract_top_level_handler_fields(block)
            && scheme.eq_ignore_ascii_case("https")
            && let Some(kind) = map_macos_bundle_id(&role.to_ascii_lowercase())
        {
            return Some(kind);
        }

        pos = end + "</dict>".len();
    }
    None
}

#[cfg(any(target_os = "macos", test))]
fn extract_top_level_handler_fields(block: &str) -> Option<(String, String)> {
    // Strip nested `<dict>...</dict>` blocks so nested `LSHandlerPreferredVersions`
    // (`<key>LSHandlerRoleAll</key><string>-</string>`) cannot shadow the top-level key.
    let mut top = String::with_capacity(block.len());
    let mut depth = 0usize;
    let mut idx = 0;
    while idx < block.len() {
        if block[idx..].starts_with("<dict>") {
            depth += 1;
            idx += "<dict>".len();
        } else if block[idx..].starts_with("</dict>") {
            depth = depth.saturating_sub(1);
            idx += "</dict>".len();
        } else {
            let ch = block[idx..].chars().next()?;
            if depth == 0 {
                top.push(ch);
            }
            idx += ch.len_utf8();
        }
    }

    let scheme = crate::util::extract_plist_xml_string(&top, "LSHandlerURLScheme")?;
    let role = crate::util::extract_plist_xml_string(&top, "LSHandlerRoleAll")?;
    Some((scheme, role))
}

#[allow(dead_code)]
fn map_macos_bundle_id(bundle_id: &str) -> Option<BrowserKind> {
    match bundle_id {
        "com.apple.safari" => Some(BrowserKind::Safari),
        s if s.starts_with("com.google.chrome") => Some(BrowserKind::Chrome),
        s if s.starts_with("com.microsoft.edgemac") => Some(BrowserKind::Edge),
        s if s.starts_with("org.mozilla.firefox") => Some(BrowserKind::Firefox),
        s if s.starts_with("com.brave.browser") => Some(BrowserKind::Brave),
        s if s.starts_with("com.operasoftware.opera") => Some(BrowserKind::Opera),
        "org.chromium.chromium" => Some(BrowserKind::Chromium),
        "com.vivaldi.vivaldi" => Some(BrowserKind::Vivaldi),
        "company.thebrowser.browser" => Some(BrowserKind::Arc),
        "app.zen-browser.zen" | "org.mozilla.zen" => Some(BrowserKind::Zen),
        "org.mozilla.librewolf" => Some(BrowserKind::LibreWolf),
        "net.waterfox.waterfox" => Some(BrowserKind::Waterfox),
        "com.kagi.kagimacos" => Some(BrowserKind::Orion),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_launchservices_https_handler() {
        let xml = r#"<?xml version="1.0" encoding="UTF-8"?>
<plist version="1.0">
<dict>
    <key>LSHandlers</key>
    <array>
        <dict>
            <key>LSHandlerURLScheme</key>
            <string>mailto</string>
            <key>LSHandlerRoleAll</key>
            <string>com.apple.mail</string>
        </dict>
        <dict>
            <key>LSHandlerPreferredVersions</key>
            <dict>
                <key>LSHandlerRoleAll</key>
                <string>-</string>
            </dict>
            <key>LSHandlerRoleAll</key>
            <string>company.thebrowser.Browser</string>
            <key>LSHandlerURLScheme</key>
            <string>https</string>
        </dict>
    </array>
</dict>
</plist>"#;
        assert_eq!(
            parse_macos_launchservices_https_handler(xml),
            Some(BrowserKind::Arc)
        );
    }
}
