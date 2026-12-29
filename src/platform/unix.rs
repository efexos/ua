//! Linux / BSD / Android OS version detection.

use crate::util::cmd_output;

pub(super) fn os_version() -> Option<String> {
    #[cfg(target_os = "linux")]
    {
        if let Ok(s) = std::fs::read_to_string("/etc/os-release") {
            for line in s.lines() {
                if let Some(v) = line.strip_prefix("VERSION_ID=") {
                    let trimmed = v.trim_matches('"').trim();
                    if !trimmed.is_empty() {
                        return Some(trimmed.to_string());
                    }
                }
            }
        }
    }

    cmd_output("uname", &["-r"])
}
