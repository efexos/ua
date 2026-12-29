//! Core domain types for OS, CPU architecture, browsers, and generated User-Agents.

use std::fmt;
use std::str::FromStr;

use crate::error::AgentError;
#[cfg(feature = "client-hints")]
use crate::generate::client_hints::{ClientHints, FetchMode};
use crate::version::SemVerish;

/// High-level OS family used for UA platform tokens.
#[non_exhaustive]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum OsFamily {
    /// Microsoft Windows.
    Windows,
    /// Apple macOS.
    MacOS,
    /// Linux distributions.
    Linux,
    /// FreeBSD.
    FreeBsd,
    /// OpenBSD.
    OpenBsd,
    /// NetBSD.
    NetBsd,
    /// Google Android.
    Android,
    /// Apple iOS.
    Ios,
    /// Unknown/unsupported OS.
    Unknown,
}

impl OsFamily {
    /// Returns `true` if the OS is primarily a mobile operating system (`Android` or `Ios`).
    #[must_use]
    pub const fn is_mobile(self) -> bool {
        matches!(self, Self::Android | Self::Ios)
    }
}

impl fmt::Display for OsFamily {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let s = match self {
            Self::Windows => "Windows",
            Self::MacOS => "macOS",
            Self::Linux => "Linux",
            Self::FreeBsd => "FreeBSD",
            Self::OpenBsd => "OpenBSD",
            Self::NetBsd => "NetBSD",
            Self::Android => "Android",
            Self::Ios => "iOS",
            Self::Unknown => "Unknown",
        };
        f.write_str(s)
    }
}

impl FromStr for OsFamily {
    type Err = AgentError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.trim().to_ascii_lowercase().as_str() {
            "windows" | "win" => Ok(Self::Windows),
            "macos" | "mac" | "darwin" => Ok(Self::MacOS),
            "linux" => Ok(Self::Linux),
            "freebsd" => Ok(Self::FreeBsd),
            "openbsd" => Ok(Self::OpenBsd),
            "netbsd" => Ok(Self::NetBsd),
            "android" => Ok(Self::Android),
            "ios" => Ok(Self::Ios),
            other => Err(AgentError::InvalidInput(format!("unknown OS family: {other}"))),
        }
    }
}

/// CPU architecture classification for UA platform tokens.
#[non_exhaustive]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Arch {
    /// 32-bit x86.
    X86,
    /// 32-bit ARM (v7).
    Armv7,
    /// 64-bit x86.
    X86_64,
    /// 64-bit ARM.
    Aarch64,
    /// Other/unknown architecture.
    Other,
}

impl Arch {
    /// Pointer bitness string used in Client Hints (`"64"` or `"32"`).
    #[must_use]
    pub const fn bitness(self) -> &'static str {
        match self {
            Self::X86_64 | Self::Aarch64 => "64",
            Self::X86 | Self::Armv7 | Self::Other => "32",
        }
    }

    /// Architecture token used in `Sec-CH-UA-Arch` (`"x86"`, `"arm"`, or `""`).
    #[must_use]
    pub const fn client_hint_arch(self) -> &'static str {
        match self {
            Self::X86 | Self::X86_64 => "x86",
            Self::Armv7 | Self::Aarch64 => "arm",
            Self::Other => "",
        }
    }
}

impl fmt::Display for Arch {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let s = match self {
            Self::X86 => "x86",
            Self::Armv7 => "armv7",
            Self::X86_64 => "x86_64",
            Self::Aarch64 => "aarch64",
            Self::Other => "other",
        };
        f.write_str(s)
    }
}

/// Form-factor / device classification.
#[non_exhaustive]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DeviceClass {
    /// Desktop or laptop computer.
    Desktop,
    /// Mobile handset.
    Mobile,
    /// Tablet device.
    Tablet,
    /// Automated crawler, bot, or CLI HTTP client.
    Bot,
    /// Unclassified device.
    Unknown,
}

impl fmt::Display for DeviceClass {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let s = match self {
            Self::Desktop => "Desktop",
            Self::Mobile => "Mobile",
            Self::Tablet => "Tablet",
            Self::Bot => "Bot",
            Self::Unknown => "Unknown",
        };
        f.write_str(s)
    }
}

/// Rendering engine family.
#[non_exhaustive]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Engine {
    /// Blink (Chromium family).
    Blink,
    /// Gecko (Firefox family).
    Gecko,
    /// `WebKit` (Safari / Orion / iOS browsers).
    WebKit,
    /// Unknown engine.
    Unknown,
}

impl fmt::Display for Engine {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let s = match self {
            Self::Blink => "Blink",
            Self::Gecko => "Gecko",
            Self::WebKit => "WebKit",
            Self::Unknown => "Unknown",
        };
        f.write_str(s)
    }
}

/// Browser families supported for detection, generation, and parsing.
#[non_exhaustive]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BrowserKind {
    /// Google Chrome (Chromium family).
    Chrome,
    /// Microsoft Edge (Chromium family).
    Edge,
    /// Mozilla Firefox (Gecko family).
    Firefox,
    /// Apple Safari (`WebKit` family).
    Safari,
    /// Brave (Chromium family).
    Brave,
    /// Opera (Chromium family).
    Opera,
    /// Chromium (generic).
    Chromium,
    /// Vivaldi (Chromium family).
    Vivaldi,
    /// Arc (Chromium family).
    Arc,
    /// Zen Browser (Gecko family).
    Zen,
    /// `LibreWolf` (Gecko family).
    LibreWolf,
    /// Waterfox (Gecko family).
    Waterfox,
    /// Orion (`WebKit` family).
    Orion,
    /// Automated bot or CLI client (e.g., Googlebot, curl).
    Bot,
    /// Unknown/unclassified browser.
    Unknown,
}

impl BrowserKind {
    /// Returns `true` for Chromium/Blink-based browsers.
    #[must_use]
    pub const fn is_chromium_family(self) -> bool {
        matches!(
            self,
            Self::Chrome
                | Self::Edge
                | Self::Brave
                | Self::Opera
                | Self::Chromium
                | Self::Vivaldi
                | Self::Arc
        )
    }

    /// Returns `true` for Gecko-based browsers.
    #[must_use]
    pub const fn is_gecko_family(self) -> bool {
        matches!(
            self,
            Self::Firefox | Self::Zen | Self::LibreWolf | Self::Waterfox
        )
    }

    /// Returns `true` for WebKit-based browsers.
    #[must_use]
    pub const fn is_webkit_family(self) -> bool {
        matches!(self, Self::Safari | Self::Orion)
    }

    /// Returns `true` if this browser sends `Sec-CH-UA*` Client Hints in practice.
    #[must_use]
    pub const fn supports_client_hints(self) -> bool {
        self.is_chromium_family()
    }

    /// Returns the primary rendering engine for this browser kind.
    #[must_use]
    pub const fn engine(self) -> Engine {
        if self.is_chromium_family() {
            Engine::Blink
        } else if self.is_gecko_family() {
            Engine::Gecko
        } else if self.is_webkit_family() {
            Engine::WebKit
        } else {
            Engine::Unknown
        }
    }
}

impl fmt::Display for BrowserKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let s = match self {
            Self::Chrome => "Chrome",
            Self::Edge => "Edge",
            Self::Firefox => "Firefox",
            Self::Safari => "Safari",
            Self::Brave => "Brave",
            Self::Opera => "Opera",
            Self::Chromium => "Chromium",
            Self::Vivaldi => "Vivaldi",
            Self::Arc => "Arc",
            Self::Zen => "Zen",
            Self::LibreWolf => "LibreWolf",
            Self::Waterfox => "Waterfox",
            Self::Orion => "Orion",
            Self::Bot => "Bot",
            Self::Unknown => "Unknown",
        };
        f.write_str(s)
    }
}

impl FromStr for BrowserKind {
    type Err = AgentError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.trim().to_ascii_lowercase().as_str() {
            "chrome" | "google-chrome" => Ok(Self::Chrome),
            "edge" | "msedge" => Ok(Self::Edge),
            "firefox" => Ok(Self::Firefox),
            "safari" => Ok(Self::Safari),
            "brave" => Ok(Self::Brave),
            "opera" => Ok(Self::Opera),
            "chromium" => Ok(Self::Chromium),
            "vivaldi" => Ok(Self::Vivaldi),
            "arc" => Ok(Self::Arc),
            "zen" => Ok(Self::Zen),
            "librewolf" => Ok(Self::LibreWolf),
            "waterfox" => Ok(Self::Waterfox),
            "orion" => Ok(Self::Orion),
            "bot" => Ok(Self::Bot),
            other => Err(AgentError::InvalidInput(format!("unknown browser: {other}"))),
        }
    }
}

/// Information about a detected or configured browser installation.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct BrowserInfo {
    /// Human-friendly browser name (e.g., `"Google Chrome"`).
    pub name: String,
    /// Normalized browser family classification.
    pub kind: BrowserKind,
    /// Path or identifier for the installation (e.g., file path, `flatpak:<id>`, `snap:<name>`).
    pub path: Option<String>,
    /// Detected version string (best-effort).
    pub version: Option<String>,
    /// Whether this browser is currently the OS default web browser.
    pub is_default: bool,
}

impl BrowserInfo {
    /// Create a minimal [`BrowserInfo`] with `path = None`, `version = None`, `is_default = false`.
    #[must_use]
    pub fn new(kind: BrowserKind, name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            kind,
            path: None,
            version: None,
            is_default: false,
        }
    }

    /// Parse `self.version` into a [`SemVerish`] if present and valid.
    #[must_use]
    pub fn parsed_version(&self) -> Option<SemVerish> {
        self.version.as_deref().and_then(SemVerish::parse_loose)
    }

    /// Set the browser version string.
    #[must_use]
    pub fn with_version(mut self, version: impl Into<String>) -> Self {
        self.version = Some(version.into());
        self
    }

    /// Set the installation path or identifier.
    #[must_use]
    pub fn with_path(mut self, path: impl Into<String>) -> Self {
        self.path = Some(path.into());
        self
    }

    /// Mark whether this browser is the OS default browser.
    #[must_use]
    pub const fn with_default(mut self, is_default: bool) -> Self {
        self.is_default = is_default;
        self
    }
}

impl fmt::Display for BrowserInfo {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.name)?;
        if let Some(ver) = &self.version {
            write!(f, " {ver}")?;
        }
        if self.is_default {
            f.write_str(" [default]")?;
        }
        Ok(())
    }
}

/// Platform information used to build User-Agent and Client Hint tokens.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct PlatformInfo {
    /// OS family.
    pub os: OsFamily,
    /// CPU architecture.
    pub arch: Arch,
    /// OS version string (best-effort). Format depends on OS.
    pub os_version: Option<String>,
    /// Device form factor.
    pub device: DeviceClass,
    /// Optional device model (used primarily on Android/iOS).
    pub model: Option<String>,
}

impl PlatformInfo {
    /// Construct a [`PlatformInfo`] with sensible device defaults for the given OS.
    #[must_use]
    pub fn new(os: OsFamily, arch: Arch) -> Self {
        let device = if os.is_mobile() {
            DeviceClass::Mobile
        } else if os == OsFamily::Unknown {
            DeviceClass::Unknown
        } else {
            DeviceClass::Desktop
        };
        Self {
            os,
            arch,
            os_version: None,
            device,
            model: None,
        }
    }

    /// Set the OS version string.
    #[must_use]
    pub fn with_os_version(mut self, version: impl Into<String>) -> Self {
        self.os_version = Some(version.into());
        self
    }

    /// Set the device form factor.
    #[must_use]
    pub const fn with_device(mut self, device: DeviceClass) -> Self {
        self.device = device;
        self
    }

    /// Set the device model (primarily for Android/iOS).
    #[must_use]
    pub fn with_model(mut self, model: impl Into<String>) -> Self {
        self.model = Some(model.into());
        self
    }
}

impl fmt::Display for PlatformInfo {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.os)?;
        if let Some(ver) = &self.os_version {
            write!(f, " {ver}")?;
        }
        write!(f, " ({}, {})", self.arch, self.device)
    }
}

/// Controls how strictly the generated UA must match a detected browser installation.
#[non_exhaustive]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum UaStrictness {
    /// Generate a UA derived from a detected installed browser version.
    ///
    /// - Requires browser detection and a parseable version.
    /// - Supported for Chromium-family and Firefox-family browsers.
    /// - Safari is not supported in `Real` mode.
    Real,

    /// Generate a reasonable UA with best-effort detection and safe fallbacks.
    BestEffort,
}

impl fmt::Display for UaStrictness {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Real => f.write_str("real"),
            Self::BestEffort => f.write_str("best-effort"),
        }
    }
}

impl FromStr for UaStrictness {
    type Err = AgentError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.trim().to_ascii_lowercase().as_str() {
            "real" => Ok(Self::Real),
            "best-effort" | "besteffort" => Ok(Self::BestEffort),
            other => Err(AgentError::InvalidInput(format!(
                "unknown strictness: {other}"
            ))),
        }
    }
}

/// Controls whether generated Chromium/Desktop User-Agents use modern reduced tokens or full tokens.
#[non_exhaustive]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum UaFormat {
    /// Modern reduced User-Agent (default in Chrome 110+ / Edge 110+).
    ///
    /// Uses `<major>.0.0.0` and frozen platform tokens (e.g., `Macintosh; Intel Mac OS X 10_15_7`,
    /// `Windows NT 10.0; Win64; x64`, `X11; Linux x86_64`).
    #[default]
    Reduced,

    /// Full unreduced User-Agent with exact detected version and platform details.
    Full,
}

impl fmt::Display for UaFormat {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Reduced => f.write_str("reduced"),
            Self::Full => f.write_str("full"),
        }
    }
}

impl FromStr for UaFormat {
    type Err = AgentError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.trim().to_ascii_lowercase().as_str() {
            "reduced" => Ok(Self::Reduced),
            "full" => Ok(Self::Full),
            other => Err(AgentError::InvalidInput(format!("unknown UA format: {other}"))),
        }
    }
}

/// Complete output produced by [`crate::UserAgentBuilder::build`] or [`crate::Preset::build`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GeneratedUa {
    /// The generated `User-Agent` header value.
    pub user_agent: String,
    /// The browser selected or configured.
    pub browser: BrowserInfo,
    /// The platform used for generation.
    pub platform: PlatformInfo,
    /// The resolved browser version used in the UA.
    pub version: SemVerish,
    /// The UA format used (`Reduced` or `Full`).
    pub format: UaFormat,
    /// Matching `Sec-CH-UA*` Client Hints, when supported by the browser (Chromium family).
    #[cfg(feature = "client-hints")]
    pub client_hints: Option<ClientHints>,
}

impl GeneratedUa {
    /// Returns the `User-Agent` string slice.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.user_agent
    }

    /// Consume `self` and return the underlying `User-Agent` `String`.
    #[must_use]
    pub fn into_string(self) -> String {
        self.user_agent
    }

    /// Returns `User-Agent` plus low-entropy `Sec-CH-UA*` headers (if applicable to this browser).
    #[cfg(feature = "client-hints")]
    #[must_use]
    pub fn headers(&self) -> Vec<(&'static str, String)> {
        let mut out = vec![("User-Agent", self.user_agent.clone())];
        if let Some(ch) = &self.client_hints {
            out.extend(ch.low_entropy_headers());
        }
        out
    }

    /// Returns `User-Agent` plus both low- and high-entropy `Sec-CH-UA*` headers (if applicable).
    #[cfg(feature = "client-hints")]
    #[must_use]
    pub fn high_entropy_headers(&self) -> Vec<(&'static str, String)> {
        let mut out = vec![("User-Agent", self.user_agent.clone())];
        if let Some(ch) = &self.client_hints {
            out.extend(ch.high_entropy_headers());
        }
        out
    }

    /// Returns `User-Agent`, low-entropy Client Hints, and `Sec-Fetch-*` headers for `mode`.
    #[cfg(feature = "client-hints")]
    #[must_use]
    pub fn headers_with_fetch(&self, mode: FetchMode) -> Vec<(&'static str, String)> {
        let mut out = self.headers();
        for (k, v) in ClientHints::sec_fetch_headers(mode) {
            out.push((k, v.to_string()));
        }
        out
    }

    /// Returns `User-Agent`, high-entropy Client Hints, and `Sec-Fetch-*` headers for `mode`.
    #[cfg(feature = "client-hints")]
    #[must_use]
    pub fn high_entropy_headers_with_fetch(&self, mode: FetchMode) -> Vec<(&'static str, String)> {
        let mut out = self.high_entropy_headers();
        for (k, v) in ClientHints::sec_fetch_headers(mode) {
            out.push((k, v.to_string()));
        }
        out
    }
}

impl From<GeneratedUa> for String {
    fn from(g: GeneratedUa) -> Self {
        g.user_agent
    }
}

impl fmt::Display for GeneratedUa {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.user_agent)
    }
}

impl AsRef<str> for GeneratedUa {
    fn as_ref(&self) -> &str {
        &self.user_agent
    }
}
