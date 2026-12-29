//! Windows browser, Registry App Paths, PE version, and default-browser detection.

#[cfg(target_os = "windows")]
use std::path::{Path, PathBuf};

use crate::types::BrowserKind;
#[cfg(target_os = "windows")]
use crate::types::BrowserInfo;

#[cfg(target_os = "windows")]
pub(super) fn detect_browsers() -> Vec<BrowserInfo> {
    let mut out = Vec::new();

    let program_files = std::env::var_os("ProgramFiles").map(PathBuf::from);
    let program_files_x86 = std::env::var_os("ProgramFiles(x86)").map(PathBuf::from);
    let local_appdata = std::env::var_os("LOCALAPPDATA").map(PathBuf::from);

    let specs: &[(BrowserKind, &str, Option<&str>, &[&str])] = &[
        (
            BrowserKind::Chrome,
            "Google Chrome",
            Some("chrome.exe"),
            &[r"Google\Chrome\Application\chrome.exe"],
        ),
        (
            BrowserKind::Edge,
            "Microsoft Edge",
            Some("msedge.exe"),
            &[r"Microsoft\Edge\Application\msedge.exe"],
        ),
        (
            BrowserKind::Firefox,
            "Mozilla Firefox",
            Some("firefox.exe"),
            &[r"Mozilla Firefox\firefox.exe"],
        ),
        (
            BrowserKind::Brave,
            "Brave",
            Some("brave.exe"),
            &[r"BraveSoftware\Brave-Browser\Application\brave.exe"],
        ),
        (
            BrowserKind::Opera,
            "Opera",
            Some("opera.exe"),
            &[
                r"Opera\opera.exe",
                r"Opera\launcher.exe",
                r"Programs\Opera\opera.exe",
                r"Programs\Opera\launcher.exe",
            ],
        ),
        (
            BrowserKind::Opera,
            "Opera GX",
            None,
            &[r"Programs\Opera GX\opera.exe", r"Programs\Opera GX\launcher.exe"],
        ),
        (
            BrowserKind::Chromium,
            "Chromium",
            None,
            &[r"Chromium\Application\chrome.exe"],
        ),
        (
            BrowserKind::Vivaldi,
            "Vivaldi",
            Some("vivaldi.exe"),
            &[r"Vivaldi\Application\vivaldi.exe"],
        ),
        (
            BrowserKind::LibreWolf,
            "LibreWolf",
            Some("librewolf.exe"),
            &[r"LibreWolf\librewolf.exe"],
        ),
        (
            BrowserKind::Waterfox,
            "Waterfox",
            Some("waterfox.exe"),
            &[r"Waterfox\waterfox.exe"],
        ),
        (
            BrowserKind::Zen,
            "Zen Browser",
            Some("zen.exe"),
            &[r"Zen Browser\zen.exe"],
        ),
    ];

    for &(kind, name, app_exe, rels) in specs {
        let mut paths = Vec::new();
        for rel in rels {
            if let Some(pf) = &program_files {
                paths.push(pf.join(rel));
            }
            if let Some(pfx86) = &program_files_x86 {
                paths.push(pfx86.join(rel));
            }
            if let Some(lad) = &local_appdata {
                paths.push(lad.join(rel));
            }
        }
        if let Some(exe_key) = app_exe
            && let Some(reg_path) = registry_app_path(exe_key)
        {
            paths.push(reg_path);
        }

        if let Some(exe) = paths.iter().find(|p| p.is_file()) {
            let exe_str = exe.to_string_lossy().to_string();
            let version = windows_exe_file_version(exe);
            out.push(BrowserInfo {
                name: name.to_string(),
                kind,
                path: Some(exe_str),
                version,
                is_default: false,
            });
        }
    }

    out
}

#[cfg(target_os = "windows")]
mod win32_ffi {
    pub(super) const VS_FFI_SIGNATURE: u32 = 0xFEEF_04BD;
    pub(super) const HKEY_CURRENT_USER: usize = 0x8000_0001;
    pub(super) const HKEY_LOCAL_MACHINE: usize = 0x8000_0002;
    pub(super) const KEY_READ: u32 = 0x20019;

    #[repr(C)]
    #[derive(Clone, Copy)]
    #[allow(dead_code)]
    pub(super) struct VsFixedFileInfo {
        pub dw_signature: u32,
        pub dw_struc_version: u32,
        pub dw_file_version_ms: u32,
        pub dw_file_version_ls: u32,
        pub dw_product_version_ms: u32,
        pub dw_product_version_ls: u32,
        pub dw_file_flags_mask: u32,
        pub dw_file_flags: u32,
        pub dw_file_os: u32,
        pub dw_file_type: u32,
        pub dw_file_subtype: u32,
        pub dw_file_date_ms: u32,
        pub dw_file_date_ls: u32,
    }

    const _: () = assert!(std::mem::size_of::<VsFixedFileInfo>() == 52);

    #[link(name = "version")]
    unsafe extern "system" {
        pub(super) fn GetFileVersionInfoSizeW(
            lptstr_filename: *const u16,
            lpdw_handle: *mut u32,
        ) -> u32;
        pub(super) fn GetFileVersionInfoW(
            lptstr_filename: *const u16,
            dw_handle: u32,
            dw_len: u32,
            lp_data: *mut core::ffi::c_void,
        ) -> i32;
        pub(super) fn VerQueryValueW(
            p_block: *const core::ffi::c_void,
            lp_sub_block: *const u16,
            lplp_buffer: *mut *mut core::ffi::c_void,
            pu_len: *mut u32,
        ) -> i32;
    }

    #[link(name = "advapi32")]
    unsafe extern "system" {
        pub(super) fn RegOpenKeyExW(
            h_key: usize,
            lp_sub_key: *const u16,
            ul_options: u32,
            sam_desired: u32,
            phk_result: *mut usize,
        ) -> i32;
        pub(super) fn RegQueryValueExW(
            h_key: usize,
            lp_value_name: *const u16,
            lp_reserved: *mut u32,
            lp_type: *mut u32,
            lp_data: *mut u8,
            lpcb_data: *mut u32,
        ) -> i32;
        pub(super) fn RegCloseKey(h_key: usize) -> i32;
    }
}

#[cfg(target_os = "windows")]
fn to_wide_nul(s: &str) -> Option<Vec<u16>> {
    let mut wide = Vec::with_capacity(s.len() + 1);
    for unit in s.encode_utf16() {
        if unit == 0 {
            return None;
        }
        wide.push(unit);
    }
    wide.push(0);
    Some(wide)
}

#[cfg(target_os = "windows")]
fn reg_query_string(root: usize, subkey: &str, value_name: Option<&str>) -> Option<String> {
    let subkey_w = to_wide_nul(subkey)?;
    let value_w = match value_name {
        Some(v) => Some(to_wide_nul(v)?),
        None => None,
    };

    let mut hkey: usize = 0;
    // SAFETY: `subkey_w` is NUL-terminated UTF-16 and `hkey` is a valid out-pointer.
    let status = unsafe {
        win32_ffi::RegOpenKeyExW(
            root,
            subkey_w.as_ptr(),
            0,
            win32_ffi::KEY_READ,
            &mut hkey,
        )
    };
    if status != 0 {
        return None;
    }

    let val_ptr = value_w.as_ref().map_or(std::ptr::null(), |v| v.as_ptr());
    let mut reg_type: u32 = 0;
    let mut byte_len: u32 = 0;

    // SAFETY: `hkey` is an open registry key; querying size with null data buffer.
    let q1 = unsafe {
        win32_ffi::RegQueryValueExW(
            hkey,
            val_ptr,
            std::ptr::null_mut(),
            &mut reg_type,
            std::ptr::null_mut(),
            &mut byte_len,
        )
    };
    if q1 != 0 || byte_len == 0 || (reg_type != 1 && reg_type != 2) {
        // SAFETY: `hkey` was opened by `RegOpenKeyExW`.
        unsafe { win32_ffi::RegCloseKey(hkey) };
        return None;
    }

    let mut buf = vec![0u8; byte_len as usize];
    // SAFETY: `buf` has `byte_len` bytes allocated for `RegQueryValueExW`.
    let q2 = unsafe {
        win32_ffi::RegQueryValueExW(
            hkey,
            val_ptr,
            std::ptr::null_mut(),
            &mut reg_type,
            buf.as_mut_ptr(),
            &mut byte_len,
        )
    };
    // SAFETY: `hkey` was opened by `RegOpenKeyExW`.
    unsafe { win32_ffi::RegCloseKey(hkey) };

    if q2 != 0 {
        return None;
    }

    let u16_len = (byte_len as usize).min(buf.len()) / 2;
    let mut units = Vec::with_capacity(u16_len);
    for chunk in buf[..u16_len * 2].chunks_exact(2) {
        let u = u16::from_le_bytes([chunk[0], chunk[1]]);
        if u == 0 {
            break;
        }
        units.push(u);
    }

    let raw = String::from_utf16_lossy(&units).trim().to_string();
    let s = if reg_type == 2 {
        expand_windows_env_vars(&raw)
    } else {
        raw
    };
    if s.is_empty() { None } else { Some(s) }
}

#[cfg(target_os = "windows")]
fn registry_app_path(exe_name: &str) -> Option<PathBuf> {
    let subkey = format!(r"SOFTWARE\Microsoft\Windows\CurrentVersion\App Paths\{exe_name}");
    for root in [win32_ffi::HKEY_CURRENT_USER, win32_ffi::HKEY_LOCAL_MACHINE] {
        if let Some(raw) = reg_query_string(root, &subkey, None) {
            let trimmed = raw.trim_matches('"');
            let p = PathBuf::from(trimmed);
            if p.is_file() {
                return Some(p);
            }
        }
    }
    None
}

#[cfg(target_os = "windows")]
pub(super) fn detect_default_browser() -> Option<BrowserKind> {
    let prog_id = reg_query_string(
        win32_ffi::HKEY_CURRENT_USER,
        r"SOFTWARE\Microsoft\Windows\Shell\Associations\UrlAssociations\https\UserChoice",
        Some("ProgId"),
    )?;
    map_windows_prog_id(&prog_id)
}

/// Expand `%VAR%` environment placeholders (for `REG_EXPAND_SZ` registry values).
#[cfg(any(target_os = "windows", test))]
fn expand_windows_env_vars(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut rest = input;
    while let Some(start) = rest.find('%') {
        out.push_str(&rest[..start]);
        let after_start = &rest[start + 1..];
        if let Some(end) = after_start.find('%') {
            let var_name = &after_start[..end];
            if !var_name.is_empty()
                && let Some(val) = std::env::var_os(var_name)
            {
                out.push_str(&val.to_string_lossy());
            } else {
                out.push('%');
                out.push_str(var_name);
                out.push('%');
            }
            rest = &after_start[end + 1..];
        } else {
            out.push('%');
            rest = after_start;
            break;
        }
    }
    out.push_str(rest);
    out
}

/// Map a Windows `UserChoice` `ProgId` to [`BrowserKind`].
#[cfg(any(target_os = "windows", test))]
fn map_windows_prog_id(prog_id: &str) -> Option<BrowserKind> {
    let lower = prog_id.to_ascii_lowercase();
    if lower.contains("msedge") {
        Some(BrowserKind::Edge)
    } else if lower.contains("chrome") {
        Some(BrowserKind::Chrome)
    } else if lower.contains("firefox") {
        Some(BrowserKind::Firefox)
    } else if lower.contains("brave") {
        Some(BrowserKind::Brave)
    } else if lower.contains("opera") {
        Some(BrowserKind::Opera)
    } else if lower.contains("vivaldi") {
        Some(BrowserKind::Vivaldi)
    } else if lower.contains("librewolf") {
        Some(BrowserKind::LibreWolf)
    } else if lower.contains("waterfox") {
        Some(BrowserKind::Waterfox)
    } else if lower.contains("zen") {
        Some(BrowserKind::Zen)
    } else {
        None
    }
}

/// Format Windows `VS_FIXEDFILEINFO` version fields (`dwFileVersionMS` / `dwFileVersionLS`)
/// into a 4-part `major.minor.patch.build` string.
#[cfg(any(target_os = "windows", test))]
fn format_win32_file_version(ms: u32, ls: u32) -> String {
    let major = (ms >> 16) & 0xffff;
    let minor = ms & 0xffff;
    let patch = (ls >> 16) & 0xffff;
    let build = ls & 0xffff;
    format!("{major}.{minor}.{patch}.{build}")
}

#[cfg(target_os = "windows")]
fn windows_exe_file_version(path: &Path) -> Option<String> {
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;

    let mut wide: Vec<u16> = Vec::new();
    for unit in OsStr::new(path).encode_wide() {
        if unit == 0 {
            return None;
        }
        wide.push(unit);
    }
    wide.push(0);

    let mut handle: u32 = 0;
    // SAFETY: `wide` is NUL-terminated UTF-16 and `handle` is a valid mutable `u32`.
    let size = unsafe { win32_ffi::GetFileVersionInfoSizeW(wide.as_ptr(), &mut handle) };
    if size == 0 {
        return None;
    }

    let buf_len = usize::try_from(size).ok()?;
    let mut buf = vec![0u8; buf_len];

    // SAFETY: `wide` is NUL-terminated UTF-16 and `buf` has length `size` bytes.
    let ok = unsafe {
        win32_ffi::GetFileVersionInfoW(wide.as_ptr(), 0, size, buf.as_mut_ptr().cast())
    };
    if ok == 0 {
        return None;
    }

    const ROOT_SUBBLOCK: [u16; 2] = [b'\\' as u16, 0];
    let mut lp: *mut core::ffi::c_void = std::ptr::null_mut();
    let mut len: u32 = 0;

    // SAFETY: `buf` contains the loaded version resource and `ROOT_SUBBLOCK` is NUL-terminated.
    let queried = unsafe {
        win32_ffi::VerQueryValueW(
            buf.as_ptr().cast(),
            ROOT_SUBBLOCK.as_ptr(),
            &mut lp,
            &mut len,
        )
    };
    if queried == 0
        || lp.is_null()
        || (len as usize) < std::mem::size_of::<win32_ffi::VsFixedFileInfo>()
    {
        return None;
    }

    // SAFETY: `VerQueryValueW` succeeded and `read_unaligned` handles 1-byte alignment.
    let ffi = unsafe { std::ptr::read_unaligned(lp.cast::<win32_ffi::VsFixedFileInfo>()) };
    if ffi.dw_signature != win32_ffi::VS_FFI_SIGNATURE {
        return None;
    }

    Some(format_win32_file_version(
        ffi.dw_file_version_ms,
        ffi.dw_file_version_ls,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn win32_file_version_decoding() {
        let ms = 131 << 16;
        let ls = (6778 << 16) | 0x0056;
        assert_eq!(format_win32_file_version(ms, ls), "131.0.6778.86");
        assert_eq!(
            format_win32_file_version(0xFFFF_FFFF, 0xFFFF_FFFF),
            "65535.65535.65535.65535"
        );
    }

    #[test]
    fn windows_prog_id_mapping() {
        assert_eq!(map_windows_prog_id("MSEdgeHTM"), Some(BrowserKind::Edge));
        assert_eq!(map_windows_prog_id("ChromeHTML"), Some(BrowserKind::Chrome));
        assert_eq!(
            map_windows_prog_id("FirefoxURL-308046B0AF4A39CB"),
            Some(BrowserKind::Firefox)
        );
        assert_eq!(map_windows_prog_id("BraveHTML"), Some(BrowserKind::Brave));
    }

    #[test]
    fn expands_windows_env_vars() {
        let key = "UA_TEST_EXPAND_DIR";
        // Verify fallback when unset (pure, no global env mutation needed).
        assert_eq!(
            expand_windows_env_vars(&format!("%{key}%\\chrome.exe")),
            format!("%{key}%\\chrome.exe")
        );
        assert_eq!(expand_windows_env_vars("C:\\Program Files"), "C:\\Program Files");
    }
}
