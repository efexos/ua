//! `Sec-CH-UA*` Client Hints and `Sec-Fetch-*` header generation.

use std::fmt;
use std::str::FromStr;

use crate::error::AgentError;
use crate::types::{BrowserKind, OsFamily, PlatformInfo};
use crate::version::SemVerish;

/// Request mode presets for `Sec-Fetch-*` headers.
#[non_exhaustive]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FetchMode {
    /// Top-level document navigation (`Sec-Fetch-Mode: navigate`, `Sec-Fetch-Dest: document`).
    Navigate,
    /// Cross-origin API/CORS request (`Sec-Fetch-Mode: cors`, `Sec-Fetch-Dest: empty`).
    Cors,
    /// No-CORS subresource request (`Sec-Fetch-Mode: no-cors`, `Sec-Fetch-Dest: empty`).
    NoCors,
    /// Same-origin API request (`Sec-Fetch-Mode: same-origin`, `Sec-Fetch-Dest: empty`).
    SameOrigin,
}

impl fmt::Display for FetchMode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let s = match self {
            Self::Navigate => "navigate",
            Self::Cors => "cors",
            Self::NoCors => "no-cors",
            Self::SameOrigin => "same-origin",
        };
        f.write_str(s)
    }
}

impl FromStr for FetchMode {
    type Err = AgentError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.trim().to_ascii_lowercase().as_str() {
            "navigate" => Ok(Self::Navigate),
            "cors" => Ok(Self::Cors),
            "nocors" | "no-cors" => Ok(Self::NoCors),
            "sameorigin" | "same-origin" => Ok(Self::SameOrigin),
            other => Err(AgentError::InvalidInput(format!(
                "unknown fetch mode: {other}"
            ))),
        }
    }
}

/// Consistent `Sec-CH-UA*` Client Hint header values derived from a browser and platform.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClientHints {
    /// Low-entropy `Sec-CH-UA` brand list with GREASE.
    pub sec_ch_ua: String,
    /// Low-entropy `Sec-CH-UA-Mobile` (`"?0"` or `"?1"`).
    pub sec_ch_ua_mobile: &'static str,
    /// Low-entropy `Sec-CH-UA-Platform` (quoted platform name).
    pub sec_ch_ua_platform: &'static str,
    /// High-entropy `Sec-CH-UA-Platform-Version` (quoted).
    pub sec_ch_ua_platform_version: Option<String>,
    /// High-entropy `Sec-CH-UA-Arch` (quoted).
    pub sec_ch_ua_arch: String,
    /// High-entropy `Sec-CH-UA-Bitness` (quoted `"64"` or `"32"`).
    pub sec_ch_ua_bitness: &'static str,
    /// High-entropy `Sec-CH-UA-Model` (quoted).
    pub sec_ch_ua_model: String,
    /// High-entropy `Sec-CH-UA-Full-Version-List`.
    pub sec_ch_ua_full_version_list: String,
}

impl ClientHints {
    /// Build matching [`ClientHints`] for `browser` on `platform` at `version`.
    ///
    /// Returns `None` for browsers that do not send `Sec-CH-UA*` headers (e.g., Firefox, Safari,
    /// or any browser on iOS where `WebKit` is used).
    #[must_use]
    pub fn from_browser(
        platform: &PlatformInfo,
        browser: BrowserKind,
        version: SemVerish,
    ) -> Option<Self> {
        if !browser.supports_client_hints() || platform.os == OsFamily::Ios {
            return None;
        }

        let major = version.major;
        let full_ver = version.format_chromium_full();
        let (grease_brand, grease_ver) = grease_brand(major);

        let brand_name = match browser {
            BrowserKind::Chrome => Some("Google Chrome"),
            BrowserKind::Edge => Some("Microsoft Edge"),
            BrowserKind::Brave => Some("Brave"),
            BrowserKind::Opera => Some("Opera"),
            BrowserKind::Vivaldi => Some("Vivaldi"),
            BrowserKind::Arc => Some("Arc"),
            _ => None,
        };

        let mut low_entries = vec![
            (grease_brand, grease_ver.to_string()),
            ("Chromium", major.to_string()),
        ];
        let mut full_entries = vec![
            (grease_brand, format!("{grease_ver}.0.0.0")),
            ("Chromium", full_ver.clone()),
        ];

        if let Some(name) = brand_name {
            low_entries.push((name, major.to_string()));
            full_entries.push((name, full_ver));
        }

        let sec_ch_ua = format_brand_list(&low_entries, major);
        let sec_ch_ua_full_version_list = format_brand_list(&full_entries, major);

        let sec_ch_ua_mobile = if platform.os.is_mobile() { "?1" } else { "?0" };
        let sec_ch_ua_platform = match platform.os {
            OsFamily::Windows => "\"Windows\"",
            OsFamily::MacOS => "\"macOS\"",
            OsFamily::Linux => "\"Linux\"",
            OsFamily::FreeBsd => "\"FreeBSD\"",
            OsFamily::OpenBsd => "\"OpenBSD\"",
            OsFamily::NetBsd => "\"NetBSD\"",
            OsFamily::Android => "\"Android\"",
            OsFamily::Ios => "\"iOS\"",
            OsFamily::Unknown => "\"Unknown\"",
        };

        let sec_ch_ua_platform_version = platform_version_hint(platform);
        let sec_ch_ua_arch = format!("\"{}\"", platform.arch.client_hint_arch());
        let sec_ch_ua_bitness = if platform.arch.bitness() == "64" {
            "\"64\""
        } else {
            "\"32\""
        };
        let sec_ch_ua_model = match platform.model.as_deref() {
            Some(m) if platform.os.is_mobile() => format!("\"{m}\""),
            _ => "\"\"".to_string(),
        };

        Some(Self {
            sec_ch_ua,
            sec_ch_ua_mobile,
            sec_ch_ua_platform,
            sec_ch_ua_platform_version,
            sec_ch_ua_arch,
            sec_ch_ua_bitness,
            sec_ch_ua_model,
            sec_ch_ua_full_version_list,
        })
    }

    /// Return the three low-entropy `Sec-CH-UA*` headers.
    #[must_use]
    pub fn low_entropy_headers(&self) -> Vec<(&'static str, String)> {
        vec![
            ("Sec-CH-UA", self.sec_ch_ua.clone()),
            ("Sec-CH-UA-Mobile", self.sec_ch_ua_mobile.to_string()),
            ("Sec-CH-UA-Platform", self.sec_ch_ua_platform.to_string()),
        ]
    }

    /// Return both low- and high-entropy `Sec-CH-UA*` headers.
    #[must_use]
    pub fn high_entropy_headers(&self) -> Vec<(&'static str, String)> {
        let mut out = self.low_entropy_headers();
        out.push((
            "Sec-CH-UA-Full-Version-List",
            self.sec_ch_ua_full_version_list.clone(),
        ));
        out.push(("Sec-CH-UA-Arch", self.sec_ch_ua_arch.clone()));
        out.push(("Sec-CH-UA-Bitness", self.sec_ch_ua_bitness.to_string()));
        out.push(("Sec-CH-UA-Model", self.sec_ch_ua_model.clone()));
        if let Some(pv) = &self.sec_ch_ua_platform_version {
            out.push(("Sec-CH-UA-Platform-Version", pv.clone()));
        }
        out
    }

    /// Return standard `Sec-Fetch-*` headers for the requested [`FetchMode`].
    #[must_use]
    pub fn sec_fetch_headers(mode: FetchMode) -> Vec<(&'static str, &'static str)> {
        match mode {
            FetchMode::Navigate => vec![
                ("Sec-Fetch-Dest", "document"),
                ("Sec-Fetch-Mode", "navigate"),
                ("Sec-Fetch-Site", "none"),
                ("Sec-Fetch-User", "?1"),
            ],
            FetchMode::Cors => vec![
                ("Sec-Fetch-Dest", "empty"),
                ("Sec-Fetch-Mode", "cors"),
                ("Sec-Fetch-Site", "cross-site"),
            ],
            FetchMode::NoCors => vec![
                ("Sec-Fetch-Dest", "empty"),
                ("Sec-Fetch-Mode", "no-cors"),
                ("Sec-Fetch-Site", "cross-site"),
            ],
            FetchMode::SameOrigin => vec![
                ("Sec-Fetch-Dest", "empty"),
                ("Sec-Fetch-Mode", "same-origin"),
                ("Sec-Fetch-Site", "same-origin"),
            ],
        }
    }
}

impl fmt::Display for ClientHints {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (i, (k, v)) in self.low_entropy_headers().into_iter().enumerate() {
            if i > 0 {
                f.write_str("\n")?;
            }
            write!(f, "{k}: {v}")?;
        }
        Ok(())
    }
}

const fn grease_brand(major: u32) -> (&'static str, &'static str) {
    const BRANDS: &[&str] = &[
        "Not/A)Brand",
        "Not?A_Brand",
        "Not_A Brand",
        "Not)A;Brand",
        "Not.A/Brand",
    ];
    const VERSIONS: &[&str] = &["8", "24", "99"];
    let brand = BRANDS[(major as usize) % BRANDS.len()];
    let ver = VERSIONS[(major as usize) % VERSIONS.len()];
    (brand, ver)
}

fn format_brand_list(entries: &[(&str, String)], seed: u32) -> String {
    let len = entries.len();
    let offset = (seed as usize) % len;
    let mut parts = Vec::with_capacity(len);
    for i in 0..len {
        let (brand, ver) = &entries[(i + offset) % len];
        parts.push(format!("\"{brand}\";v=\"{ver}\""));
    }
    parts.join(", ")
}

fn platform_version_hint(platform: &PlatformInfo) -> Option<String> {
    match platform.os {
        OsFamily::Windows => {
            let build = platform
                .os_version
                .as_deref()
                .and_then(|v| v.split('.').nth(2))
                .and_then(|b| b.parse::<u32>().ok());
            match build {
                Some(b) if b >= 22000 => Some("\"15.0.0\"".to_string()),
                _ => Some("\"10.0.0\"".to_string()),
            }
        }
        OsFamily::MacOS | OsFamily::Android => {
            let v = platform.os_version.as_deref().unwrap_or("14.0.0");
            Some(format!("\"{v}\""))
        }
        OsFamily::Linux | OsFamily::FreeBsd | OsFamily::OpenBsd | OsFamily::NetBsd => {
            Some("\"\"".to_string())
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::Arch;

    #[test]
    fn chromium_emits_client_hints_and_firefox_does_not() {
        let mut win = PlatformInfo::new(OsFamily::Windows, Arch::X86_64);
        win.os_version = Some("10.0.22631".to_string());
        let ver = SemVerish::new(131, 0, 6778, Some(86));

        let ch = ClientHints::from_browser(&win, BrowserKind::Chrome, ver).unwrap();
        assert!(ch.sec_ch_ua.contains("\"Google Chrome\";v=\"131\""));
        assert!(ch.sec_ch_ua.contains("\"Chromium\";v=\"131\""));
        assert_eq!(ch.sec_ch_ua_mobile, "?0");
        assert_eq!(ch.sec_ch_ua_platform, "\"Windows\"");
        assert_eq!(ch.sec_ch_ua_platform_version.as_deref(), Some("\"15.0.0\""));
        assert_eq!(ch.sec_ch_ua_arch, "\"x86\"");
        assert_eq!(ch.sec_ch_ua_bitness, "\"64\"");

        assert!(ClientHints::from_browser(&win, BrowserKind::Firefox, ver).is_none());
        assert!(ClientHints::from_browser(&win, BrowserKind::Safari, ver).is_none());

        let ios = PlatformInfo::new(OsFamily::Ios, Arch::Aarch64);
        assert!(ClientHints::from_browser(&ios, BrowserKind::Chrome, ver).is_none());
        assert_eq!("no-cors".parse::<FetchMode>().unwrap(), FetchMode::NoCors);
    }
}
