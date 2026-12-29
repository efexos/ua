//! Process-wide `OnceLock`-backed caching for platform and browser detection.

use std::sync::OnceLock;

use crate::error::AgentError;
use crate::platform::platform_info;
use crate::types::PlatformInfo;
#[cfg(feature = "detect")]
use crate::types::{BrowserInfo, GeneratedUa, UaStrictness};

/// Reusable cache for platform and browser detection results.
#[derive(Debug, Default)]
pub struct UaCache {
    platform: OnceLock<Result<PlatformInfo, AgentError>>,
    #[cfg(feature = "detect")]
    browsers: OnceLock<Vec<BrowserInfo>>,
}

impl UaCache {
    /// Create a new empty [`UaCache`].
    #[must_use]
    pub const fn new() -> Self {
        Self {
            platform: OnceLock::new(),
            #[cfg(feature = "detect")]
            browsers: OnceLock::new(),
        }
    }

    /// Return cached [`PlatformInfo`], detecting it on first call.
    ///
    /// # Errors
    /// Returns [`AgentError`] if platform detection fails.
    pub fn platform(&self) -> Result<&PlatformInfo, AgentError> {
        self.platform
            .get_or_init(platform_info)
            .as_ref()
            .map_err(Clone::clone)
    }

    /// Return cached detected browsers, scanning the system on first call.
    #[cfg(feature = "detect")]
    #[must_use]
    pub fn browsers(&self) -> &[BrowserInfo] {
        self.browsers.get_or_init(crate::detect::detect_browsers)
    }

    /// Build a [`GeneratedUa`] using this cache instance's platform and browser data.
    ///
    /// # Errors
    /// Returns [`AgentError`] if platform/browser detection fails or strictness rules are not met.
    #[cfg(feature = "detect")]
    pub fn build(&self, strictness: UaStrictness) -> Result<GeneratedUa, AgentError> {
        let plat = self.platform()?.clone();
        let browsers = self.browsers().to_vec();
        crate::builder::UserAgentBuilder::new()
            .platform(plat)
            .browsers(browsers)
            .strictness(strictness)
            .build()
    }

    /// Build a `User-Agent` string using this cache instance's platform and browser data.
    ///
    /// # Errors
    /// Returns [`AgentError`] if platform/browser detection fails or strictness rules are not met.
    #[cfg(feature = "detect")]
    pub fn build_user_agent(&self, strictness: UaStrictness) -> Result<String, AgentError> {
        self.build(strictness).map(GeneratedUa::into_string)
    }
}

static GLOBAL_CACHE: UaCache = UaCache::new();

/// Return process-wide cached [`PlatformInfo`].
///
/// # Errors
/// Returns [`AgentError`] if platform detection fails.
pub fn cached_platform_info() -> Result<&'static PlatformInfo, AgentError> {
    GLOBAL_CACHE.platform()
}

/// Return process-wide cached detected browsers.
#[cfg(feature = "detect")]
#[must_use]
pub fn cached_browsers() -> &'static [BrowserInfo] {
    GLOBAL_CACHE.browsers()
}

/// Build a `User-Agent` string using process-wide cached platform and browser detection.
///
/// # Errors
/// Returns [`AgentError`] if platform/browser detection fails or strictness rules are not met.
#[cfg(feature = "detect")]
pub fn cached_user_agent(strictness: UaStrictness) -> Result<String, AgentError> {
    crate::builder::UserAgentBuilder::new()
        .strictness(strictness)
        .cached(true)
        .build_string()
}
