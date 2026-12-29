//! Browser list deduplication.

use std::collections::HashMap;

use crate::types::{BrowserInfo, BrowserKind};

/// Remove duplicate detected browser entries while preserving first-seen order.
///
/// If a later duplicate has `is_default == true` or a `version` when the first entry
/// had `version == None`, those fields are merged into the kept entry.
pub(super) fn dedupe_browsers(list: Vec<BrowserInfo>) -> Vec<BrowserInfo> {
    let mut seen: HashMap<(BrowserKind, String, String), usize> = HashMap::new();
    let mut out: Vec<BrowserInfo> = Vec::new();

    for b in list {
        let key = (
            b.kind,
            b.path.clone().unwrap_or_default(),
            b.name.clone(),
        );
        if let Some(&idx) = seen.get(&key) {
            out[idx].is_default |= b.is_default;
            if out[idx].version.is_none() && b.version.is_some() {
                out[idx].version = b.version;
            }
        } else {
            seen.insert(key, out.len());
            out.push(b);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::BrowserKind;

    #[test]
    fn dedupe_preserves_order_and_merges_fields() {
        let mut first = BrowserInfo::new(BrowserKind::Chrome, "Google Chrome");
        first.path = Some("/usr/bin/google-chrome".to_string());

        let mut second = BrowserInfo::new(BrowserKind::Chrome, "Google Chrome");
        second.path = Some("/usr/bin/google-chrome".to_string());
        second.version = Some("131.0.0.0".to_string());
        second.is_default = true;

        let mut third = BrowserInfo::new(BrowserKind::Firefox, "Firefox");
        third.path = Some("/usr/bin/firefox".to_string());
        third.version = Some("133.0".to_string());

        let deduped = dedupe_browsers(vec![first, second, third]);
        assert_eq!(deduped.len(), 2);
        assert_eq!(deduped[0].kind, BrowserKind::Chrome);
        assert_eq!(deduped[0].version.as_deref(), Some("131.0.0.0"));
        assert!(deduped[0].is_default);
        assert_eq!(deduped[1].kind, BrowserKind::Firefox);
    }
}
