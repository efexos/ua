//! Error types returned by platform/browser detection, UA generation, and parsing.

use std::error::Error;
use std::fmt;

use crate::types::BrowserKind;

/// Errors returned by platform/browser detection, User-Agent generation, and token validation.
#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AgentError {
    /// The current OS is not recognized or supported by this crate.
    UnknownOs,

    /// The current CPU architecture is not recognized or supported.
    ///
    /// This crate intentionally errors on unknown architectures to avoid generating misleading
    /// UA strings.
    UnknownArch(String),

    /// No supported browsers were detected on this machine (or supplied to the builder).
    NoBrowsersDetected,

    /// A browser was detected, but its version could not be determined reliably.
    ///
    /// This is only fatal in [`crate::UaStrictness::Real`].
    UnknownBrowserVersion(String),

    /// Safari UA generation in `Real` mode is not supported.
    ///
    /// Safari’s UA includes a `WebKit` token that is not trivially derivable from the installed
    /// Safari version alone without an additional mapping table, so this crate avoids
    /// claiming "real Safari UA" in strict mode.
    RealSafariNotSupported,

    /// A specific browser was required, but it was not found among detected or supplied browsers.
    BrowserNotFound(BrowserKind),

    /// A product name, version, or comment in [`crate::ProductUa`] contains invalid RFC 9110 characters.
    InvalidProductToken(String),

    /// A version string could not be parsed into a [`crate::SemVerish`].
    InvalidVersion(String),

    /// An unrecognized or invalid string was passed to a `FromStr` implementation.
    InvalidInput(String),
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
            Self::BrowserNotFound(kind) => {
                write!(f, "required browser {kind} was not found")
            }
            Self::InvalidProductToken(msg) => {
                write!(f, "invalid RFC 9110 product token: {msg}")
            }
            Self::InvalidVersion(ver) => {
                write!(f, "invalid version string: {ver}")
            }
            Self::InvalidInput(msg) => {
                write!(f, "invalid input: {msg}")
            }
        }
    }
}

impl Error for AgentError {}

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
        assert_eq!(
            AgentError::BrowserNotFound(BrowserKind::Firefox).to_string(),
            "required browser Firefox was not found"
        );
        assert_eq!(
            AgentError::InvalidProductToken("bad space".to_string()).to_string(),
            "invalid RFC 9110 product token: bad space"
        );
        assert_eq!(
            AgentError::InvalidVersion("abc".to_string()).to_string(),
            "invalid version string: abc"
        );
        assert_eq!(
            AgentError::InvalidInput("unknown".to_string()).to_string(),
            "invalid input: unknown"
        );
    }

    #[test]
    fn agent_error_implements_standard_traits() {
        fn assert_error_traits<T: Error + Send + Sync + Clone + PartialEq + Eq + 'static>() {}
        assert_error_traits::<AgentError>();

        let err: Box<dyn Error> = Box::new(AgentError::NoBrowsersDetected);
        assert!(err.source().is_none());
    }
}
