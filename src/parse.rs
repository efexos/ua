//! Zero-dependency `User-Agent` string parser.

use std::fmt;

use crate::types::{Arch, BrowserKind, DeviceClass, Engine, OsFamily};
use crate::version::SemVerish;

/// Structured fields extracted from a `User-Agent` string.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedUserAgent {
    /// Original input string.
    pub raw: String,
    /// Detected browser family.
    pub browser: BrowserKind,
    /// Parsed browser version, if present.
    pub version: Option<SemVerish>,
    /// Detected rendering engine.
    pub engine: Engine,
    /// Parsed engine version (e.g. `537.36`, `605.1.15`, `20100101`).
    pub engine_version: Option<SemVerish>,
    /// Detected operating system family.
    pub os: OsFamily,
    /// Parsed OS version, if present (normalized to dot-separated).
    pub os_version: Option<String>,
    /// Detected CPU architecture.
    pub arch: Option<Arch>,
    /// Inferred device class.
    pub device: DeviceClass,
    /// Whether this UA matches a modern Chromium reduced User-Agent pattern.
    pub is_reduced: bool,
    /// Whether this UA appears to be an automated bot or CLI client.
    pub is_bot: bool,
}

impl fmt::Display for ParsedUserAgent {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.browser)?;
        if let Some(ver) = self.version {
            write!(f, " {ver}")?;
        }
        if self.os != OsFamily::Unknown {
            write!(f, " on {}", self.os)?;
            if let Some(os_ver) = &self.os_version {
                write!(f, " {os_ver}")?;
            }
        }
        write!(f, " ({}", self.device)?;
        if self.engine != Engine::Unknown {
            write!(f, ", {}", self.engine)?;
        }
        if self.is_reduced {
            f.write_str(", reduced")?;
        }
        f.write_str(")")
    }
}

/// Parse a `User-Agent` header string into a [`ParsedUserAgent`].
#[must_use]
pub fn parse_user_agent(ua: &str) -> ParsedUserAgent {
    let lower = ua.to_ascii_lowercase();
    let is_bot = detect_bot(&lower);

    let (browser, version) = if is_bot {
        (BrowserKind::Bot, extract_bot_version(ua))
    } else {
        detect_browser_and_version(ua)
    };

    let (engine, engine_version) = detect_engine(ua, browser);
    let (os, os_version, arch, device) = detect_platform_and_device(ua, &lower, is_bot);

    let is_reduced = !is_bot
        && browser.is_chromium_family()
        && version.is_some_and(|v| v.minor == 0 && v.patch == 0 && v.build == Some(0))
        && (ua.contains("Windows NT 10.0; Win64; x64")
            || ua.contains("Macintosh; Intel Mac OS X 10_15_7")
            || ua.contains("X11; Linux x86_64")
            || ua.contains("Linux; Android 10; K"));

    ParsedUserAgent {
        raw: ua.to_string(),
        browser,
        version,
        engine,
        engine_version,
        os,
        os_version,
        arch,
        device,
        is_reduced,
        is_bot,
    }
}

fn detect_bot(lower: &str) -> bool {
    const BOT_MARKERS: &[&str] = &[
        "googlebot",
        "bingbot",
        "duckduckbot",
        "baiduspider",
        "yandexbot",
        "gptbot",
        "claudebot",
        "anthropic-ai",
        "curl/",
        "wget/",
        "python-requests/",
        "httpx/",
        "go-http-client/",
        "scrapy/",
        "reqwest/",
        "ureq/",
        "hyper/",
        "aiohttp/",
        "okhttp/",
        "bot/",
        "crawler",
        "spider",
    ];
    BOT_MARKERS.iter().any(|m| lower.contains(m))
}

fn extract_bot_version(ua: &str) -> Option<SemVerish> {
    for tok in ua.split_whitespace() {
        let cleaned = tok.trim_matches(|c| c == '(' || c == ')' || c == ';' || c == ',');
        if cleaned.to_ascii_lowercase().starts_with("mozilla/") {
            continue;
        }
        if let Some((_, ver)) = cleaned.split_once('/')
            && let Some(parsed) = SemVerish::parse_loose(ver)
        {
            return Some(parsed);
        }
    }
    None
}

fn find_token_version(ua: &str, prefix: &str) -> Option<SemVerish> {
    for part in ua.split_whitespace() {
        let cleaned = part.trim_matches(|c| c == '(' || c == ')' || c == ';');
        if let Some(rest) = cleaned.strip_prefix(prefix) {
            return SemVerish::parse_loose(rest);
        }
    }
    None
}

fn detect_browser_and_version(ua: &str) -> (BrowserKind, Option<SemVerish>) {
    let ordered: &[(&str, BrowserKind)] = &[
        ("Edg/", BrowserKind::Edge),
        ("EdgA/", BrowserKind::Edge),
        ("EdgiOS/", BrowserKind::Edge),
        ("OPR/", BrowserKind::Opera),
        ("Opera/", BrowserKind::Opera),
        ("Vivaldi/", BrowserKind::Vivaldi),
        ("Brave/", BrowserKind::Brave),
        ("Firefox/", BrowserKind::Firefox),
        ("FxiOS/", BrowserKind::Firefox),
        ("LibreWolf/", BrowserKind::LibreWolf),
        ("Waterfox/", BrowserKind::Waterfox),
        ("Chromium/", BrowserKind::Chromium),
        ("Chrome/", BrowserKind::Chrome),
        ("CriOS/", BrowserKind::Chrome),
    ];

    for &(prefix, kind) in ordered {
        if let Some(ver) = find_token_version(ua, prefix) {
            return (kind, Some(ver));
        }
    }

    if ua.contains("Safari/") && ua.contains("Version/") {
        return (BrowserKind::Safari, find_token_version(ua, "Version/"));
    }

    (BrowserKind::Unknown, None)
}

fn detect_engine(ua: &str, browser: BrowserKind) -> (Engine, Option<SemVerish>) {
    if ua.contains("CriOS/") || ua.contains("EdgiOS/") || ua.contains("FxiOS/") {
        return (Engine::WebKit, find_token_version(ua, "AppleWebKit/"));
    }
    if let Some(ver) = find_token_version(ua, "Gecko/") {
        return (Engine::Gecko, Some(ver));
    }
    if let Some(ver) = find_token_version(ua, "AppleWebKit/") {
        let engine = if browser.is_chromium_family() {
            Engine::Blink
        } else {
            Engine::WebKit
        };
        return (engine, Some(ver));
    }
    (browser.engine(), None)
}

fn detect_platform_and_device(
    ua: &str,
    lower: &str,
    is_bot: bool,
) -> (OsFamily, Option<String>, Option<Arch>, DeviceClass) {
    let comment = ua
        .find('(')
        .and_then(|start| ua[start + 1..].find(')').map(|end| &ua[start + 1..start + 1 + end]))
        .unwrap_or("");
    let comment_lower = comment.to_ascii_lowercase();

    let arch = if comment_lower.contains("x86_64")
        || comment_lower.contains("win64")
        || comment_lower.contains("x64")
        || comment_lower.contains("amd64")
    {
        Some(Arch::X86_64)
    } else if comment_lower.contains("aarch64") || comment_lower.contains("arm64") {
        Some(Arch::Aarch64)
    } else if comment_lower.contains("armv7") {
        Some(Arch::Armv7)
    } else if comment_lower.contains("win32") || comment_lower.contains("i686") {
        Some(Arch::X86)
    } else {
        None
    };

    let (os, os_version) = if comment.contains("iPhone") || comment.contains("iPad") {
        let ver = extract_ios_version(comment);
        (OsFamily::Ios, ver)
    } else if comment.contains("Android") {
        let ver = extract_after_prefix(comment, "Android ");
        (OsFamily::Android, ver)
    } else if comment.contains("Windows NT") {
        let ver = extract_after_prefix(comment, "Windows NT ");
        (OsFamily::Windows, ver)
    } else if comment.contains("Mac OS X") {
        let ver = extract_after_prefix(comment, "Mac OS X ").map(|v| v.replace('_', "."));
        (OsFamily::MacOS, ver)
    } else if comment.contains("FreeBSD") {
        (OsFamily::FreeBsd, None)
    } else if comment.contains("OpenBSD") {
        (OsFamily::OpenBsd, None)
    } else if comment.contains("NetBSD") {
        (OsFamily::NetBsd, None)
    } else if comment.contains("Linux") {
        (OsFamily::Linux, None)
    } else {
        (OsFamily::Unknown, None)
    };

    let device = if is_bot {
        DeviceClass::Bot
    } else if comment.contains("iPad") || (os == OsFamily::Android && !lower.contains("mobile")) {
        DeviceClass::Tablet
    } else if os.is_mobile() || lower.contains("mobile") {
        DeviceClass::Mobile
    } else if os != OsFamily::Unknown {
        DeviceClass::Desktop
    } else {
        DeviceClass::Unknown
    };

    (os, os_version, arch, device)
}

fn extract_after_prefix(text: &str, prefix: &str) -> Option<String> {
    let idx = text.find(prefix)?;
    let rest = &text[idx + prefix.len()..];
    let token: String = rest
        .chars()
        .take_while(|c| c.is_ascii_digit() || *c == '.' || *c == '_')
        .collect();
    if token.is_empty() { None } else { Some(token) }
}

fn extract_ios_version(comment: &str) -> Option<String> {
    extract_after_prefix(comment, "CPU iPhone OS ")
        .or_else(|| extract_after_prefix(comment, "CPU OS "))
        .map(|v| v.replace('_', "."))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_chrome_reduced_and_full() {
        let reduced = "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36";
        let p = parse_user_agent(reduced);
        assert_eq!(p.browser, BrowserKind::Chrome);
        assert_eq!(p.version, Some(SemVerish::new(131, 0, 0, Some(0))));
        assert_eq!(p.engine, Engine::Blink);
        assert_eq!(p.os, OsFamily::MacOS);
        assert_eq!(p.os_version.as_deref(), Some("10.15.7"));
        assert_eq!(p.device, DeviceClass::Desktop);
        assert!(p.is_reduced);
        assert!(!p.is_bot);
    }

    #[test]
    fn parses_bots_and_mobile() {
        let curl = parse_user_agent("curl/8.7.1");
        assert!(curl.is_bot);
        assert_eq!(curl.browser, BrowserKind::Bot);
        assert_eq!(curl.device, DeviceClass::Bot);
        assert_eq!(curl.version, Some(SemVerish::new(8, 7, 1, None)));

        let ios = parse_user_agent(
            "Mozilla/5.0 (iPhone; CPU iPhone OS 18_1 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/18.1 Mobile/15E148 Safari/604.1",
        );
        assert_eq!(ios.browser, BrowserKind::Safari);
        assert_eq!(ios.os, OsFamily::Ios);
        assert_eq!(ios.os_version.as_deref(), Some("18.1"));
        assert_eq!(ios.device, DeviceClass::Mobile);

        let googlebot =
            parse_user_agent("Mozilla/5.0 (compatible; Googlebot/2.1; +http://www.google.com/bot.html)");
        assert!(googlebot.is_bot);
        assert_eq!(googlebot.version, Some(SemVerish::simple(2, 1)));
        assert_eq!(googlebot.to_string(), "Bot 2.1.0 (Bot)");

        let ios_chrome = parse_user_agent(
            "Mozilla/5.0 (iPhone; CPU iPhone OS 18_1 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) CriOS/131.0.0.0 Mobile/15E148 Safari/604.1",
        );
        assert_eq!(ios_chrome.browser, BrowserKind::Chrome);
        assert_eq!(ios_chrome.engine, Engine::WebKit);
    }
}
