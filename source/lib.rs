//! `ua` — User-Agent generation and browser detection utilities.
//!
//! This crate helps you build *realistic* `User-Agent` strings by detecting installed browsers
//! and (when possible) using the detected browser version. It has **zero external dependencies**
//! (built purely on the Rust standard library and direct OS interfaces) and is designed for HTTP
//! clients, automation tools, and apps that need browser-like headers.
//!
//! ## Main API
//! Most users only need:
//! - [`build_user_agent`] to generate a UA string.
//! - [`UaStrictness`] to choose between strict vs resilient behavior.
//!
//! If you want more control, you can use:
//! - [`platform_info`] to inspect the platform token inputs.
//! - [`detect_browsers`] to list installed browsers.
//! - [`choose_best_browser`] to override selection logic.
//!
//! ## What it does
//! - Detects platform information: OS family and CPU architecture.
//! - Detects installed browsers (best-effort, OS-specific):
//!   - Windows: checks common install paths and reads `.exe` file version metadata.
//!   - macOS: checks `/Applications/*.app` and reads `Info.plist` version metadata.
//!   - Linux: checks `PATH` binaries and optionally inspects Flatpak/Snap installs.
//! - Generates browser-like User-Agent strings for:
//!   - Chromium family: Chrome / Edge / Chromium / Brave / Opera
//!   - Firefox
//!   - Safari (best-effort only)
//!
//! ## Strictness
//! The [`UaStrictness`] mode controls how strict UA generation is:
//! - [`UaStrictness::Real`]:
//!   - Requires a detected browser **and** a parseable version.
//!   - Supported for Chromium-family and Firefox.
//!   - Safari is **not** supported in `Real` mode because Safari’s WebKit token mapping is not
//!     reliably derivable from the installed version alone.
//! - [`UaStrictness::BestEffort`]:
//!   - Produces a reasonable UA even when version detection is incomplete.
//!   - Recommended when you need resilience across varied machines.
//!
//! ## Non-goals
//! - This crate does not attempt full browser fingerprint emulation.
//!   For more browser-like behavior, also consider sending UA-CH and Sec-Fetch headers.
//!
//! ## Example
//! ```rust
//! use ua::{build_user_agent, UaStrictness};
//! # fn main() -> Result<(), ua::AgentError> {
//! let ua = build_user_agent(UaStrictness::BestEffort)?;
//! println!("{ua}");
//! # Ok(())
//! # }
//! ```
//!
//! ## Notes on privacy and ethics
//! Browser-like headers can be used to reduce false blocks in legitimate automation,
//! but also can be used for deceptive fingerprinting. Use responsibly and comply
//! with applicable terms and policies.
use std::error::Error;
use std::fmt;
#[cfg(any(target_os = "macos", target_os = "windows"))]
use std::path::Path;
#[cfg(target_os = "windows")]
use std::path::PathBuf;

/// Errors returned by platform/browser detection and UA generation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AgentError {
    /// The current OS is not recognized/supported by this crate.
    UnknownOs,

    /// The current CPU architecture is not recognized/supported.
    ///
    /// This crate intentionally errors on unknown architectures to avoid generating misleading
    /// UA strings.
    UnknownArch(String),

    /// No supported browsers were detected on this machine.
    ///
    /// In [`UaStrictness::BestEffort`], you may decide to treat this as a signal to fall back
    /// to a fixed UA of your choice. This crate currently returns an error to force callers
    /// to make an explicit decision.
    NoBrowsersDetected,

    /// A browser was detected, but its version could not be determined reliably.
    ///
    /// This is only fatal in [`UaStrictness::Real`].
    UnknownBrowserVersion(String),

    /// Safari UA generation in `Real` mode is not supported.
    ///
    /// Safari’s UA includes a WebKit token that is not trivially derivable from the installed
    /// Safari version alone without an additional mapping table, so this crate avoids
    /// claiming "real Safari UA" in strict mode.
    RealSafariNotSupported,
}

impl fmt::Display for AgentError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnknownOs => f.write_str("unsupported or unknown operating system"),
            Self::UnknownArch(arch) => write!(f, "unsupported or unknown CPU architecture: {arch}"),
            Self::NoBrowsersDetected => f.write_str("no supported browsers detected"),
            Self::UnknownBrowserVersion(browser) => {
                write!(f, "could not determine a reliable browser version for {browser}")
            }
            Self::RealSafariNotSupported => {
                f.write_str("real Safari UA is not supported (WebKit token mapping not implemented)")
            }
        }
    }
}

impl Error for AgentError {}

/// High-level OS family used for UA platform tokens.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OsFamily {
    /// Microsoft Windows.
    Windows,
    /// Apple macOS.
    MacOS,
    /// Linux distributions.
    Linux,
    /// Unknown/unsupported OS.
    Unknown,
}

/// Browser families supported for UA generation.
///
/// Note: Some "Chromium family" browsers share the same UA structure; we still track
/// them separately to preserve preference ordering and future extensibility.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BrowserKind {
    /// Google Chrome (Chromium family).
    Chrome,
    /// Microsoft Edge (Chromium family).
    Edge,
    /// Mozilla Firefox.
    Firefox,
    /// Apple Safari.
    Safari,
    /// Brave (Chromium family).
    Brave,
    /// Opera (Chromium family).
    Opera,
    /// Chromium (generic).
    Chromium,
    /// Unknown/unclassified browser.
    Unknown,
}

/// Information about a detected browser installation.
///
/// Detection is best-effort:
/// - `path` may be missing (e.g., for some containerized/packaged installs).
/// - `version` may be missing if we cannot extract it reliably.
#[derive(Debug, Clone)]
pub struct BrowserInfo {
    /// Human-friendly browser name (e.g., "Google Chrome").
    pub name: String,
    /// Normalized browser family classification.
    pub kind: BrowserKind,
    /// Path or identifier for the installation (e.g., file path, `flatpak:<id>`, `snap:<name>`).
    pub path: Option<String>,
    /// Detected version string (best-effort). Typically includes dot-separated segments.
    pub version: Option<String>,
}

/// Platform information used to build the UA platform token.
///
/// This is a best-effort view of the machine and is intentionally conservative
/// (e.g., Windows OS version is typically omitted because most UAs use `Windows NT 10.0`
/// for both Windows 10 and 11).
#[derive(Debug, Clone)]
pub struct PlatformInfo {
    /// CPU architecture used for UA token formatting.
    pub arch: Arch,
    /// OS family.
    pub os: OsFamily,
    /// OS version string (best-effort). Format depends on OS.
    pub os_version: Option<String>,
}

/// CPU architecture classification for UA platform tokens.
///
/// The variants are intentionally limited to common UA-relevant architectures.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Arch {
    /// 32-bit x86.
    X86,
    /// 32-bit ARM (v7).
    Armv7,
    /// 64-bit x86.
    X86_64,
    /// 64-bit ARM.
    Aarch64,
    /// Other/unknown architecture (typically treated as unsupported).
    Other,
}

/// Parsed "version-like" representation extracted from browser version strings.
///
/// Many browser versions are not strict semver; this type is a pragmatic parser
/// that can represent common `A.B`, `A.B.C`, or `A.B.C.D` formats.
#[derive(Debug, Clone)]
pub struct SemVerish {
    /// Major version.
    pub major: u32,
    /// Minor version.
    pub minor: u32,
    /// Patch version.
    pub patch: u32,
    /// Optional fourth segment used by Chromium family (`build`).
    pub build: Option<u32>,
}

/// Controls how strictly the generated UA must match a detected browser installation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UaStrictness {
    /// Generate a UA derived from a detected installed browser version.
    ///
    /// - Requires browser detection and a parseable version.
    /// - Supported for Chromium-family and Firefox.
    /// - Safari is not supported in `Real` mode.
    Real,

    /// Generate a reasonable UA with best-effort detection and safe fallbacks.
    ///
    /// This mode is recommended if you:
    /// - want resilient behavior across machines,
    /// - can tolerate a generic fallback version token when exact extraction fails.
    BestEffort,
}

/// Collect platform information used for UA generation.
///
/// Returns an error if the OS or CPU architecture is unknown/unsupported.
pub fn platform_info() -> Result<PlatformInfo, AgentError> {
    let os = current_os();
    if matches!(os, OsFamily::Unknown) {
        return Err(AgentError::UnknownOs);
    }

    let arch = parse_arch(std::env::consts::ARCH)?;
    Ok(PlatformInfo {
        os,
        os_version: os_version(),
        arch,
    })
}

/// Detect installed browsers on the current OS.
///
/// This function never errors: it returns an empty list when nothing is detected.
///
/// Detection sources (best-effort):
/// - Windows: common install paths + `.exe` version info
/// - macOS: `/Applications/*.app` + `Info.plist` version
/// - Linux: `PATH` binaries + Flatpak/Snap inspection (if available)
pub fn detect_browsers() -> Vec<BrowserInfo> {
    let mut out = Vec::new();

    #[cfg(target_os = "windows")]
    {
        out.extend(windows_detect_browsers());
    }

    #[cfg(target_os = "macos")]
    {
        out.extend(macos_detect_browsers());
    }

    #[cfg(target_os = "linux")]
    {
        out.extend(linux_detect_browsers());
    }

    dedupe_browsers(out)
}

/// Build a `User-Agent` string using installed browser detection and the requested strictness.
///
/// Behavior:
/// - Chooses a preferred browser based on OS-specific preference ordering.
/// - In [`UaStrictness::Real`], attempts to select a browser with a parseable version,
///   and errors if it cannot.
/// - In [`UaStrictness::BestEffort`], uses conservative fallback versions when necessary.
///
/// # Errors
/// - [`AgentError::NoBrowsersDetected`] if no browsers were found.
/// - [`AgentError::UnknownBrowserVersion`] in `Real` mode when version extraction fails.
/// - [`AgentError::RealSafariNotSupported`] in `Real` mode if Safari is chosen.
///
/// # Example
/// ```rust
/// use ua::{build_user_agent, UaStrictness};
///
/// let ua = build_user_agent(UaStrictness::BestEffort).unwrap();
/// assert!(ua.starts_with("Mozilla/5.0"));
/// ```
pub fn build_user_agent(strictness: UaStrictness) -> Result<String, AgentError> {
    let plat = platform_info()?;
    let mut browsers = detect_browsers();
    if browsers.is_empty() {
        return Err(AgentError::NoBrowsersDetected);
    }

    // Prefer browsers with parseable versions in Real mode.
    if strictness == UaStrictness::Real {
        browsers.sort_by_key(|b| version_for_sort(b).is_none()); // versions first
    }

    // In Real mode: prefer "real-capable" browsers (skip Safari) when possible, so macOS
    // doesn't fail just because Safari is installed and preferred.
    let chosen = if strictness == UaStrictness::Real {
        choose_best_browser_real(&plat, &browsers).or_else(|| choose_best_browser(&plat, &browsers))
    } else {
        choose_best_browser(&plat, &browsers)
    }
    .ok_or(AgentError::NoBrowsersDetected)?;

    // Extract/parse version if possible (required for Real mode)
    let parsed = chosen.version.as_deref().and_then(parse_version_like);

    if strictness == UaStrictness::Real && parsed.is_none() {
        return Err(AgentError::UnknownBrowserVersion(chosen.name.clone()));
    }

    let ua = match chosen.kind {
        BrowserKind::Edge => ua_edge(&plat, parsed),
        BrowserKind::Firefox => ua_firefox(&plat, parsed),
        BrowserKind::Safari => {
            if strictness == UaStrictness::Real {
                return Err(AgentError::RealSafariNotSupported);
            }
            ua_safari_best_effort(&plat, parsed)
        }
        BrowserKind::Chrome
        | BrowserKind::Chromium
        | BrowserKind::Brave
        | BrowserKind::Opera
        | BrowserKind::Unknown => ua_chromium_like(&plat, parsed),
    };

    Ok(ua)
}

/// Choose the "best" browser from a detected list, using OS-specific preference ordering.
///
/// This is exposed so callers can:
/// - inspect what browser would be used
/// - override selection behavior
///
/// Note: In [`UaStrictness::Real`], prefer using internal real-selection logic
/// (this function may return Safari on macOS).
pub fn choose_best_browser<'a>(
    plat: &PlatformInfo,
    browsers: &'a [BrowserInfo],
) -> Option<&'a BrowserInfo> {
    let prefs: &[BrowserKind] = match plat.os {
        OsFamily::Windows => &[
            BrowserKind::Edge,
            BrowserKind::Chrome,
            BrowserKind::Brave,
            BrowserKind::Opera,
            BrowserKind::Chromium,
            BrowserKind::Firefox,
            BrowserKind::Safari,
        ],
        OsFamily::MacOS => &[
            // Safari is common on macOS, but may not be "Real UA" capable. Selection logic
            // here is only for preference; strictness is handled later.
            BrowserKind::Safari,
            BrowserKind::Chrome,
            BrowserKind::Brave,
            BrowserKind::Opera,
            BrowserKind::Chromium,
            BrowserKind::Firefox,
            BrowserKind::Edge,
        ],
        OsFamily::Linux => &[
            BrowserKind::Chrome,
            BrowserKind::Chromium,
            BrowserKind::Firefox,
            BrowserKind::Edge,
            BrowserKind::Brave,
            BrowserKind::Opera,
            BrowserKind::Safari,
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
    };

    for kind in prefs {
        if let Some(b) = browsers.iter().find(|b| b.kind == *kind) {
            return Some(b);
        }
    }
    browsers.first()
}

/// In Real mode, prefer browsers whose UA tokens are reliably derivable (skip Safari).
fn choose_best_browser_real<'a>(
    plat: &PlatformInfo,
    browsers: &'a [BrowserInfo],
) -> Option<&'a BrowserInfo> {
    let prefs: &[BrowserKind] = match plat.os {
        OsFamily::Windows => &[
            BrowserKind::Edge,
            BrowserKind::Chrome,
            BrowserKind::Brave,
            BrowserKind::Opera,
            BrowserKind::Chromium,
            BrowserKind::Firefox,
        ],
        OsFamily::MacOS => &[
            BrowserKind::Chrome,
            BrowserKind::Brave,
            BrowserKind::Opera,
            BrowserKind::Chromium,
            BrowserKind::Firefox,
            BrowserKind::Edge,
        ],
        OsFamily::Linux => &[
            BrowserKind::Chrome,
            BrowserKind::Chromium,
            BrowserKind::Firefox,
            BrowserKind::Edge,
            BrowserKind::Brave,
            BrowserKind::Opera,
        ],
        OsFamily::Unknown => &[
            BrowserKind::Chrome,
            BrowserKind::Firefox,
            BrowserKind::Chromium,
            BrowserKind::Edge,
            BrowserKind::Brave,
            BrowserKind::Opera,
        ],
    };

    // Pass 1: preferred kind AND parseable version
    for kind in prefs {
        if let Some(b) = browsers
            .iter()
            .find(|b| b.kind == *kind && version_for_sort(b).is_some())
        {
            return Some(b);
        }
    }

    // Pass 2: preferred kind regardless of version
    for kind in prefs {
        if let Some(b) = browsers.iter().find(|b| b.kind == *kind) {
            return Some(b);
        }
    }

    None
}

/* =========================
UA generation
========================= */

fn ua_chromium_like(plat: &PlatformInfo, v: Option<SemVerish>) -> String {
    // If we have a full version, use it. Otherwise fall back.
    let chrome = v
        .map(format_full_chromium)
        .unwrap_or_else(|| "120.0.0.0".to_string());

    format!(
        "Mozilla/5.0 ({}) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/{} Safari/537.36",
        ua_platform_token_chromium(plat),
        chrome
    )
}

fn ua_edge(plat: &PlatformInfo, v: Option<SemVerish>) -> String {
    // Compute the formatted 4-part version once.
    let ver = v.map(format_full_chromium);

    let chrome = ver.clone().unwrap_or_else(|| "120.0.0.0".to_string());

    // Edge token is typically full version. If unavailable, use Chrome version.
    let edge = ver.unwrap_or_else(|| chrome.clone());

    format!(
        "Mozilla/5.0 ({}) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/{} Safari/537.36 Edg/{}",
        ua_platform_token_chromium(plat),
        chrome,
        edge
    )
}

fn ua_firefox(plat: &PlatformInfo, v: Option<SemVerish>) -> String {
    let ff = v
        .map(|x| format!("{}.{}.{}", x.major, x.minor, x.patch))
        .unwrap_or_else(|| "121.0".to_string());

    format!(
        "Mozilla/5.0 ({}) Gecko/20100101 Firefox/{}",
        ua_platform_token_firefox(plat),
        ff
    )
}

fn ua_safari_best_effort(plat: &PlatformInfo, v: Option<SemVerish>) -> String {
    // Safari UA is tricky to make "real" without WebKit token mapping.
    // Best-effort: use Safari major if available; keep a conservative WebKit token.
    let safari_ver = v
        .map(|x| format!("{}.{}", x.major, x.minor))
        .unwrap_or_else(|| "17.0".to_string());

    // Common WebKit token; not guaranteed to match the installed Safari.
    let webkit = "605.1.15";

    format!(
        "Mozilla/5.0 ({}) AppleWebKit/{} (KHTML, like Gecko) Version/{} Safari/{}",
        ua_platform_token_safari(plat),
        webkit,
        safari_ver,
        webkit
    )
}

fn format_full_chromium(v: SemVerish) -> String {
    // Chromium-family commonly uses 4-part version. If build is missing, keep 0.
    let build = v.build.unwrap_or(0);
    format!("{}.{}.{}.{}", v.major, v.minor, v.patch, build)
}

/* =========================
Platform token generation
========================= */

fn ua_platform_token_chromium(plat: &PlatformInfo) -> String {
    match plat.os {
        OsFamily::Windows => match plat.arch {
            Arch::Aarch64 => "Windows NT 10.0; Win64; ARM64".to_string(),
            Arch::X86_64 => "Windows NT 10.0; Win64; x64".to_string(),
            Arch::X86 => "Windows NT 10.0; Win32".to_string(),
            _ => "Windows NT 10.0".to_string(),
        },
        OsFamily::MacOS => {
            let v = plat
                .os_version
                .clone()
                .unwrap_or_else(|| "10.15.7".to_string());
            // macOS UA token uses underscores.
            // For "real", you might want to reflect Apple Silicon differently; many UAs still show Intel.
            // We avoid claiming Intel/ARM details in the token itself beyond the standard string.
            format!("Macintosh; Mac OS X {}", v.replace('.', "_"))
        }
        OsFamily::Linux => format!("X11; Linux {}", ua_linux_arch_token(plat.arch)),
        OsFamily::Unknown => unreachable!("unknown OS should have errored earlier"),
    }
}

fn ua_platform_token_firefox(plat: &PlatformInfo) -> String {
    match plat.os {
        OsFamily::Windows => match plat.arch {
            Arch::Aarch64 => "Windows NT 10.0; Win64; ARM64".to_string(),
            Arch::X86_64 => "Windows NT 10.0; Win64; x64".to_string(),
            Arch::X86 => "Windows NT 10.0; Win32".to_string(),
            _ => "Windows NT 10.0".to_string(),
        },
        OsFamily::MacOS => {
            let v = plat
                .os_version
                .clone()
                .unwrap_or_else(|| "10.15".to_string());
            format!("Macintosh; Mac OS X {}", v.replace('.', "_"))
        }
        OsFamily::Linux => format!("X11; Linux {}", ua_linux_arch_token(plat.arch)),
        OsFamily::Unknown => unreachable!("unknown OS should have errored earlier"),
    }
}

fn ua_platform_token_safari(plat: &PlatformInfo) -> String {
    match plat.os {
        OsFamily::MacOS => {
            let v = plat
                .os_version
                .clone()
                .unwrap_or_else(|| "10.15.7".to_string());
            format!("Macintosh; Mac OS X {}", v.replace('.', "_"))
        }
        _ => ua_platform_token_chromium(plat),
    }
}

fn ua_linux_arch_token(arch: Arch) -> &'static str {
    match arch {
        Arch::X86_64 => "x86_64",
        Arch::Aarch64 => "aarch64",
        Arch::Armv7 => "armv7l",
        Arch::X86 => "i686",
        Arch::Other => "unknown",
    }
}

/* =========================
OS / arch detection
========================= */

fn current_os() -> OsFamily {
    #[cfg(target_os = "windows")]
    return OsFamily::Windows;

    #[cfg(target_os = "macos")]
    return OsFamily::MacOS;

    #[cfg(target_os = "linux")]
    return OsFamily::Linux;

    #[allow(unreachable_code)]
    OsFamily::Unknown
}

fn parse_arch(arch: &str) -> Result<Arch, AgentError> {
    let a = match arch {
        "x86_64" => Arch::X86_64,
        "aarch64" => Arch::Aarch64,
        "arm" | "armv7" | "armv7l" => Arch::Armv7,
        "x86" | "i686" => Arch::X86,
        other if !other.is_empty() => Arch::Other,
        _ => return Err(AgentError::UnknownArch(arch.to_string())),
    };

    // Enforce policy: error on unknown arch (unless you want to allow Other).
    if a == Arch::Other {
        return Err(AgentError::UnknownArch(arch.to_string()));
    }
    Ok(a)
}

/// Best-effort OS version detection.
fn os_version() -> Option<String> {
    #[cfg(target_os = "windows")]
    {
        // Proper Windows version requires RtlGetVersion or similar.
        // Many UAs still show NT 10.0 for Win10/11; we keep None here.
        return None;
    }

    #[cfg(target_os = "macos")]
    {
        return cmd_output("sw_vers", &["-productVersion"]);
    }

    #[cfg(target_os = "linux")]
    {
        if let Ok(s) = std::fs::read_to_string("/etc/os-release") {
            for line in s.lines() {
                if let Some(v) = line.strip_prefix("VERSION_ID=") {
                    return Some(v.trim_matches('"').to_string());
                }
            }
        }
        return None;
    }

    #[allow(unreachable_code)]
    None
}

/* =========================
Version parsing helpers
========================= */

/// Parse a "version-like" string into [`SemVerish`].
///
/// Browsers often report versions in formats such as:
/// - `Google Chrome 120.0.6099.109`
/// - `Microsoft Edge 120.0.2210.77`
/// - `Mozilla Firefox 121.0`
///
/// This parser searches for the first token containing digits and dots,
/// then extracts:
/// - `major.minor` (required)
/// - `patch` (optional, defaults to 0)
/// - `build` (optional)
///
/// Returns `None` if no version-like token is found.
fn parse_version_like(s: &str) -> Option<SemVerish> {
    // Extract the first digit+dot run that looks like A.B.C or A.B.C.D
    // Examples:
    // - "Google Chrome 120.0.6099.109" => 120.0.6099.109
    // - "Mozilla Firefox 121.0" => 121.0.(0)
    // - "Microsoft Edge 120.0.2210.77" => 120.0.2210.77
    let mut best: Option<SemVerish> = None;

    for token in s.split(|c: char| !(c.is_ascii_digit() || c == '.')) {
        if token.is_empty() || !token.contains('.') {
            continue;
        }
        let parts: Vec<&str> = token.split('.').filter(|p| !p.is_empty()).collect();
        if parts.len() < 2 {
            continue;
        }

        let major: u32 = parts.first()?.parse().ok()?;
        let minor: u32 = parts.get(1)?.parse().ok()?;
        let patch: u32 = parts.get(2).and_then(|x| x.parse().ok()).unwrap_or(0);
        let build: Option<u32> = parts.get(3).and_then(|x| x.parse().ok());

        best = Some(SemVerish {
            major,
            minor,
            patch,
            build,
        });
        break;
    }

    best
}

fn version_for_sort(b: &BrowserInfo) -> Option<SemVerish> {
    b.version.as_deref().and_then(parse_version_like)
}

/* =========================
Command helpers
========================= */

/// Run a command and return its stdout as a trimmed UTF-8 string.
///
/// Returns `None` if:
/// - the command fails to execute
/// - the exit status is non-success
/// - stdout is empty
///
/// This is used for platform/version detection on Unix-like systems.
#[cfg(any(target_os = "macos", target_os = "linux"))]
fn cmd_output(cmd: &str, args: &[&str]) -> Option<String> {
    use std::process::Command;
    let out = Command::new(cmd).args(args).output().ok()?;
    if !out.status.success() {
        return None;
    }
    let s = String::from_utf8_lossy(&out.stdout).trim().to_string();
    if s.is_empty() {
        None
    } else {
        Some(s)
    }
}

/// Run a command and return a trimmed output string from stdout or stderr.
///
/// Some applications (especially on Linux) print `--version` information to stderr.
/// This helper returns:
/// - stdout if present
/// - otherwise stderr if present
///
/// Returns `None` if the command fails or both outputs are empty.
#[cfg(target_os = "linux")]
fn cmd_output_allow_stderr(cmd: &str, args: &[&str]) -> Option<String> {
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
    if !stderr.is_empty() {
        Some(stderr)
    } else {
        None
    }
}

/* =========================
Dedupe
========================= */

/// Remove duplicate detected browser entries.
///
/// On some systems, the same browser may be detected multiple ways:
/// - PATH binary + Flatpak
/// - multiple install paths on Windows
///
/// This function de-duplicates by:
/// - browser kind
/// - detected path
/// - browser name
///
/// Preserves original ordering of the first occurrence.
fn dedupe_browsers(list: Vec<BrowserInfo>) -> Vec<BrowserInfo> {
    use std::collections::HashSet;
    use std::mem::discriminant;

    let mut seen = HashSet::new();
    let mut out = Vec::new();

    for b in list {
        let key = (
            discriminant(&b.kind),
            b.path.clone().unwrap_or_default(),
            b.name.clone(),
        );
        if seen.insert(key) {
            out.push(b);
        }
    }
    out
}

/* =========================
macOS detection
========================= */

/// Detect installed browsers on macOS by checking common `/Applications/*.app` bundles.
///
/// If an application exists, we attempt to extract its version from `Info.plist`.
///
/// ## Notes
/// - This does not scan user-specific application directories.
/// - Some installs may exist outside `/Applications` and will not be detected.
#[cfg(target_os = "macos")]
fn macos_detect_browsers() -> Vec<BrowserInfo> {
    let apps = [
        (BrowserKind::Safari, "Safari", "/Applications/Safari.app"),
        (
            BrowserKind::Chrome,
            "Google Chrome",
            "/Applications/Google Chrome.app",
        ),
        (
            BrowserKind::Edge,
            "Microsoft Edge",
            "/Applications/Microsoft Edge.app",
        ),
        (BrowserKind::Firefox, "Firefox", "/Applications/Firefox.app"),
        (
            BrowserKind::Brave,
            "Brave Browser",
            "/Applications/Brave Browser.app",
        ),
        (BrowserKind::Opera, "Opera", "/Applications/Opera.app"),
        (
            BrowserKind::Chromium,
            "Chromium",
            "/Applications/Chromium.app",
        ),
    ];

    let mut out = Vec::new();
    for (kind, name, app_path) in apps {
        if Path::new(app_path).exists() {
            let version = macos_app_version(app_path);
            out.push(BrowserInfo {
                kind,
                name: name.to_string(),
                version,
                path: Some(app_path.to_string()),
            });
        }
    }
    out
}

/// Extract a macOS application version from its `Info.plist`.
///
/// This function tries two strategies:
/// 1. `plutil -extract CFBundleShortVersionString raw`
/// 2. `/usr/libexec/PlistBuddy -c "Print :CFBundleShortVersionString"`
///
/// Returns `None` if the version cannot be extracted.
///
/// ## Why this matters
/// Chromium-family browsers and Firefox store a version in the app bundle, and using it
/// makes the generated UA much more realistic than a fixed fallback token.
#[cfg(target_os = "macos")]
fn macos_app_version(app_path: &str) -> Option<String> {
    // Prefer plutil extraction from Info.plist
    let plist = format!("{}/Contents/Info.plist", app_path);

    // plutil -extract CFBundleShortVersionString raw -o - <plist>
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

    // fallback: PlistBuddy
    cmd_output(
        "/usr/libexec/PlistBuddy",
        &["-c", "Print :CFBundleShortVersionString", &plist],
    )
}

/* =========================
Linux detection
========================= */

/// Detect installed browsers on Linux.
///
/// Detection sources (best-effort):
/// - Checks for browser binaries in `PATH` (`which`-style lookup).
/// - Reads browser version using `--version`.
/// - Optionally detects Flatpak apps (via `flatpak list`).
/// - Optionally detects Snap installs (via `snap list`).
///
/// ## Notes
/// - Many Linux systems do not have Flatpak or Snap installed.
/// - Some browsers print version info to stderr, so this crate captures both stdout and stderr.
#[cfg(target_os = "linux")]
fn linux_detect_browsers() -> Vec<BrowserInfo> {
    let candidates = [
        (BrowserKind::Chrome, "google-chrome", "Google Chrome"),
        (BrowserKind::Chromium, "chromium", "Chromium"),
        (BrowserKind::Chromium, "chromium-browser", "Chromium"),
        (BrowserKind::Edge, "microsoft-edge", "Microsoft Edge"),
        (BrowserKind::Firefox, "firefox", "Firefox"),
        (BrowserKind::Brave, "brave-browser", "Brave"),
        (BrowserKind::Opera, "opera", "Opera"),
    ];

    let mut out = Vec::new();

    // PATH binaries
    for (kind, bin, name) in candidates {
        if let Some(path) = which(bin) {
            out.push(BrowserInfo {
                kind,
                name: name.to_string(),
                version: linux_browser_version(bin),
                path: Some(path),
            });
        }
    }

    // Flatpak (best-effort)
    out.extend(linux_flatpak_browsers());

    // Snap (best-effort)
    out.extend(linux_snap_browsers());

    out
}

#[cfg(target_os = "linux")]
fn which(bin: &str) -> Option<String> {
    use std::env;

    let path_var = env::var_os("PATH")?;
    for dir in env::split_paths(&path_var) {
        let full = dir.join(bin);
        if full.is_file() {
            return Some(full.to_string_lossy().to_string());
        }
    }
    None
}

/// Attempt to extract a browser version by calling `<browser> --version`.
///
/// Some browsers print version information to stderr, so this uses a helper that
/// accepts either stdout or stderr.
///
/// Returns `None` if the command fails or no version output is found.
#[cfg(target_os = "linux")]
fn linux_browser_version(bin: &str) -> Option<String> {
    cmd_output_allow_stderr(bin, &["--version"])
}

/// Detect browser installations via Flatpak.
///
/// This inspects:
/// `flatpak list --app --columns=application,version`
///
/// If Flatpak is not installed or returns an error, this returns an empty list.
///
/// Browser `path` is reported as `flatpak:<app-id>`.
#[cfg(target_os = "linux")]
fn linux_flatpak_browsers() -> Vec<BrowserInfo> {
    // flatpak list --app --columns=application,version
    let Some(list) = cmd_output(
        "flatpak",
        &["list", "--app", "--columns=application,version"],
    ) else {
        return vec![];
    };

    let known = [
        ("com.google.Chrome", BrowserKind::Chrome, "Google Chrome"),
        ("org.chromium.Chromium", BrowserKind::Chromium, "Chromium"),
        ("com.microsoft.Edge", BrowserKind::Edge, "Microsoft Edge"),
        ("org.mozilla.firefox", BrowserKind::Firefox, "Firefox"),
        ("com.brave.Browser", BrowserKind::Brave, "Brave Browser"),
        ("com.opera.Opera", BrowserKind::Opera, "Opera"),
    ];

    let mut out = Vec::new();
    for line in list.lines() {
        let mut parts = line.split_whitespace();
        let app_id = parts.next().unwrap_or("");
        let ver = parts.next().map(|s| s.to_string());

        for (id, kind, name) in known {
            if app_id == id {
                out.push(BrowserInfo {
                    kind,
                    name: name.to_string(),
                    version: ver.clone(),
                    path: Some(format!("flatpak:{}", id)),
                });
            }
        }
    }
    out
}

/// Detect browser installations via Snap.
///
/// This inspects:
/// `snap list`
///
/// If Snap is not installed or returns an error, this returns an empty list.
///
/// Browser `path` is reported as `snap:<name>`.
#[cfg(target_os = "linux")]
fn linux_snap_browsers() -> Vec<BrowserInfo> {
    // snap list
    let Some(list) = cmd_output("snap", &["list"]) else {
        return vec![];
    };

    // Format: Name Version Rev Tracking Publisher Notes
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
            // Some systems may have these
            "brave" | "brave-browser" => (BrowserKind::Brave, "Brave Browser"),
            _ => continue,
        };

        out.push(BrowserInfo {
            kind,
            name: pretty.to_string(),
            version: Some(version),
            path: Some(format!("snap:{}", name)),
        });
    }
    out
}

/* =========================
Windows detection
========================= */

/// Detect installed browsers on Windows by checking common installation paths.
///
/// This function searches typical locations across:
/// - `ProgramFiles`
/// - `ProgramFiles(x86)`
/// - `LOCALAPPDATA`
///
/// For each browser found, it attempts to read the `.exe` version using
/// [`windows_exe_file_version`] and returns a [`BrowserInfo`] entry.
///
/// ## Notes
/// - This is best-effort detection.
/// - Portable installs or custom install locations may not be found.
/// - If a browser is found but version extraction fails, `version` may be `None`.
#[cfg(target_os = "windows")]
fn windows_detect_browsers() -> Vec<BrowserInfo> {
    let mut out = Vec::new();

    let program_files = std::env::var_os("ProgramFiles").map(PathBuf::from);
    let program_files_x86 = std::env::var_os("ProgramFiles(x86)").map(PathBuf::from);
    let local_appdata = std::env::var_os("LOCALAPPDATA").map(PathBuf::from);

    let mut candidates: Vec<(BrowserKind, &str, Vec<PathBuf>)> = Vec::new();

    let mut chrome_paths = Vec::new();
    if let Some(pf) = &program_files {
        chrome_paths.push(pf.join(r"Google\Chrome\Application\chrome.exe"));
    }
    if let Some(pfx86) = &program_files_x86 {
        chrome_paths.push(pfx86.join(r"Google\Chrome\Application\chrome.exe"));
    }
    if let Some(lad) = &local_appdata {
        chrome_paths.push(lad.join(r"Google\Chrome\Application\chrome.exe"));
    }
    candidates.push((BrowserKind::Chrome, "Google Chrome", chrome_paths));

    let mut edge_paths = Vec::new();
    if let Some(pf) = &program_files {
        edge_paths.push(pf.join(r"Microsoft\Edge\Application\msedge.exe"));
    }
    if let Some(pfx86) = &program_files_x86 {
        edge_paths.push(pfx86.join(r"Microsoft\Edge\Application\msedge.exe"));
    }
    if let Some(lad) = &local_appdata {
        edge_paths.push(lad.join(r"Microsoft\Edge\Application\msedge.exe"));
    }
    candidates.push((BrowserKind::Edge, "Microsoft Edge", edge_paths));

    let mut ff_paths = Vec::new();
    if let Some(pf) = &program_files {
        ff_paths.push(pf.join(r"Mozilla Firefox\firefox.exe"));
    }
    if let Some(pfx86) = &program_files_x86 {
        ff_paths.push(pfx86.join(r"Mozilla Firefox\firefox.exe"));
    }
    candidates.push((BrowserKind::Firefox, "Mozilla Firefox", ff_paths));

    let mut brave_paths = Vec::new();
    if let Some(pf) = &program_files {
        brave_paths.push(pf.join(r"BraveSoftware\Brave-Browser\Application\brave.exe"));
    }
    if let Some(pfx86) = &program_files_x86 {
        brave_paths.push(pfx86.join(r"BraveSoftware\Brave-Browser\Application\brave.exe"));
    }
    if let Some(lad) = &local_appdata {
        brave_paths.push(lad.join(r"BraveSoftware\Brave-Browser\Application\brave.exe"));
    }
    candidates.push((BrowserKind::Brave, "Brave", brave_paths));

    let mut opera_paths = Vec::new();
    if let Some(pf) = &program_files {
        opera_paths.push(pf.join(r"Opera\launcher.exe"));
    }
    if let Some(pfx86) = &program_files_x86 {
        opera_paths.push(pfx86.join(r"Opera\launcher.exe"));
    }
    if let Some(lad) = &local_appdata {
        opera_paths.push(lad.join(r"Programs\Opera\launcher.exe"));
    }
    candidates.push((BrowserKind::Opera, "Opera", opera_paths));

    for (kind, name, paths) in candidates {
        if let Some(exe) = paths.iter().find(|p| p.exists()) {
            let exe_str = exe.to_string_lossy().to_string();
            let version = windows_exe_file_version(exe);
            out.push(BrowserInfo {
                kind,
                name: name.to_string(),
                version,
                path: Some(exe_str),
            });
        }
    }

    out
}

#[cfg(target_os = "windows")]
mod win32_version {
    pub(super) const VS_FFI_SIGNATURE: u32 = 0xFEEF_04BD;

    /// Binary `VS_FIXEDFILEINFO` layout from Microsoft's `verrsrc.h`.
    #[repr(C)]
    #[derive(Clone, Copy)]
    #[allow(dead_code)]
    pub(super) struct VsFixedFileInfo {
        pub dw_signature: u32,
        pub dw_struc_version: u32,
        pub dw_file_version_ms: u32,
        pub dw_file_version_ls: u32,
        pub dw_product_version_ms: u32,
        pub dw_product_version_ls: u32,
        pub dw_file_flags_mask: u32,
        pub dw_file_flags: u32,
        pub dw_file_os: u32,
        pub dw_file_type: u32,
        pub dw_file_subtype: u32,
        pub dw_file_date_ms: u32,
        pub dw_file_date_ls: u32,
    }

    const _: () = assert!(std::mem::size_of::<VsFixedFileInfo>() == 52);

    #[link(name = "version")]
    unsafe extern "system" {
        pub(super) fn GetFileVersionInfoSizeW(
            lptstr_filename: *const u16,
            lpdw_handle: *mut u32,
        ) -> u32;
        pub(super) fn GetFileVersionInfoW(
            lptstr_filename: *const u16,
            dw_handle: u32,
            dw_len: u32,
            lp_data: *mut core::ffi::c_void,
        ) -> i32;
        pub(super) fn VerQueryValueW(
            p_block: *const core::ffi::c_void,
            lp_sub_block: *const u16,
            lplp_buffer: *mut *mut core::ffi::c_void,
            pu_len: *mut u32,
        ) -> i32;
    }
}

/// Format Windows `VS_FIXEDFILEINFO` version fields (`dwFileVersionMS` / `dwFileVersionLS`)
/// into a 4-part `major.minor.patch.build` string.
#[cfg(any(target_os = "windows", test))]
fn format_win32_file_version(ms: u32, ls: u32) -> String {
    let major = (ms >> 16) & 0xffff;
    let minor = ms & 0xffff;
    let patch = (ls >> 16) & 0xffff;
    let build = ls & 0xffff;
    format!("{major}.{minor}.{patch}.{build}")
}

/// Read the `FileVersion` metadata from a Windows `.exe` file via `version.dll`.
///
/// This is used to generate *more realistic* User-Agent tokens for Chromium-family browsers
/// (Chrome/Edge/Brave/Opera) and Firefox when installed on Windows.
///
/// ## How it works
/// Windows executables may embed a *version resource* (`VS_VERSION_INFO`) that contains a
/// `VS_FIXEDFILEINFO` structure. This function:
///
/// 1. Calls `GetFileVersionInfoSizeW` to determine how many bytes are needed.
/// 2. Calls `GetFileVersionInfoW` to load the version resource into a buffer.
/// 3. Calls `VerQueryValueW` with the `"\\"` sub-block to obtain a pointer to `VS_FIXEDFILEINFO`.
/// 4. Validates `dwSignature == 0xFEEF04BD` and extracts `dwFileVersionMS` / `dwFileVersionLS`
///    as `major.minor.patch.build`.
///
/// ## Safety
/// Each Win32 FFI call upholds the following invariants:
/// - The path is encoded as UTF-16, checked for interior NULs, and NUL-terminated.
/// - `buf` is sized from `GetFileVersionInfoSizeW` and stays alive for the `VerQueryValueW` query.
/// - The returned pointer is checked to be non-null and `len >= size_of::<VsFixedFileInfo>()`.
/// - `std::ptr::read_unaligned` is used because `buf` is 1-byte aligned (`Vec<u8>`).
///
/// Returns `None` if the file has no version resource, the path contains an interior NUL,
/// or any Win32 query fails.
#[cfg(target_os = "windows")]
fn windows_exe_file_version(path: &Path) -> Option<String> {
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;

    let mut wide: Vec<u16> = Vec::new();
    for unit in OsStr::new(path).encode_wide() {
        if unit == 0 {
            return None;
        }
        wide.push(unit);
    }
    wide.push(0);

    let mut handle: u32 = 0;
    // SAFETY: `wide` is NUL-terminated UTF-16 and `handle` is a valid mutable `u32`.
    let size = unsafe { win32_version::GetFileVersionInfoSizeW(wide.as_ptr(), &mut handle) };
    if size == 0 {
        return None;
    }

    let buf_len = usize::try_from(size).ok()?;
    let mut buf = vec![0u8; buf_len];

    // SAFETY: `wide` is NUL-terminated UTF-16 and `buf` has capacity/length `size` bytes.
    let ok = unsafe {
        win32_version::GetFileVersionInfoW(wide.as_ptr(), 0, size, buf.as_mut_ptr().cast())
    };
    if ok == 0 {
        return None;
    }

    const ROOT_SUBBLOCK: [u16; 2] = [b'\\' as u16, 0];
    let mut lp: *mut core::ffi::c_void = std::ptr::null_mut();
    let mut len: u32 = 0;

    // SAFETY: `buf` contains the loaded version resource and `ROOT_SUBBLOCK` is NUL-terminated.
    let queried = unsafe {
        win32_version::VerQueryValueW(
            buf.as_ptr().cast(),
            ROOT_SUBBLOCK.as_ptr(),
            &mut lp,
            &mut len,
        )
    };
    if queried == 0
        || lp.is_null()
        || (len as usize) < std::mem::size_of::<win32_version::VsFixedFileInfo>()
    {
        return None;
    }

    // SAFETY: `VerQueryValueW` succeeded, `lp` points within `buf` for at least `size_of::<VsFixedFileInfo>()`
    // bytes, and `read_unaligned` handles `Vec<u8>`'s 1-byte alignment.
    let ffi = unsafe { std::ptr::read_unaligned(lp.cast::<win32_version::VsFixedFileInfo>()) };
    if ffi.dw_signature != win32_version::VS_FFI_SIGNATURE {
        return None;
    }

    Some(format_win32_file_version(
        ffi.dw_file_version_ms,
        ffi.dw_file_version_ls,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn agent_error_display_messages() {
        assert_eq!(
            AgentError::UnknownOs.to_string(),
            "unsupported or unknown operating system"
        );
        assert_eq!(
            AgentError::UnknownArch("riscv64".to_string()).to_string(),
            "unsupported or unknown CPU architecture: riscv64"
        );
        assert_eq!(
            AgentError::NoBrowsersDetected.to_string(),
            "no supported browsers detected"
        );
        assert_eq!(
            AgentError::UnknownBrowserVersion("Google Chrome".to_string()).to_string(),
            "could not determine a reliable browser version for Google Chrome"
        );
        assert_eq!(
            AgentError::RealSafariNotSupported.to_string(),
            "real Safari UA is not supported (WebKit token mapping not implemented)"
        );
    }

    #[test]
    fn agent_error_implements_standard_traits() {
        fn assert_error_traits<T: Error + Send + Sync + Clone + PartialEq + Eq + 'static>() {}
        assert_error_traits::<AgentError>();

        let err: Box<dyn Error> = Box::new(AgentError::NoBrowsersDetected);
        assert!(err.source().is_none());
    }

    #[test]
    fn parse_version_like_handles_common_formats() {
        let chrome = parse_version_like("Google Chrome 120.0.6099.109").unwrap();
        assert_eq!(
            (chrome.major, chrome.minor, chrome.patch, chrome.build),
            (120, 0, 6099, Some(109))
        );

        let edge = parse_version_like("Microsoft Edge 120.0.2210.77").unwrap();
        assert_eq!(
            (edge.major, edge.minor, edge.patch, edge.build),
            (120, 0, 2210, Some(77))
        );

        let ff = parse_version_like("Mozilla Firefox 121.0").unwrap();
        assert_eq!((ff.major, ff.minor, ff.patch, ff.build), (121, 0, 0, None));

        assert!(parse_version_like("no version here").is_none());
        assert!(parse_version_like("120").is_none());
    }

    #[test]
    fn win32_file_version_decoding() {
        let ms = 120 << 16;
        let ls = (6099 << 16) | 109;
        assert_eq!(format_win32_file_version(ms, ls), "120.0.6099.109");
        assert_eq!(
            format_win32_file_version(0xFFFF_FFFF, 0xFFFF_FFFF),
            "65535.65535.65535.65535"
        );
    }

    #[test]
    fn ua_generation_windows_linux_macos() {
        let v = parse_version_like("120.0.6099.109");
        let win = PlatformInfo {
            os: OsFamily::Windows,
            arch: Arch::X86_64,
            os_version: None,
        };
        assert_eq!(
            ua_chromium_like(&win, v.clone()),
            "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/120.0.6099.109 Safari/537.36"
        );
        assert_eq!(
            ua_edge(&win, v),
            "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/120.0.6099.109 Safari/537.36 Edg/120.0.6099.109"
        );

        let linux = PlatformInfo {
            os: OsFamily::Linux,
            arch: Arch::Aarch64,
            os_version: Some("24.04".to_string()),
        };
        assert_eq!(
            ua_firefox(&linux, parse_version_like("121.0")),
            "Mozilla/5.0 (X11; Linux aarch64) Gecko/20100101 Firefox/121.0.0"
        );

        let mac = PlatformInfo {
            os: OsFamily::MacOS,
            arch: Arch::Aarch64,
            os_version: Some("14.2.1".to_string()),
        };
        assert_eq!(
            ua_safari_best_effort(&mac, parse_version_like("17.2")),
            "Mozilla/5.0 (Macintosh; Mac OS X 14_2_1) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/17.2 Safari/605.1.15"
        );
    }

    #[test]
    fn choose_best_browser_respects_os_preferences_and_real_mode() {
        let browsers = vec![
            BrowserInfo {
                name: "Safari".to_string(),
                kind: BrowserKind::Safari,
                path: Some("/Applications/Safari.app".to_string()),
                version: Some("17.2".to_string()),
            },
            BrowserInfo {
                name: "Google Chrome".to_string(),
                kind: BrowserKind::Chrome,
                path: Some("/Applications/Google Chrome.app".to_string()),
                version: Some("120.0.6099.109".to_string()),
            },
            BrowserInfo {
                name: "Microsoft Edge".to_string(),
                kind: BrowserKind::Edge,
                path: Some("msedge.exe".to_string()),
                version: Some("120.0.2210.77".to_string()),
            },
        ];

        let mac = PlatformInfo {
            os: OsFamily::MacOS,
            arch: Arch::Aarch64,
            os_version: None,
        };
        assert_eq!(
            choose_best_browser(&mac, &browsers).map(|b| b.kind),
            Some(BrowserKind::Safari)
        );
        assert_eq!(
            choose_best_browser_real(&mac, &browsers).map(|b| b.kind),
            Some(BrowserKind::Chrome)
        );

        let win = PlatformInfo {
            os: OsFamily::Windows,
            arch: Arch::X86_64,
            os_version: None,
        };
        assert_eq!(
            choose_best_browser(&win, &browsers).map(|b| b.kind),
            Some(BrowserKind::Edge)
        );
    }

    #[test]
    fn dedupe_browsers_preserves_order_and_removes_duplicates() {
        let input = vec![
            BrowserInfo {
                name: "Google Chrome".to_string(),
                kind: BrowserKind::Chrome,
                path: Some("/usr/bin/google-chrome".to_string()),
                version: Some("120.0.0.0".to_string()),
            },
            BrowserInfo {
                name: "Google Chrome".to_string(),
                kind: BrowserKind::Chrome,
                path: Some("/usr/bin/google-chrome".to_string()),
                version: Some("120.0.0.0".to_string()),
            },
            BrowserInfo {
                name: "Firefox".to_string(),
                kind: BrowserKind::Firefox,
                path: Some("/usr/bin/firefox".to_string()),
                version: Some("121.0".to_string()),
            },
        ];
        let deduped = dedupe_browsers(input);
        assert_eq!(deduped.len(), 2);
        assert_eq!(deduped[0].kind, BrowserKind::Chrome);
        assert_eq!(deduped[1].kind, BrowserKind::Firefox);
    }
}
