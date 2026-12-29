//! Installed browser and default-browser detection.

mod dedupe;
#[cfg(any(
    target_os = "linux",
    target_os = "freebsd",
    target_os = "openbsd",
    target_os = "netbsd",
    test
))]
mod linux;
#[cfg(any(target_os = "macos", test))]
mod macos;
#[cfg(any(target_os = "windows", test))]
mod windows;

use crate::types::{BrowserInfo, BrowserKind};

/// Detect installed browsers on the current OS.
///
/// This function never errors: it returns an empty list when nothing is detected.
#[must_use]
pub fn detect_browsers() -> Vec<BrowserInfo> {
    let mut out: Vec<BrowserInfo> = Vec::new();

    #[cfg(target_os = "windows")]
    {
        out.extend(windows::detect_browsers());
    }

    #[cfg(target_os = "macos")]
    {
        out.extend(macos::detect_browsers());
    }

    #[cfg(any(
        target_os = "linux",
        target_os = "freebsd",
        target_os = "openbsd",
        target_os = "netbsd"
    ))]
    {
        out.extend(linux::detect_browsers());
    }

    if let Some(default_kind) = detect_default_browser() {
        for browser in &mut out {
            if browser.kind == default_kind {
                browser.is_default = true;
            }
        }
    }

    dedupe::dedupe_browsers(out)
}

/// Detect the user's OS default web browser (best-effort).
#[must_use]
pub fn detect_default_browser() -> Option<BrowserKind> {
    #[cfg(target_os = "windows")]
    return windows::detect_default_browser();

    #[cfg(target_os = "macos")]
    return macos::detect_default_browser();

    #[cfg(any(
        target_os = "linux",
        target_os = "freebsd",
        target_os = "openbsd",
        target_os = "netbsd"
    ))]
    return linux::detect_default_browser();

    #[allow(unreachable_code)]
    None
}
