//! macOS OS version detection.

use crate::util::{cmd_output, extract_plist_xml_string};

pub(super) fn os_version() -> Option<String> {
    if let Ok(xml) = std::fs::read_to_string("/System/Library/CoreServices/SystemVersion.plist")
        && let Some(ver) = extract_plist_xml_string(&xml, "ProductVersion")
    {
        return Some(ver);
    }

    cmd_output("sw_vers", &["-productVersion"])
}
