//! 操作系统/平台能力（非 UI、非业务）。
//!
//! 为什么独立成模块（2026-10-21 架构整理）：
//! * 「系统 build 号」是平台信息，原来放在 `acrylic`（窗口效果 = UI 基础设施）；
//!   而 `device`（信息采集服务）要用它 —— 变成数据服务依赖窗口效果模块，方向不对。
//! * 现在 acrylic 与 device 都依赖 `platform`，谁也不再依赖 UI 模块。

/// 系统 build 号（Win11 = 22000+）。读注册表 `CurrentBuildNumber`，缓一次。
///
/// 为什么不用 `GetVersionEx`：Win8.1 起没做兼容声明就返回 6.2（假的）；
/// 注册表这个值最省事。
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
        // 真实值随机器不同（Win10=19045 / Win11=22000+），这里只保证接口可调用、不崩。
        let _: u32 = 系统build();
    }
}
