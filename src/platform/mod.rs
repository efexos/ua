//! Operating system and CPU architecture detection.

#[cfg(target_os = "macos")]
mod macos;
#[cfg(any(
    target_os = "linux",
    target_os = "freebsd",
    target_os = "openbsd",
    target_os = "netbsd",
    target_os = "android"
))]
mod unix;
#[cfg(target_os = "windows")]
mod windows;

use crate::error::AgentError;
use crate::types::{Arch, OsFamily, PlatformInfo};

/// Return the current compile-time target [`OsFamily`].
#[must_use]
pub const fn current_os() -> OsFamily {
    #[cfg(target_os = "windows")]
    return OsFamily::Windows;

    #[cfg(target_os = "macos")]
    return OsFamily::MacOS;

    #[cfg(target_os = "linux")]
    return OsFamily::Linux;

    #[cfg(target_os = "freebsd")]
    return OsFamily::FreeBsd;

    #[cfg(target_os = "openbsd")]
    return OsFamily::OpenBsd;

    #[cfg(target_os = "netbsd")]
    return OsFamily::NetBsd;

    #[cfg(target_os = "android")]
    return OsFamily::Android;

    #[cfg(target_os = "ios")]
    return OsFamily::Ios;

    #[allow(unreachable_code)]
    OsFamily::Unknown
}

/// Parse an architecture string (such as `std::env::consts::ARCH`) into [`Arch`].
///
/// # Errors
/// Returns [`AgentError::UnknownArch`] if `arch` is empty or unrecognized.
pub fn parse_arch(arch: &str) -> Result<Arch, AgentError> {
    let a = match arch {
        "x86_64" => Arch::X86_64,
        "aarch64" => Arch::Aarch64,
        "arm" | "armv7" | "armv7l" => Arch::Armv7,
        "x86" | "i686" => Arch::X86,
        _ => return Err(AgentError::UnknownArch(arch.to_string())),
    };
    Ok(a)
}

/// Collect platform information used for User-Agent and Client Hint generation.
///
/// # Errors
/// Returns [`AgentError::UnknownOs`] or [`AgentError::UnknownArch`] if the current OS or
/// CPU architecture is unsupported.
pub fn platform_info() -> Result<PlatformInfo, AgentError> {
    let os = current_os();
    if matches!(os, OsFamily::Unknown) {
        return Err(AgentError::UnknownOs);
    }

    let arch = parse_arch(std::env::consts::ARCH)?;
    let mut info = PlatformInfo::new(os, arch);
    info.os_version = detect_os_version();
    Ok(info)
}

fn detect_os_version() -> Option<String> {
    #[cfg(target_os = "macos")]
    return macos::os_version();

    #[cfg(target_os = "windows")]
    return windows::os_version();

    #[cfg(any(
        target_os = "linux",
        target_os = "freebsd",
        target_os = "openbsd",
        target_os = "netbsd",
        target_os = "android"
    ))]
    return unix::os_version();

    #[allow(unreachable_code)]
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_arch_maps_known_and_rejects_unknown() {
        assert_eq!(parse_arch("x86_64").unwrap(), Arch::X86_64);
        assert_eq!(parse_arch("aarch64").unwrap(), Arch::Aarch64);
        assert_eq!(parse_arch("armv7l").unwrap(), Arch::Armv7);
        assert_eq!(parse_arch("i686").unwrap(), Arch::X86);
        assert!(matches!(
            parse_arch("riscv64"),
            Err(AgentError::UnknownArch(_))
        ));
        assert!(matches!(parse_arch(""), Err(AgentError::UnknownArch(_))));
    }
}
