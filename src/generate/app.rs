//! RFC 9110 `User-Agent` builder for legitimate CLI tools, SDKs, and crawlers.

use crate::error::AgentError;
use crate::types::PlatformInfo;

/// Builder for standards-compliant RFC 9110 `product/version` User-Agent strings.
///
/// Example output: `my-cli/1.2.0 (macOS; aarch64; +https://example.com)`
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProductUa {
    products: Vec<(String, String)>,
    comments: Vec<String>,
}

impl ProductUa {
    /// Start a new [`ProductUa`] with a primary `name` and `version`.
    #[must_use]
    pub fn new(name: impl Into<String>, version: impl Into<String>) -> Self {
        Self {
            products: vec![(name.into(), version.into())],
            comments: Vec::new(),
        }
    }

    /// Append an additional `name/version` product token.
    #[must_use]
    pub fn product(mut self, name: impl Into<String>, version: impl Into<String>) -> Self {
        self.products.push((name.into(), version.into()));
        self
    }

    /// Append a comment entry inside the parenthesized comment block.
    #[must_use]
    pub fn comment(mut self, comment: impl Into<String>) -> Self {
        self.comments.push(comment.into());
        self
    }

    /// Append a `+url` contact/documentation link to the comment block.
    #[must_use]
    pub fn url(mut self, url: impl Into<String>) -> Self {
        let u = url.into();
        if u.starts_with('+') {
            self.comments.push(u);
        } else {
            self.comments.push(format!("+{u}"));
        }
        self
    }

    /// Append OS and CPU architecture from `platform` to the comment block.
    #[must_use]
    pub fn platform(mut self, platform: &PlatformInfo) -> Self {
        self.comments
            .push(format!("{}; {}", platform.os, platform.arch));
        self
    }

    /// Validate all tokens against RFC 9110 and format the `User-Agent` string.
    ///
    /// # Errors
    /// Returns [`AgentError::InvalidProductToken`] if any product name, version, or comment
    /// contains invalid characters.
    pub fn build(&self) -> Result<String, AgentError> {
        let mut tokens = Vec::with_capacity(self.products.len());
        for (name, ver) in &self.products {
            if !is_valid_rfc9110_token(name) {
                return Err(AgentError::InvalidProductToken(format!(
                    "invalid product name: {name:?}"
                )));
            }
            if !is_valid_rfc9110_token(ver) {
                return Err(AgentError::InvalidProductToken(format!(
                    "invalid product version: {ver:?}"
                )));
            }
            tokens.push(format!("{name}/{ver}"));
        }

        if self.comments.is_empty() {
            return Ok(tokens.join(" "));
        }

        for c in &self.comments {
            if c.is_empty()
                || c.bytes()
                    .any(|b| b < 0x20 || b == 0x7f || b == b'(' || b == b')')
            {
                return Err(AgentError::InvalidProductToken(format!(
                    "invalid comment: {c:?}"
                )));
            }
        }

        Ok(format!(
            "{} ({})",
            tokens.join(" "),
            self.comments.join("; ")
        ))
    }
}

fn is_valid_rfc9110_token(s: &str) -> bool {
    !s.is_empty() && s.bytes().all(is_tchar)
}

const fn is_tchar(b: u8) -> bool {
    b.is_ascii_alphanumeric()
        || matches!(
            b,
            b'!' | b'#'
                | b'$'
                | b'%'
                | b'&'
                | b'\''
                | b'*'
                | b'+'
                | b'-'
                | b'.'
                | b'^'
                | b'_'
                | b'`'
                | b'|'
                | b'~'
        )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::{Arch, OsFamily};

    #[test]
    fn builds_valid_product_ua() {
        let plat = PlatformInfo::new(OsFamily::MacOS, Arch::Aarch64);
        let ua = ProductUa::new("my-tool", "1.2.0")
            .platform(&plat)
            .url("https://example.com")
            .build()
            .unwrap();
        assert_eq!(ua, "my-tool/1.2.0 (macOS; aarch64; +https://example.com)");
    }

    #[test]
    fn rejects_invalid_tokens() {
        assert!(ProductUa::new("bad name", "1.0").build().is_err());
        assert!(ProductUa::new("tool", "1.0\r\n").build().is_err());
        assert!(
            ProductUa::new("tool", "1.0")
                .comment("bad (nested)")
                .build()
                .is_err()
        );
    }
}
