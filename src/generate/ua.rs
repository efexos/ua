//! Browser User-Agent string formatters (Reduced and Full).

use crate::types::{Arch, BrowserKind, DeviceClass, OsFamily, PlatformInfo, UaFormat};
use crate::version::SemVerish;

/// Conservative modern fallback version for each [`BrowserKind`].
#[must_use]
pub const fn default_version(browser: BrowserKind) -> SemVerish {
    match browser {
        BrowserKind::Opera => SemVerish::new(115, 0, 0, Some(0)),
        BrowserKind::Firefox
        | BrowserKind::Zen
        | BrowserKind::LibreWolf
        | BrowserKind::Waterfox => SemVerish::new(133, 0, 0, None),
        BrowserKind::Safari | BrowserKind::Orion => SemVerish::new(18, 1, 0, None),
        _ => SemVerish::new(131, 0, 0, Some(0)),
    }
}

/// Format a realistic `User-Agent` string for the given platform, browser, version, and format.
#[must_use]
pub fn format_user_agent(
    platform: &PlatformInfo,
    browser: BrowserKind,
    version: SemVerish,
    format: UaFormat,
) -> String {
    if browser.is_gecko_family() {
        format_gecko(platform, version, format)
    } else if browser.is_webkit_family() {
        format_webkit(platform, version, format)
    } else {
        format_chromium(platform, browser, version, format)
    }
}

fn format_chromium(
    platform: &PlatformInfo,
    browser: BrowserKind,
    version: SemVerish,
    format: UaFormat,
) -> String {
    let ver = match format {
        UaFormat::Reduced => version.format_chromium_reduced(),
        UaFormat::Full => version.format_chromium_full(),
    };

    if platform.os == OsFamily::Ios {
        let ios_ver = platform
            .os_version
            .as_deref()
            .unwrap_or("18.1")
            .replace('.', "_");
        let (device_token, model_token) = if platform.device == DeviceClass::Tablet {
            ("iPad", "CPU OS")
        } else {
            ("iPhone", "CPU iPhone OS")
        };
        let browser_token = match browser {
            BrowserKind::Edge => format!("EdgiOS/{ver}"),
            BrowserKind::Firefox => format!("FxiOS/{}", version.format_major_minor()),
            _ => format!("CriOS/{ver}"),
        };
        return format!(
            "Mozilla/5.0 ({device_token}; {model_token} {ios_ver} like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) {browser_token} Mobile/15E148 Safari/604.1"
        );
    }

    let plat_token = chromium_platform_token(platform, format);
    let mobile_token = if platform.os == OsFamily::Android && platform.device != DeviceClass::Tablet
    {
        "Mobile "
    } else {
        ""
    };

    let suffix = match browser {
        BrowserKind::Edge => {
            if platform.os == OsFamily::Android {
                format!(" EdgA/{ver}")
            } else {
                format!(" Edg/{ver}")
            }
        }
        BrowserKind::Opera => format!(" OPR/{ver}"),
        _ => String::new(),
    };

    format!(
        "Mozilla/5.0 ({plat_token}) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/{ver} {mobile_token}Safari/537.36{suffix}"
    )
}

fn chromium_platform_token(platform: &PlatformInfo, format: UaFormat) -> String {
    match platform.os {
        OsFamily::Windows => match format {
            UaFormat::Reduced => "Windows NT 10.0; Win64; x64".to_string(),
            UaFormat::Full => match platform.arch {
                Arch::Aarch64 => "Windows NT 10.0; Win64; ARM64".to_string(),
                Arch::X86_64 => "Windows NT 10.0; Win64; x64".to_string(),
                Arch::X86 => "Windows NT 10.0; Win32".to_string(),
                _ => "Windows NT 10.0".to_string(),
            },
        },
        OsFamily::MacOS => match format {
            UaFormat::Reduced => "Macintosh; Intel Mac OS X 10_15_7".to_string(),
            UaFormat::Full => {
                let v = platform
                    .os_version
                    .as_deref()
                    .unwrap_or("10.15.7")
                    .replace('.', "_");
                format!("Macintosh; Intel Mac OS X {v}")
            }
        },
        OsFamily::Linux => match format {
            UaFormat::Reduced => "X11; Linux x86_64".to_string(),
            UaFormat::Full => format!("X11; Linux {}", linux_arch_token(platform.arch)),
        },
        OsFamily::FreeBsd => format!("X11; FreeBSD {}", linux_arch_token(platform.arch)),
        OsFamily::OpenBsd => format!("X11; OpenBSD {}", linux_arch_token(platform.arch)),
        OsFamily::NetBsd => format!("X11; NetBSD {}", linux_arch_token(platform.arch)),
        OsFamily::Android => match format {
            UaFormat::Reduced => "Linux; Android 10; K".to_string(),
            UaFormat::Full => {
                let v = platform.os_version.as_deref().unwrap_or("14");
                match platform.model.as_deref() {
                    Some(m) if !m.is_empty() => format!("Linux; Android {v}; {m}"),
                    _ => format!("Linux; Android {v}"),
                }
            }
        },
        OsFamily::Ios | OsFamily::Unknown => "X11; Linux x86_64".to_string(),
    }
}

fn format_gecko(platform: &PlatformInfo, version: SemVerish, format: UaFormat) -> String {
    let rv = version.format_major_minor();
    let ff_ver = match format {
        UaFormat::Full if version.patch > 0 => {
            format!("{}.{}.{}", version.major, version.minor, version.patch)
        }
        _ => rv.clone(),
    };

    if platform.os == OsFamily::Android {
        let android_ver = match format {
            UaFormat::Reduced => "10",
            UaFormat::Full => platform.os_version.as_deref().unwrap_or("14"),
        };
        let form = if platform.device == DeviceClass::Tablet {
            "Tablet"
        } else {
            "Mobile"
        };
        return format!(
            "Mozilla/5.0 (Android {android_ver}; {form}; rv:{rv}) Gecko/{rv} Firefox/{ff_ver}"
        );
    }

    if platform.os == OsFamily::Ios {
        let ios_ver = platform
            .os_version
            .as_deref()
            .unwrap_or("18.1")
            .replace('.', "_");
        return format!(
            "Mozilla/5.0 (iPhone; CPU iPhone OS {ios_ver} like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) FxiOS/{ff_ver} Mobile/15E148 Safari/605.1.15"
        );
    }

    let plat = match platform.os {
        OsFamily::Windows => match format {
            UaFormat::Reduced => format!("Windows NT 10.0; Win64; x64; rv:{rv}"),
            UaFormat::Full => match platform.arch {
                Arch::Aarch64 => format!("Windows NT 10.0; Win64; ARM64; rv:{rv}"),
                Arch::X86_64 => format!("Windows NT 10.0; Win64; x64; rv:{rv}"),
                Arch::X86 => format!("Windows NT 10.0; Win32; rv:{rv}"),
                _ => format!("Windows NT 10.0; rv:{rv}"),
            },
        },
        OsFamily::MacOS => {
            let v = match format {
                UaFormat::Reduced => "10.15",
                UaFormat::Full => platform.os_version.as_deref().unwrap_or("10.15"),
            };
            format!("Macintosh; Intel Mac OS X {v}; rv:{rv}")
        }
        OsFamily::Linux => match format {
            UaFormat::Reduced => format!("X11; Linux x86_64; rv:{rv}"),
            UaFormat::Full => format!("X11; Linux {}; rv:{rv}", linux_arch_token(platform.arch)),
        },
        OsFamily::FreeBsd => format!("X11; FreeBSD {}; rv:{rv}", linux_arch_token(platform.arch)),
        OsFamily::OpenBsd => format!("X11; OpenBSD {}; rv:{rv}", linux_arch_token(platform.arch)),
        OsFamily::NetBsd => format!("X11; NetBSD {}; rv:{rv}", linux_arch_token(platform.arch)),
        OsFamily::Unknown => format!("X11; Linux x86_64; rv:{rv}"),
        OsFamily::Android | OsFamily::Ios => unreachable!(),
    };

    format!("Mozilla/5.0 ({plat}) Gecko/20100101 Firefox/{ff_ver}")
}

fn format_webkit(platform: &PlatformInfo, version: SemVerish, format: UaFormat) -> String {
    let safari_ver = version.format_major_minor();
    let webkit = "605.1.15";

    if platform.os == OsFamily::Ios {
        let ios_ver = platform
            .os_version
            .as_deref()
            .unwrap_or("18.1")
            .replace('.', "_");
        let (device_token, model_token) = if platform.device == DeviceClass::Tablet {
            ("iPad", "CPU OS")
        } else {
            ("iPhone", "CPU iPhone OS")
        };
        return format!(
            "Mozilla/5.0 ({device_token}; {model_token} {ios_ver} like Mac OS X) AppleWebKit/{webkit} (KHTML, like Gecko) Version/{safari_ver} Mobile/15E148 Safari/604.1"
        );
    }

    let mac_ver = match format {
        UaFormat::Reduced => "10_15_7".to_string(),
        UaFormat::Full => platform
            .os_version
            .as_deref()
            .unwrap_or("10.15.7")
            .replace('.', "_"),
    };

    format!(
        "Mozilla/5.0 (Macintosh; Intel Mac OS X {mac_ver}) AppleWebKit/{webkit} (KHTML, like Gecko) Version/{safari_ver} Safari/{webkit}"
    )
}

const fn linux_arch_token(arch: Arch) -> &'static str {
    match arch {
        Arch::X86_64 => "x86_64",
        Arch::Aarch64 => "aarch64",
        Arch::Armv7 => "armv7l",
        Arch::X86 => "i686",
        Arch::Other => "unknown",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reduced_and_full_chrome_ua() {
        let mut mac = PlatformInfo::new(OsFamily::MacOS, Arch::Aarch64);
        mac.os_version = Some("15.1.0".to_string());
        let ver = SemVerish::new(131, 0, 6778, Some(86));

        assert_eq!(
            format_user_agent(&mac, BrowserKind::Chrome, ver, UaFormat::Reduced),
            "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36"
        );
        assert_eq!(
            format_user_agent(&mac, BrowserKind::Chrome, ver, UaFormat::Full),
            "Mozilla/5.0 (Macintosh; Intel Mac OS X 15_1_0) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.6778.86 Safari/537.36"
        );
    }

    #[test]
    fn firefox_and_opera_and_edge_ua() {
        let win = PlatformInfo::new(OsFamily::Windows, Arch::X86_64);
        let ver = SemVerish::new(133, 0, 0, None);
        assert_eq!(
            format_user_agent(&win, BrowserKind::Firefox, ver, UaFormat::Reduced),
            "Mozilla/5.0 (Windows NT 10.0; Win64; x64; rv:133.0) Gecko/20100101 Firefox/133.0"
        );

        let edge_ver = SemVerish::new(131, 0, 2903, Some(51));
        assert_eq!(
            format_user_agent(&win, BrowserKind::Edge, edge_ver, UaFormat::Full),
            "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.2903.51 Safari/537.36 Edg/131.0.2903.51"
        );

        let opera_ver = SemVerish::new(115, 0, 0, Some(0));
        assert!(
            format_user_agent(&win, BrowserKind::Opera, opera_ver, UaFormat::Reduced)
                .ends_with("OPR/115.0.0.0")
        );
    }
}
