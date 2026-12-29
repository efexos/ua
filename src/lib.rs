//! `ua` — Zero-dependency User-Agent generation, Client Hints, UA parsing, and browser detection.
//!
//! Built purely on the Rust standard library and direct OS interfaces with **zero external
//! dependencies**.
//!
//! ## Highlights
//! - **Modular & feature-gated**: `detect`, `client-hints`, `parse`, `presets`, and `cli`.
//! - **Modern UA generation**: supports both [`UaFormat::Reduced`] (Chrome 110+ default) and
//!   [`UaFormat::Full`].
//! - **Consistent Client Hints**: generates matching `Sec-CH-UA*` (with GREASE) and `Sec-Fetch-*`
//!   headers via [`GeneratedUa::headers`] and [`ClientHints`].
//! - **Fluent [`UserAgentBuilder`]**: prefer/require browsers, prioritize the OS default browser,
//!   override platforms/versions, or fall back to built-in [`Preset`] profiles in headless/CI
//!   environments.
//! - **RFC 9110 [`ProductUa`]**: build honest, standards-compliant `product/version` UAs for CLI
//!   tools and crawlers.
//! - **Zero-dep [`parse_user_agent`]**: parse browser, version, engine, OS, arch, device class,
//!   bot status, and reduced-UA status.
//! - **Process-wide caching**: [`UaCache`], [`cached_platform_info`], [`cached_browsers`], and
//!   [`cached_user_agent`].
//!
//! ## Quick Example
//! ```rust
//! use ua::{Arch, BrowserInfo, BrowserKind, OsFamily, PlatformInfo, UaFormat};
//!
//! # fn main() -> Result<(), ua::AgentError> {
//! let generated = ua::builder()
//!     .platform(PlatformInfo::new(OsFamily::Linux, Arch::X86_64))
//!     .browser(BrowserInfo::new(BrowserKind::Chrome, "Google Chrome").with_version("131.0.0.0"))
//!     .format(UaFormat::Reduced)
//!     .build()?;
//!
//! assert!(generated.as_str().starts_with("Mozilla/5.0"));
//! # #[cfg(all(feature = "detect", feature = "presets"))]
//! # assert!(ua::user_agent().starts_with("Mozilla/5.0"));
//! # Ok(())
//! # }
//! ```

pub mod builder;
pub mod cache;
#[cfg(feature = "detect")]
pub mod detect;
pub mod error;
pub mod generate;
#[cfg(feature = "parse")]
pub mod parse;
pub mod platform;
#[cfg(feature = "presets")]
pub mod presets;
pub mod select;
pub mod types;
mod util;
pub mod version;

pub use builder::UserAgentBuilder;
#[cfg(feature = "detect")]
pub use cache::{cached_browsers, cached_user_agent};
pub use cache::{UaCache, cached_platform_info};
#[cfg(feature = "detect")]
pub use detect::{detect_browsers, detect_default_browser};
pub use error::AgentError;
pub use generate::app::ProductUa;
#[cfg(feature = "client-hints")]
pub use generate::client_hints::{ClientHints, FetchMode};
pub use generate::ua::{default_version, format_user_agent};
#[cfg(feature = "parse")]
pub use parse::{ParsedUserAgent, parse_user_agent};
pub use platform::platform_info;
#[cfg(feature = "presets")]
pub use presets::{Preset, PresetRotator};
pub use select::{choose_best_browser, default_preference_order};
pub use types::{
    Arch, BrowserInfo, BrowserKind, DeviceClass, Engine, GeneratedUa, OsFamily, PlatformInfo,
    UaFormat, UaStrictness,
};
pub use version::SemVerish;

/// Create a new [`UserAgentBuilder`].
#[must_use]
pub const fn builder() -> UserAgentBuilder {
    UserAgentBuilder::new()
}

/// Zero-boilerplate one-liner returning a realistic reduced `User-Agent` string.
///
/// Uses process-wide cached platform and browser detection, automatically falling back to an
/// OS-appropriate [`Preset`] (or [`Preset::ChromeLinux`] if platform detection fails) so it
/// works seamlessly on desktops, servers, and headless containers without returning a `Result`.
#[cfg(all(feature = "detect", feature = "presets"))]
#[must_use]
pub fn user_agent() -> String {
    UserAgentBuilder::new()
        .cached(true)
        .fallback_auto()
        .build_string()
        .unwrap_or_else(|_| Preset::ChromeLinux.user_agent())
}

/// Build a `User-Agent` string using installed browser detection and the requested strictness.
///
/// # Errors
/// Returns [`AgentError`] if platform detection fails, no browsers are detected, or strict
/// requirements in [`UaStrictness::Real`] cannot be satisfied.
///
/// # Example
/// ```rust
/// use ua::{UaStrictness, build_user_agent};
///
/// // May return Err(AgentError::NoBrowsersDetected) in headless containers.
/// let _res = build_user_agent(UaStrictness::BestEffort);
/// ```
#[cfg(feature = "detect")]
pub fn build_user_agent(strictness: UaStrictness) -> Result<String, AgentError> {
    UserAgentBuilder::new()
        .strictness(strictness)
        .build_string()
}
