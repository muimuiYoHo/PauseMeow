//! 系统主题喵 读 Windows「应用使用浅色主题」偏好，供外观轴的「跟随系统」使用。
//!
//! 读的是 HKCU\\Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize 下的
//! AppsUseLightTheme（DWORD，1 = 浅色，0 = 深色）。为什么不挂 WM_SETTINGCHANGE：
//! 监听它要再挂一层窗口过程，而 tao 自己的窗口过程不能被顶掉（之前做标题栏按钮踩过这个坑）；
//! 改注册表读轮询（2 秒）代价极小，主题切换慢两秒无感，稳定性优先。
//!
//! 本模块属于平台层（唯一允许直接调 Windows API 的地方）。

#![cfg(windows)]

/// 系统当前是否深色。
///
/// 返回 None 表示读不到（键不存在 / 权限异常 / 旧系统）：调用方应按浅色兜底，
/// 因为深色是「更强的主张」，读不到系统偏好时不该强行猜深色。
pub fn 系统是深色() -> Option<bool> {
    use windows::core::HSTRING;
    use windows::Win32::System::Registry::*;

    unsafe {
        let mut 键 = HKEY::default();
        if RegOpenKeyExW(
            HKEY_CURRENT_USER,
            &HSTRING::from("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize"),
            Some(0),
            KEY_READ,
            &mut 键,
        )
        .is_err()
        {
            return None;
        }

        let mut 值: u32 = 0;
        let mut 长度 = std::mem::size_of::<u32>() as u32;
        let mut 类型 = REG_VALUE_TYPE::default();
        let 结果 = RegQueryValueExW(
            键,
            &HSTRING::from("AppsUseLightTheme"),
            None,
            Some(&mut 类型),
            Some(&mut 值 as *mut u32 as *mut u8),
            Some(&mut 长度),
        );
        let _ = RegCloseKey(键);

        if 结果.is_err() || 长度 < 4 {
            return None;
        }
        Some(值 == 0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 能调用、不 panic；返回值允许是 None（非 Windows 环境或读不到）
    #[test]
    fn 系统是深色_可调用不崩溃() {
        let _ = 系统是深色();
    }
}
