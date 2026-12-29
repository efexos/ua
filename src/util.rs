//! Internal subprocess and XML plist parsing helpers.

/// Run a command and return its stdout as a trimmed UTF-8 string.
#[cfg(any(
    target_os = "macos",
    target_os = "linux",
    target_os = "freebsd",
    target_os = "openbsd",
    target_os = "netbsd",
    target_os = "android"
))]
#[allow(dead_code)]
pub fn cmd_output(cmd: &str, args: &[&str]) -> Option<String> {
    use std::process::Command;
    let out = Command::new(cmd).args(args).output().ok()?;
    if !out.status.success() {
        return None;
    }
    let s = String::from_utf8_lossy(&out.stdout).trim().to_string();
    if s.is_empty() { None } else { Some(s) }
}

/// Run a command and return trimmed stdout, or stderr if stdout is empty.
#[cfg(all(
    feature = "detect",
    any(
        target_os = "linux",
        target_os = "freebsd",
        target_os = "openbsd",
        target_os = "netbsd"
    )
))]
pub(crate) fn cmd_output_allow_stderr(cmd: &str, args: &[&str]) -> Option<String> {
    use std::process::Command;
    let out = Command::new(cmd).args(args).output().ok()?;
    if !out.status.success() {
        return None;
    }
    let stdout = String::from_utf8_lossy(&out.stdout).trim().to_string();
    if !stdout.is_empty() {
        return Some(stdout);
    }
    let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
    if stderr.is_empty() {
        None
    } else {
        Some(stderr)
    }
}

/// Extract a `<string>...</string>` value immediately following `<key>{key}</key>` in an XML plist.
#[allow(dead_code)]
pub fn extract_plist_xml_string(xml: &str, key: &str) -> Option<String> {
    let needle = format!("<key>{key}</key>");
    let idx = xml.find(&needle)?;
    let rest = xml[idx + needle.len()..].trim_start();
    let after_open = rest.strip_prefix("<string>")?;
    let end = after_open.find("</string>")?;
    let raw = after_open[..end].trim();
    if raw.is_empty() {
        return None;
    }
    Some(unescape_xml_entities(raw))
}

#[allow(dead_code)]
pub fn unescape_xml_entities(s: &str) -> String {
    if !s.contains('&') {
        return s.to_string();
    }
    s.replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
        .replace("&amp;", "&")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extract_plist_xml_string_finds_key() {
        let plist = r#"<?xml version="1.0" encoding="UTF-8"?>
<plist version="1.0">
<dict>
    <key>CFBundleName</key>
    <string>Google Chrome &amp; Canary</string>
    <key>CFBundleShortVersionString</key>
    <string>131.0.6778.86</string>
</dict>
</plist>"#;
        assert_eq!(
            extract_plist_xml_string(plist, "CFBundleShortVersionString").as_deref(),
            Some("131.0.6778.86")
        );
        assert_eq!(
            extract_plist_xml_string(plist, "CFBundleName").as_deref(),
            Some("Google Chrome & Canary")
        );
        assert_eq!(unescape_xml_entities("&amp;lt;"), "&lt;");
        assert!(extract_plist_xml_string(plist, "MissingKey").is_none());
    }
}
