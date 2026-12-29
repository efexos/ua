//! Fluent builder for User-Agent and Client Hints generation.

use crate::error::AgentError;
#[cfg(feature = "client-hints")]
use crate::generate::client_hints::ClientHints;
use crate::generate::ua::{default_version, format_user_agent};
use crate::platform::platform_info;
#[cfg(feature = "presets")]
use crate::presets::Preset;
use crate::select::{SelectionOptions, select_browser};
use crate::types::{BrowserInfo, BrowserKind, GeneratedUa, PlatformInfo, UaFormat, UaStrictness};
use crate::version::SemVerish;

#[cfg(feature = "presets")]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum FallbackMode {
    Preset(Preset),
    Auto,
}

/// Fluent builder for configuring and generating realistic User-Agent strings (and Client Hints).
#[derive(Debug, Clone)]
pub struct UserAgentBuilder {
    strictness: UaStrictness,
    format: UaFormat,
    preferred: Option<BrowserKind>,
    required: Option<BrowserKind>,
    custom_order: Option<Vec<BrowserKind>>,
    prefer_default_browser: bool,
    platform: Option<PlatformInfo>,
    browsers: Option<Vec<BrowserInfo>>,
    version_override: Option<SemVerish>,
    use_cache: bool,
    #[cfg(feature = "presets")]
    fallback: Option<FallbackMode>,
}

impl Default for UserAgentBuilder {
    fn default() -> Self {
        Self::new()
    }
}

impl UserAgentBuilder {
    /// Create a new [`UserAgentBuilder`] with `UaStrictness::BestEffort` and `UaFormat::Reduced`.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            strictness: UaStrictness::BestEffort,
            format: UaFormat::Reduced,
            preferred: None,
            required: None,
            custom_order: None,
            prefer_default_browser: false,
            platform: None,
            browsers: None,
            version_override: None,
            use_cache: false,
            #[cfg(feature = "presets")]
            fallback: None,
        }
    }

    /// Set the strictness mode (`Real` or `BestEffort`).
    #[must_use]
    pub const fn strictness(mut self, strictness: UaStrictness) -> Self {
        self.strictness = strictness;
        self
    }

    /// Set the UA format (`Reduced` or `Full`).
    #[must_use]
    pub const fn format(mut self, format: UaFormat) -> Self {
        self.format = format;
        self
    }

    /// Prefer `kind` if available, falling back to other browsers if not.
    #[must_use]
    pub const fn prefer(mut self, kind: BrowserKind) -> Self {
        self.preferred = Some(kind);
        self
    }

    /// Require `kind`; fails with [`AgentError::BrowserNotFound`] if absent.
    #[must_use]
    pub const fn require(mut self, kind: BrowserKind) -> Self {
        self.required = Some(kind);
        self
    }

    /// Override the OS browser preference order.
    #[must_use]
    pub fn preference_order(mut self, order: &[BrowserKind]) -> Self {
        self.custom_order = Some(order.to_vec());
        self
    }

    /// Prioritize the OS default browser when selecting from detected browsers.
    #[must_use]
    pub const fn prefer_default_browser(mut self, prefer: bool) -> Self {
        self.prefer_default_browser = prefer;
        self
    }

    /// Override the target [`PlatformInfo`] instead of detecting the current host platform.
    #[must_use]
    pub fn platform(mut self, platform: PlatformInfo) -> Self {
        self.platform = Some(platform);
        self
    }

    /// Supply a single [`BrowserInfo`] instead of running OS browser detection.
    #[must_use]
    pub fn browser(mut self, browser: BrowserInfo) -> Self {
        self.browsers = Some(vec![browser]);
        self
    }

    /// Supply an explicit list of [`BrowserInfo`] entries instead of running OS browser detection.
    #[must_use]
    pub fn browsers(mut self, browsers: Vec<BrowserInfo>) -> Self {
        self.browsers = Some(browsers);
        self
    }

    /// Override the browser version used for formatting.
    #[must_use]
    pub const fn version(mut self, version: SemVerish) -> Self {
        self.version_override = Some(version);
        self
    }

    /// Use process-wide cached platform and browser detection results.
    #[must_use]
    pub const fn cached(mut self, use_cache: bool) -> Self {
        self.use_cache = use_cache;
        self
    }

    /// Fall back to a specific [`Preset`] when no browsers are detected (in `BestEffort` mode).
    #[cfg(feature = "presets")]
    #[must_use]
    pub const fn fallback_preset(mut self, preset: Preset) -> Self {
        self.fallback = Some(FallbackMode::Preset(preset));
        self
    }

    /// Automatically fall back to an OS-appropriate [`Preset`] when no browsers are detected
    /// (in `BestEffort` mode).
    #[cfg(feature = "presets")]
    #[must_use]
    pub const fn fallback_auto(mut self) -> Self {
        self.fallback = Some(FallbackMode::Auto);
        self
    }

    /// Build a [`GeneratedUa`] containing the UA string, metadata, and Client Hints.
    ///
    /// # Errors
    /// Returns [`AgentError`] if platform detection fails, no browsers are available, or strict
    /// requirements (`Real` mode / `require`) cannot be satisfied.
    pub fn build(&self) -> Result<GeneratedUa, AgentError> {
        let plat = match &self.platform {
            Some(p) => p.clone(),
            None => {
                if self.use_cache {
                    crate::cache::cached_platform_info()?.clone()
                } else {
                    platform_info()?
                }
            }
        };

        let detected: Vec<BrowserInfo> = match &self.browsers {
            Some(list) => list.clone(),
            None => {
                #[cfg(feature = "detect")]
                {
                    if self.use_cache {
                        crate::cache::cached_browsers().to_vec()
                    } else {
                        crate::detect::detect_browsers()
                    }
                }
                #[cfg(not(feature = "detect"))]
                {
                    Vec::new()
                }
            }
        };

        if detected.is_empty() {
            #[cfg(feature = "presets")]
            if self.strictness == UaStrictness::BestEffort
                && let Some(fb) = self.fallback
            {
                return self.build_fallback(&plat, fb);
            }
            return Err(AgentError::NoBrowsersDetected);
        }

        let opts = SelectionOptions {
            strictness: self.strictness,
            prefer_default_browser: self.prefer_default_browser,
            preferred: self.preferred,
            required: self.required,
            custom_order: self.custom_order.as_deref(),
        };

        let chosen = select_browser(&plat, &detected, &opts)?.clone();

        if self.strictness == UaStrictness::Real && chosen.kind.is_webkit_family() {
            return Err(AgentError::RealSafariNotSupported);
        }

        let parsed_ver = self.version_override.or_else(|| chosen.parsed_version());
        let resolved_ver = match parsed_ver {
            Some(v) => v,
            None if self.strictness == UaStrictness::Real => {
                return Err(AgentError::UnknownBrowserVersion(chosen.name));
            }
            None => default_version(chosen.kind),
        };

        let user_agent = format_user_agent(&plat, chosen.kind, resolved_ver, self.format);
        #[cfg(feature = "client-hints")]
        let client_hints = ClientHints::from_browser(&plat, chosen.kind, resolved_ver);

        Ok(GeneratedUa {
            user_agent,
            browser: chosen,
            platform: plat,
            version: resolved_ver,
            format: self.format,
            #[cfg(feature = "client-hints")]
            client_hints,
        })
    }

    #[cfg(feature = "presets")]
    fn build_fallback(
        &self,
        plat: &PlatformInfo,
        fb: FallbackMode,
    ) -> Result<GeneratedUa, AgentError> {
        let preset = match fb {
            FallbackMode::Preset(p) => {
                if let Some(req) = self.required
                    && p.browser_kind() != req
                {
                    return Err(AgentError::BrowserNotFound(req));
                }
                p
            }
            FallbackMode::Auto => {
                if let Some(req) = self.required {
                    Preset::for_os(plat.os)
                        .iter()
                        .chain(Preset::all().iter())
                        .copied()
                        .find(|p| p.browser_kind() == req)
                        .ok_or(AgentError::BrowserNotFound(req))?
                } else if let Some(pref) = self.preferred {
                    Preset::for_os(plat.os)
                        .iter()
                        .chain(Preset::all().iter())
                        .copied()
                        .find(|p| p.browser_kind() == pref)
                        .or_else(|| Preset::for_os(plat.os).first().copied())
                        .unwrap_or(Preset::ChromeLinux)
                } else {
                    Preset::for_os(plat.os)
                        .first()
                        .copied()
                        .unwrap_or(Preset::ChromeLinux)
                }
            }
        };

        let mut gen_ua = preset.build_with_format(self.format);
        if let Some(ver) = self.version_override {
            gen_ua.version = ver;
            gen_ua.browser.version = Some(ver.to_string());
            gen_ua.user_agent =
                format_user_agent(&gen_ua.platform, gen_ua.browser.kind, ver, self.format);
            #[cfg(feature = "client-hints")]
            {
                gen_ua.client_hints =
                    ClientHints::from_browser(&gen_ua.platform, gen_ua.browser.kind, ver);
            }
        }
        Ok(gen_ua)
    }

    /// Convenience wrapper around [`Self::build`] that returns only the `User-Agent` string.
    ///
    /// # Errors
    /// Returns the same errors as [`Self::build`].
    pub fn build_string(&self) -> Result<String, AgentError> {
        self.build().map(|g| g.user_agent)
    }
}
