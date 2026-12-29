//! Browser preference ordering and selection logic.

use crate::error::AgentError;
use crate::types::{BrowserInfo, BrowserKind, OsFamily, PlatformInfo, UaStrictness};

/// Default OS-specific browser preference order.
#[must_use]
pub const fn default_preference_order(os: OsFamily) -> &'static [BrowserKind] {
    match os {
        OsFamily::Windows => &[
            BrowserKind::Edge,
            BrowserKind::Chrome,
            BrowserKind::Brave,
            BrowserKind::Opera,
            BrowserKind::Vivaldi,
            BrowserKind::Chromium,
            BrowserKind::Firefox,
            BrowserKind::Zen,
            BrowserKind::LibreWolf,
            BrowserKind::Waterfox,
            BrowserKind::Safari,
        ],
        OsFamily::MacOS => &[
            BrowserKind::Safari,
            BrowserKind::Chrome,
            BrowserKind::Arc,
            BrowserKind::Brave,
            BrowserKind::Edge,
            BrowserKind::Opera,
            BrowserKind::Vivaldi,
            BrowserKind::Chromium,
            BrowserKind::Firefox,
            BrowserKind::Zen,
            BrowserKind::LibreWolf,
            BrowserKind::Waterfox,
            BrowserKind::Orion,
        ],
        OsFamily::Linux | OsFamily::FreeBsd | OsFamily::OpenBsd | OsFamily::NetBsd => &[
            BrowserKind::Chrome,
            BrowserKind::Chromium,
            BrowserKind::Firefox,
            BrowserKind::Edge,
            BrowserKind::Brave,
            BrowserKind::Opera,
            BrowserKind::Vivaldi,
            BrowserKind::LibreWolf,
            BrowserKind::Waterfox,
            BrowserKind::Zen,
        ],
        OsFamily::Android => &[
            BrowserKind::Chrome,
            BrowserKind::Edge,
            BrowserKind::Brave,
            BrowserKind::Firefox,
            BrowserKind::Opera,
        ],
        OsFamily::Ios => &[
            BrowserKind::Safari,
            BrowserKind::Chrome,
            BrowserKind::Edge,
            BrowserKind::Firefox,
        ],
        OsFamily::Unknown => &[
            BrowserKind::Chrome,
            BrowserKind::Firefox,
            BrowserKind::Chromium,
            BrowserKind::Edge,
            BrowserKind::Safari,
            BrowserKind::Brave,
            BrowserKind::Opera,
        ],
    }
}

/// Choose the preferred browser from `browsers` using the default OS preference ordering.
#[must_use]
pub fn choose_best_browser<'a>(
    plat: &PlatformInfo,
    browsers: &'a [BrowserInfo],
) -> Option<&'a BrowserInfo> {
    let prefs = default_preference_order(plat.os);
    for kind in prefs {
        if let Some(b) = browsers.iter().find(|b| b.kind == *kind) {
            return Some(b);
        }
    }
    browsers.first()
}

pub(crate) struct SelectionOptions<'a> {
    pub strictness: UaStrictness,
    pub prefer_default_browser: bool,
    pub preferred: Option<BrowserKind>,
    pub required: Option<BrowserKind>,
    pub custom_order: Option<&'a [BrowserKind]>,
}

const fn is_real_capable(kind: BrowserKind) -> bool {
    !matches!(kind, BrowserKind::Safari | BrowserKind::Orion)
}

fn pick_best_matching<'a>(
    candidates: &[&'a BrowserInfo],
    strictness: UaStrictness,
    prefer_default: bool,
) -> Option<&'a BrowserInfo> {
    if candidates.is_empty() {
        return None;
    }

    if strictness == UaStrictness::Real {
        if prefer_default
            && let Some(&b) = candidates
                .iter()
                .find(|b| b.is_default && is_real_capable(b.kind) && b.parsed_version().is_some())
        {
            return Some(b);
        }
        if let Some(&b) = candidates
            .iter()
            .find(|b| is_real_capable(b.kind) && b.parsed_version().is_some())
        {
            return Some(b);
        }
        if let Some(&b) = candidates.iter().find(|b| is_real_capable(b.kind)) {
            return Some(b);
        }
        return candidates.first().copied();
    }

    if prefer_default && let Some(&b) = candidates.iter().find(|b| b.is_default) {
        return Some(b);
    }
    if let Some(&b) = candidates.iter().find(|b| b.parsed_version().is_some()) {
        return Some(b);
    }
    candidates.first().copied()
}

pub(crate) fn select_browser<'a>(
    plat: &PlatformInfo,
    browsers: &'a [BrowserInfo],
    opts: &SelectionOptions<'_>,
) -> Result<&'a BrowserInfo, AgentError> {
    if browsers.is_empty() {
        return Err(AgentError::NoBrowsersDetected);
    }

    if let Some(req) = opts.required {
        let matching: Vec<&BrowserInfo> = browsers.iter().filter(|b| b.kind == req).collect();
        return pick_best_matching(&matching, opts.strictness, opts.prefer_default_browser)
            .ok_or(AgentError::BrowserNotFound(req));
    }

    if let Some(pref) = opts.preferred {
        let matching: Vec<&BrowserInfo> = browsers.iter().filter(|b| b.kind == pref).collect();
        if let Some(found) =
            pick_best_matching(&matching, opts.strictness, opts.prefer_default_browser)
            && (opts.strictness != UaStrictness::Real
                || (is_real_capable(found.kind) && found.parsed_version().is_some()))
        {
            return Ok(found);
        }
    }

    if opts.prefer_default_browser {
        let defaults: Vec<&BrowserInfo> = browsers.iter().filter(|b| b.is_default).collect();
        if let Some(found) = pick_best_matching(&defaults, opts.strictness, true)
            && (opts.strictness != UaStrictness::Real
                || (is_real_capable(found.kind) && found.parsed_version().is_some()))
        {
            return Ok(found);
        }
    }

    let order = opts
        .custom_order
        .unwrap_or_else(|| default_preference_order(plat.os));

    if opts.strictness == UaStrictness::Real {
        // Pass 1: real-capable + parseable version in preference order
        for kind in order {
            if !is_real_capable(*kind) {
                continue;
            }
            if let Some(b) = browsers
                .iter()
                .find(|b| b.kind == *kind && b.parsed_version().is_some())
            {
                return Ok(b);
            }
        }
        // Pass 2: real-capable regardless of version
        for kind in order {
            if !is_real_capable(*kind) {
                continue;
            }
            if let Some(b) = browsers.iter().find(|b| b.kind == *kind) {
                return Ok(b);
            }
        }
    } else {
        for kind in order {
            if let Some(b) = browsers.iter().find(|b| b.kind == *kind) {
                return Ok(b);
            }
        }
    }

    browsers.first().ok_or(AgentError::NoBrowsersDetected)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::Arch;

    fn sample_browsers() -> Vec<BrowserInfo> {
        vec![
            BrowserInfo {
                name: "Safari".to_string(),
                kind: BrowserKind::Safari,
                path: Some("/Applications/Safari.app".to_string()),
                version: Some("18.1".to_string()),
                is_default: false,
            },
            BrowserInfo {
                name: "Google Chrome".to_string(),
                kind: BrowserKind::Chrome,
                path: Some("/Applications/Google Chrome.app".to_string()),
                version: Some("131.0.6778.86".to_string()),
                is_default: false,
            },
            BrowserInfo {
                name: "Firefox".to_string(),
                kind: BrowserKind::Firefox,
                path: Some("/Applications/Firefox.app".to_string()),
                version: Some("133.0".to_string()),
                is_default: true,
            },
        ]
    }

    #[test]
    fn real_mode_skips_safari_on_macos() {
        let mac = PlatformInfo::new(OsFamily::MacOS, Arch::Aarch64);
        let browsers = sample_browsers();
        let chosen = select_browser(
            &mac,
            &browsers,
            &SelectionOptions {
                strictness: UaStrictness::Real,
                prefer_default_browser: false,
                preferred: None,
                required: None,
                custom_order: None,
            },
        )
        .unwrap();
        assert_eq!(chosen.kind, BrowserKind::Chrome);
    }

    #[test]
    fn default_browser_wins_when_enabled() {
        let mac = PlatformInfo::new(OsFamily::MacOS, Arch::Aarch64);
        let browsers = sample_browsers();
        let chosen = select_browser(
            &mac,
            &browsers,
            &SelectionOptions {
                strictness: UaStrictness::Real,
                prefer_default_browser: true,
                preferred: None,
                required: None,
                custom_order: None,
            },
        )
        .unwrap();
        assert_eq!(chosen.kind, BrowserKind::Firefox);
    }

    #[test]
    fn required_browser_errors_when_absent() {
        let mac = PlatformInfo::new(OsFamily::MacOS, Arch::Aarch64);
        let browsers = sample_browsers();
        let res = select_browser(
            &mac,
            &browsers,
            &SelectionOptions {
                strictness: UaStrictness::BestEffort,
                prefer_default_browser: false,
                preferred: None,
                required: Some(BrowserKind::Edge),
                custom_order: None,
            },
        );
        assert_eq!(res, Err(AgentError::BrowserNotFound(BrowserKind::Edge)));
    }
}
