//! Curated realistic desktop & mobile User-Agent presets and zero-dep rotation.

use std::collections::hash_map::RandomState;
use std::fmt;
use std::hash::{BuildHasher, Hasher};
use std::str::FromStr;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::error::AgentError;
#[cfg(feature = "client-hints")]
use crate::generate::client_hints::ClientHints;
use crate::generate::ua::{default_version, format_user_agent};
use crate::types::{Arch, BrowserInfo, BrowserKind, DeviceClass, GeneratedUa, OsFamily, PlatformInfo, UaFormat};

/// Curated realistic browser/platform presets for headless, CI, or cross-platform generation.
#[non_exhaustive]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Preset {
    /// Chrome on Windows 11 x64.
    ChromeWindows,
    /// Chrome on macOS Apple Silicon.
    ChromeMacOS,
    /// Chrome on Linux `x86_64`.
    ChromeLinux,
    /// Chrome on Android mobile.
    ChromeAndroid,
    /// Microsoft Edge on Windows 11 x64.
    EdgeWindows,
    /// Microsoft Edge on macOS.
    EdgeMacOS,
    /// Firefox on Windows x64.
    FirefoxWindows,
    /// Firefox on macOS.
    FirefoxMacOS,
    /// Firefox on Linux `x86_64`.
    FirefoxLinux,
    /// Firefox on Android mobile.
    FirefoxAndroid,
    /// Safari on macOS.
    SafariMacOS,
    /// Safari on iOS iPhone.
    SafariIos,
    /// Opera on Windows x64.
    OperaWindows,
}

impl Preset {
    /// All built-in presets.
    #[must_use]
    pub const fn all() -> &'static [Self] {
        &[
            Self::ChromeWindows,
            Self::ChromeMacOS,
            Self::ChromeLinux,
            Self::ChromeAndroid,
            Self::EdgeWindows,
            Self::EdgeMacOS,
            Self::FirefoxWindows,
            Self::FirefoxMacOS,
            Self::FirefoxLinux,
            Self::FirefoxAndroid,
            Self::SafariMacOS,
            Self::SafariIos,
            Self::OperaWindows,
        ]
    }

    /// All desktop presets.
    #[must_use]
    pub const fn desktop() -> &'static [Self] {
        &[
            Self::ChromeWindows,
            Self::ChromeMacOS,
            Self::ChromeLinux,
            Self::EdgeWindows,
            Self::EdgeMacOS,
            Self::FirefoxWindows,
            Self::FirefoxMacOS,
            Self::FirefoxLinux,
            Self::SafariMacOS,
            Self::OperaWindows,
        ]
    }

    /// All mobile presets.
    #[must_use]
    pub const fn mobile() -> &'static [Self] {
        &[Self::ChromeAndroid, Self::FirefoxAndroid, Self::SafariIos]
    }

    /// Presets matching `os` (falls back to Linux/Windows desktop presets for `Unknown`).
    #[must_use]
    pub const fn for_os(os: OsFamily) -> &'static [Self] {
        match os {
            OsFamily::Windows => &[Self::EdgeWindows, Self::ChromeWindows, Self::FirefoxWindows, Self::OperaWindows],
            OsFamily::MacOS => &[Self::ChromeMacOS, Self::SafariMacOS, Self::FirefoxMacOS, Self::EdgeMacOS],
            OsFamily::Linux | OsFamily::FreeBsd | OsFamily::OpenBsd | OsFamily::NetBsd => {
                &[Self::ChromeLinux, Self::FirefoxLinux]
            }
            OsFamily::Android => &[Self::ChromeAndroid, Self::FirefoxAndroid],
            OsFamily::Ios => &[Self::SafariIos],
            OsFamily::Unknown => &[Self::ChromeLinux, Self::ChromeWindows, Self::FirefoxLinux],
        }
    }

    /// Parse a kebab-case or lowercase preset name (e.g., `"chrome-macos"`).
    #[must_use]
    pub fn from_name(name: &str) -> Option<Self> {
        let norm = name.trim().to_ascii_lowercase();
        Self::all().iter().copied().find(|p| p.name() == norm)
    }

    /// Canonical kebab-case name of this preset.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::ChromeWindows => "chrome-windows",
            Self::ChromeMacOS => "chrome-macos",
            Self::ChromeLinux => "chrome-linux",
            Self::ChromeAndroid => "chrome-android",
            Self::EdgeWindows => "edge-windows",
            Self::EdgeMacOS => "edge-macos",
            Self::FirefoxWindows => "firefox-windows",
            Self::FirefoxMacOS => "firefox-macos",
            Self::FirefoxLinux => "firefox-linux",
            Self::FirefoxAndroid => "firefox-android",
            Self::SafariMacOS => "safari-macos",
            Self::SafariIos => "safari-ios",
            Self::OperaWindows => "opera-windows",
        }
    }

    /// Generate a [`GeneratedUa`] using `UaFormat::Reduced`.
    #[must_use]
    pub fn build(self) -> GeneratedUa {
        self.build_with_format(UaFormat::Reduced)
    }

    /// Generate a [`GeneratedUa`] using the specified [`UaFormat`].
    #[must_use]
    pub fn build_with_format(self, format: UaFormat) -> GeneratedUa {
        let (kind, pretty_name, platform) = self.spec();
        let version = default_version(kind);
        let user_agent = format_user_agent(&platform, kind, version, format);
        #[cfg(feature = "client-hints")]
        let client_hints = ClientHints::from_browser(&platform, kind, version);

        let mut browser = BrowserInfo::new(kind, pretty_name);
        browser.version = Some(version.to_string());

        GeneratedUa {
            user_agent,
            browser,
            platform,
            version,
            format,
            #[cfg(feature = "client-hints")]
            client_hints,
        }
    }

    /// Convenience helper returning only the `User-Agent` string.
    #[must_use]
    pub fn user_agent(self) -> String {
        self.build().user_agent
    }

    /// Return the [`BrowserKind`] used by this preset without allocating.
    #[must_use]
    pub const fn browser_kind(self) -> BrowserKind {
        match self {
            Self::ChromeWindows
            | Self::ChromeMacOS
            | Self::ChromeLinux
            | Self::ChromeAndroid => BrowserKind::Chrome,
            Self::EdgeWindows | Self::EdgeMacOS => BrowserKind::Edge,
            Self::FirefoxWindows
            | Self::FirefoxMacOS
            | Self::FirefoxLinux
            | Self::FirefoxAndroid => BrowserKind::Firefox,
            Self::SafariMacOS | Self::SafariIos => BrowserKind::Safari,
            Self::OperaWindows => BrowserKind::Opera,
        }
    }

    /// Return the [`OsFamily`] targeted by this preset without allocating.
    #[must_use]
    pub const fn os(self) -> OsFamily {
        match self {
            Self::ChromeWindows | Self::EdgeWindows | Self::FirefoxWindows | Self::OperaWindows => {
                OsFamily::Windows
            }
            Self::ChromeMacOS | Self::EdgeMacOS | Self::FirefoxMacOS | Self::SafariMacOS => {
                OsFamily::MacOS
            }
            Self::ChromeLinux | Self::FirefoxLinux => OsFamily::Linux,
            Self::ChromeAndroid | Self::FirefoxAndroid => OsFamily::Android,
            Self::SafariIos => OsFamily::Ios,
        }
    }

    fn spec(self) -> (BrowserKind, &'static str, PlatformInfo) {
        let mut win = PlatformInfo::new(OsFamily::Windows, Arch::X86_64);
        win.os_version = Some("10.0.22631".to_string());

        let mut mac = PlatformInfo::new(OsFamily::MacOS, Arch::Aarch64);
        mac.os_version = Some("15.1.0".to_string());

        let linux = PlatformInfo::new(OsFamily::Linux, Arch::X86_64);

        let mut android = PlatformInfo::new(OsFamily::Android, Arch::Aarch64);
        android.os_version = Some("14".to_string());
        android.model = Some("Pixel 8".to_string());
        android.device = DeviceClass::Mobile;

        let mut ios = PlatformInfo::new(OsFamily::Ios, Arch::Aarch64);
        ios.os_version = Some("18.1".to_string());
        ios.device = DeviceClass::Mobile;

        match self {
            Self::ChromeWindows => (BrowserKind::Chrome, "Google Chrome", win),
            Self::ChromeMacOS => (BrowserKind::Chrome, "Google Chrome", mac),
            Self::ChromeLinux => (BrowserKind::Chrome, "Google Chrome", linux),
            Self::ChromeAndroid => (BrowserKind::Chrome, "Google Chrome", android),
            Self::EdgeWindows => (BrowserKind::Edge, "Microsoft Edge", win),
            Self::EdgeMacOS => (BrowserKind::Edge, "Microsoft Edge", mac),
            Self::FirefoxWindows => (BrowserKind::Firefox, "Mozilla Firefox", win),
            Self::FirefoxMacOS => (BrowserKind::Firefox, "Mozilla Firefox", mac),
            Self::FirefoxLinux => (BrowserKind::Firefox, "Mozilla Firefox", linux),
            Self::FirefoxAndroid => (BrowserKind::Firefox, "Mozilla Firefox", android),
            Self::SafariMacOS => (BrowserKind::Safari, "Safari", mac),
            Self::SafariIos => (BrowserKind::Safari, "Safari", ios),
            Self::OperaWindows => (BrowserKind::Opera, "Opera", win),
        }
    }
}

impl fmt::Display for Preset {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

impl FromStr for Preset {
    type Err = AgentError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::from_name(s).ok_or_else(|| AgentError::InvalidInput(format!("unknown preset: {s}")))
    }
}

/// Lightweight zero-dependency preset rotator backed by `xorshift64*`.
#[derive(Debug, Clone)]
pub struct PresetRotator {
    presets: Vec<Preset>,
    state: u64,
}

impl PresetRotator {
    /// Create a new [`PresetRotator`] with an entropy-derived seed.
    #[must_use]
    pub fn new(presets: Vec<Preset>) -> Self {
        Self::with_seed(presets, default_seed())
    }

    /// Create a deterministic [`PresetRotator`] with an explicit `seed`.
    #[must_use]
    pub const fn with_seed(presets: Vec<Preset>, seed: u64) -> Self {
        let state = if seed == 0 {
            0x9E37_79B9_7F4A_7C15
        } else {
            seed
        };
        Self { presets, state }
    }

    /// Select the next [`Preset`]. Returns `None` if the preset list is empty.
    pub fn next_preset(&mut self) -> Option<Preset> {
        if self.presets.is_empty() {
            return None;
        }
        let len = self.presets.len() as u64;
        let idx = usize::try_from(self.next_u64() % len).unwrap_or(0);
        Some(self.presets[idx])
    }

    /// Select the next [`Preset`] and build its [`GeneratedUa`].
    pub fn next_ua(&mut self) -> Option<GeneratedUa> {
        self.next_preset().map(Preset::build)
    }

    const fn next_u64(&mut self) -> u64 {
        let mut x = self.state;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.state = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }
}

impl Iterator for PresetRotator {
    type Item = Preset;

    fn next(&mut self) -> Option<Self::Item> {
        self.next_preset()
    }
}

fn default_seed() -> u64 {
    static COUNTER: AtomicU64 = AtomicU64::new(1);
    let mut hasher = RandomState::new().build_hasher();
    if let Ok(d) = SystemTime::now().duration_since(UNIX_EPOCH) {
        hasher.write_u64(d.as_secs());
        hasher.write_u32(d.subsec_nanos());
    }
    hasher.write_u64(COUNTER.fetch_add(1, Ordering::Relaxed));
    hasher.finish()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preset_names_roundtrip() {
        for &p in Preset::all() {
            assert_eq!(Preset::from_name(p.name()), Some(p));
            assert!(p.user_agent().starts_with("Mozilla/5.0"));
        }
    }

    #[test]
    fn rotator_is_deterministic_with_fixed_seed() {
        let mut r1 = PresetRotator::with_seed(Preset::desktop().to_vec(), 42);
        let mut r2 = PresetRotator::with_seed(Preset::desktop().to_vec(), 42);
        for _ in 0..10 {
            assert_eq!(r1.next_preset(), r2.next_preset());
        }
        let mut empty = PresetRotator::with_seed(Vec::new(), 42);
        assert!(empty.next_preset().is_none());
    }
}
