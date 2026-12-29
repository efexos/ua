//! Windows OS version detection via `RtlGetVersion` (`ntdll.dll`).

#[repr(C)]
#[allow(dead_code)]
struct OsVersionInfoExW {
    dw_os_version_info_size: u32,
    dw_major_version: u32,
    dw_minor_version: u32,
    dw_build_number: u32,
    dw_platform_id: u32,
    sz_csd_version: [u16; 128],
    w_service_pack_major: u16,
    w_service_pack_minor: u16,
    w_suite_mask: u16,
    w_product_type: u8,
    w_reserved: u8,
}

#[link(name = "ntdll")]
unsafe extern "system" {
    fn RtlGetVersion(lp_version_information: *mut OsVersionInfoExW) -> i32;
}

pub(super) fn os_version() -> Option<String> {
    // SAFETY: `OsVersionInfoExW` is zero-initialized and `dw_os_version_info_size` is set to
    // the exact struct size before passing a valid mutable pointer to `RtlGetVersion`.
    let mut info: OsVersionInfoExW = unsafe { std::mem::zeroed() };
    info.dw_os_version_info_size = std::mem::size_of::<OsVersionInfoExW>() as u32;

    // SAFETY: `info` is a properly initialized `OsVersionInfoExW` buffer.
    let status = unsafe { RtlGetVersion(&mut info) };
    if status != 0 {
        return None;
    }

    Some(format!(
        "{}.{}.{}",
        info.dw_major_version, info.dw_minor_version, info.dw_build_number
    ))
}
