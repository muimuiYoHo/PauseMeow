//! 平台层喵 Windows API/DWM/注册表
//!
//! 业务规则不进这；其余层禁止直接调 Windows API（见 建筑.md §1）。

pub mod acrylic;
#[path = "window_frame.rs"]
pub mod 标题栏;
#[path = "system_theme.rs"]
pub mod 系统主题;

#[cfg(windows)]
pub fn 系统build() -> u32 {
    use std::sync::OnceLock;
    static 缓: OnceLock<u32> = OnceLock::new();
    *缓.get_or_init(|| {
        use windows::core::HSTRING;
        use windows::Win32::System::Registry::*;
        unsafe {
            let mut h = HKEY::default();
            if RegOpenKeyExW(
                HKEY_LOCAL_MACHINE,
                &HSTRING::from("SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion"),
                Some(0),
                KEY_READ,
                &mut h,
            )
            .is_err()
            {
                return 0;
            }
            let mut buf = [0u16; 64];
            let mut 长 = (buf.len() * 2) as u32;
            let mut 型 = REG_VALUE_TYPE::default();
            let r = RegQueryValueExW(
                h,
                &HSTRING::from("CurrentBuildNumber"),
                None,
                Some(&mut 型),
                Some(buf.as_mut_ptr() as *mut u8),
                Some(&mut 长),
            );
            let _ = RegCloseKey(h);
            if r.is_err() {
                return 0;
            }
            let n = (长 as usize / 2).min(buf.len());
            String::from_utf16_lossy(&buf[..n])
                .trim_matches('\0')
                .trim()
                .parse()
                .unwrap_or(0)
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 系统build_可调用不崩溃() {

        let _: u32 = 系统build();
    }
}