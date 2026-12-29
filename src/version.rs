//! Version representation and parsing utilities.

use std::fmt;
use std::str::FromStr;

use crate::error::AgentError;

/// Parsed "version-like" representation extracted from browser version strings.
///
/// Many browser versions are not strict semver; this type represents common
/// `A.B`, `A.B.C`, or `A.B.C.D` formats.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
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

impl SemVerish {
    /// Construct a new [`SemVerish`].
    #[must_use]
    pub const fn new(major: u32, minor: u32, patch: u32, build: Option<u32>) -> Self {
        Self {
            major,
            minor,
            patch,
            build,
        }
    }

    /// Construct a `major.minor` [`SemVerish`] (e.g., for Firefox or Safari).
    #[must_use]
    pub const fn simple(major: u32, minor: u32) -> Self {
        Self::new(major, minor, 0, None)
    }

    /// Construct a 4-part Chromium-style [`SemVerish`].
    #[must_use]
    pub const fn chromium(major: u32, minor: u32, patch: u32, build: u32) -> Self {
        Self::new(major, minor, patch, Some(build))
    }

    /// Parse the first version-like `A.B[.C[.D]]` token found anywhere inside `s`.
    ///
    /// Browsers often report versions in formats such as:
    /// - `"Google Chrome 131.0.6778.86"`
    /// - `"Microsoft Edge 131.0.2903.51"`
    /// - `"Mozilla Firefox 133.0"`
    ///
    /// Returns `None` if no version-like token is found.
    #[must_use]
    pub fn parse_loose(s: &str) -> Option<Self> {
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

            return Some(Self {
                major,
                minor,
                patch,
                build,
            });
        }

        None
    }

    /// Format as a reduced Chromium 4-part version (`"<major>.0.0.0"`).
    #[must_use]
    pub fn format_chromium_reduced(&self) -> String {
        format!("{}.0.0.0", self.major)
    }

    /// Format as a full Chromium 4-part version (`"<major>.<minor>.<patch>.<build_or_0>"`).
    #[must_use]
    pub fn format_chromium_full(&self) -> String {
        let build = self.build.unwrap_or(0);
        format!("{}.{}.{}.{}", self.major, self.minor, self.patch, build)
    }

    /// Format as `"<major>.<minor>"`.
    #[must_use]
    pub fn format_major_minor(&self) -> String {
        format!("{}.{}", self.major, self.minor)
    }
}

impl fmt::Display for SemVerish {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.build {
            Some(b) => write!(f, "{}.{}.{}.{}", self.major, self.minor, self.patch, b),
            None => write!(f, "{}.{}.{}", self.major, self.minor, self.patch),
        }
    }
}

impl FromStr for SemVerish {
    type Err = AgentError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let trimmed = s.trim();
        if trimmed.is_empty() {
            return Err(AgentError::InvalidVersion(s.to_string()));
        }

        let parts: Vec<&str> = trimmed.split('.').collect();
        if !(2..=4).contains(&parts.len()) {
            return Err(AgentError::InvalidVersion(s.to_string()));
        }

        let parse_part = |p: &str| -> Result<u32, AgentError> {
            if p.is_empty() || !p.bytes().all(|b| b.is_ascii_digit()) {
                return Err(AgentError::InvalidVersion(s.to_string()));
            }
            p.parse::<u32>()
                .map_err(|_| AgentError::InvalidVersion(s.to_string()))
        };

        let major = parse_part(parts[0])?;
        let minor = parse_part(parts[1])?;
        let patch = if parts.len() >= 3 {
            parse_part(parts[2])?
        } else {
            0
        };
        let build = if parts.len() == 4 {
            Some(parse_part(parts[3])?)
        } else {
            None
        };

        Ok(Self {
            major,
            minor,
            patch,
            build,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_loose_handles_common_formats() {
        let chrome = SemVerish::parse_loose("Google Chrome 131.0.6778.86").unwrap();
        assert_eq!(chrome, SemVerish::new(131, 0, 6778, Some(86)));

        let edge = SemVerish::parse_loose("Microsoft Edge 131.0.2903.51").unwrap();
        assert_eq!(edge, SemVerish::new(131, 0, 2903, Some(51)));

        let ff = SemVerish::parse_loose("Mozilla Firefox 133.0").unwrap();
        assert_eq!(ff, SemVerish::new(133, 0, 0, None));

        assert!(SemVerish::parse_loose("no version here").is_none());
        assert!(SemVerish::parse_loose("120").is_none());
    }

    #[test]
    fn from_str_strict_validation() {
        assert_eq!(
            "131.0.6778.86".parse::<SemVerish>().unwrap(),
            SemVerish::new(131, 0, 6778, Some(86))
        );
        assert_eq!(
            "133.0".parse::<SemVerish>().unwrap(),
            SemVerish::new(133, 0, 0, None)
        );
        assert!("Google Chrome 131.0.0.0".parse::<SemVerish>().is_err());
        assert!("131".parse::<SemVerish>().is_err());
        assert!("1.2.3.4.5".parse::<SemVerish>().is_err());
        assert!("1..2".parse::<SemVerish>().is_err());
    }

    #[test]
    fn display_and_ordering() {
        let a = SemVerish::new(130, 0, 0, Some(0));
        let b = SemVerish::new(131, 0, 6778, Some(86));
        assert!(a < b);
        assert_eq!(a.to_string(), "130.0.0.0");
        assert_eq!(b.format_chromium_reduced(), "131.0.0.0");
        assert_eq!(b.format_chromium_full(), "131.0.6778.86");
        assert_eq!(SemVerish::new(133, 0, 1, None).to_string(), "133.0.1");
    }
}
