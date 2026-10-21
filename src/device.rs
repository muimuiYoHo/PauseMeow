//! 设备信息采集（2026-10-20）：给日志 / 诊断 / 参数建议用。
//!
//! # 铁律：不起外部进程
//!
//! 项目里所有硬件/系统信息都走**注册表 + Win32 API**（`wmic`/`powershell` 那套太慢，
//! 而且打包出去可能被安全软件拦）。
//!
//! # 采集什么
//!
//! * CPU 型号（注册表 `ProcessorNameString`）+ 逻辑核心数
//! * 物理内存（`GlobalMemoryStatusEx`）
//! * 显卡名称（注册表 `DriverDesc`，取枚举到的第一块）
//! * 系统 build（复用 [`crate::platform::系统build`]）
//!
//! 全部**只采一次**（`OnceLock` 缓存），之后 `采集设备信息()` 直接拿引用。

use std::sync::OnceLock;

#[derive(Clone, Default)]
pub struct 设备信息 {
    pub cpu型号: String,
    pub cpu核心: usize,
    pub 内存MB: u64,
    /// 第一块显卡（多卡时只取枚举顺序的第一块）
    pub gpu名称: String,
    /// 独显显存（第一块有 qwMemorySize 的卡的 GB）
    pub 显存GB: u64,
    pub 系统build: u32,
    /// 系统版本（`Windows 11 Pro 24H2`）
    pub 系统版本: String,
    /// 收集所有屏幕分辨率（`2560x1600 + 1920x1080`）
    pub 屏幕: String,
}

/// 采集（首次调用真的去读，之后走缓存）。
pub fn 采集设备信息() -> &'static 设备信息 {
    static 缓: OnceLock<设备信息> = OnceLock::new();
    缓.get_or_init(|| 设备信息 {
        cpu型号: 读取注册表字符串(
            r"HARDWARE\DESCRIPTION\System\CentralProcessor\0",
            "ProcessorNameString",
        ),
        cpu核心: std::thread::available_parallelism()
            .map(|n| n.get())
            .unwrap_or(0),
        内存MB: 读取物理内存MB(),
        gpu名称: 收集所有GPU(),
        显存GB: 读取显存GB(),
        系统版本: 读取系统版本(),
        屏幕: 收集所有屏幕(),
        系统build: crate::platform::系统build(),
    })
}

/// 拼成一条给人看/给日志用的文本。
pub fn 拼装设备信息行(设: &设备信息) -> String {
    let 核 = if 设.cpu核心 == 0 {
        "?".to_string()
    } else {
        设.cpu核心.to_string()
    };
    let 存 = if 设.内存MB == 0 {
        "?".to_string()
    } else {
        format!("{} GB", 设.内存MB / 1024)
    };
    let 卡 = if 设.gpu名称.is_empty() {
        "?".to_string()
    } else {
        设.gpu名称.clone()
    };
    let 显 = if 设.显存GB == 0 {
        String::new()
    } else {
        format!("（{} GB）", 设.显存GB)
    };
    let 屏 = if 设.屏幕.is_empty() {
        "?".to_string()
    } else {
        设.屏幕.clone()
    };
    format!(
        "{} · {} 核 · 内存 {} · GPU {}{} · 屏幕 {} · {} · Build {}",
        设.cpu型号.trim(),
        核,
        存,
        卡,
        显,
        屏,
        设.系统版本,
        设.系统build
    )
}

/// 枚举所有显卡（注册表 `Class\{显卡类}\0000..0003` 的 `DriverDesc`）。
///
/// 只取 `\0000` 会**只拿到核显**（Intel UHD），独显（NVIDIA）通常在 `\0001`。
pub fn 收集所有GPU() -> String {
    let mut 名: Vec<String> = Vec::new();
    for i in 0..4 {
        let 路径 = format!(
            r"SYSTEM\CurrentControlSet\Control\Class\{{4d36e968-e325-11ce-bfc1-08002be10318}}\{i:04}"
        );
        let n = 读取注册表字符串(&路径, "DriverDesc");
        if !n.is_empty() && !名.contains(&n) {
            名.push(n);
        }
    }
    名.join(" + ")
}

/// 显存（GB）：`Class\{显卡}\NNNN\HardwareInformation` 的 `qwMemorySize`（QWORD）。
pub fn 读取显存GB() -> u64 {
    for i in 0..4 {
        let 键 = format!(
            r"SYSTEM\CurrentControlSet\Control\Class\{{4d36e968-e325-11ce-bfc1-08002be10318}}\{i:04}"
        );
        // ⚠️ `HardwareInformation.qwMemorySize` 是**值名**（带点），不是子键
        let 字节 = 读取注册表QWORD值(&键, "HardwareInformation.qwMemorySize");
        if 字节 > 0 {
            return 字节 / (1024 * 1024 * 1024);
        }
    }
    0
}

/// 系统版本：`ProductName` + `DisplayVersion`。
pub fn 读取系统版本() -> String {
    let 键 = r"SOFTWARE\Microsoft\Windows NT\CurrentVersion";
    let mut 名 = 读取注册表字符串(键, "ProductName");
    // ⚠️ Win11 的 `ProductName` 注册表里**仍然写着 "Windows 10"**（微软自己的遗留），
    // 按 build 号改回来。
    if crate::platform::系统build() >= 22000 && 名.contains("Windows 10") {
        名 = 名.replace("Windows 10", "Windows 11");
    }
    let 版 = 读取注册表字符串(键, "DisplayVersion");
    if 名.is_empty() && 版.is_empty() {
        "?".to_string()
    } else if 版.is_empty() {
        名
    } else if 名.is_empty() {
        版
    } else {
        format!("{名} {版}")
    }
}

/// 收集所有屏幕分辨率。
#[cfg(windows)]
pub fn 收集所有屏幕() -> String {
    use windows::core::BOOL;
    use windows::Win32::Foundation::{LPARAM, RECT, TRUE};
    use windows::Win32::Graphics::Gdi::{
        EnumDisplayMonitors, GetMonitorInfoW, HDC, HMONITOR, MONITORINFO,
    };
    unsafe extern "system" fn 回调(h: HMONITOR, _: HDC, _: *mut RECT, l: LPARAM) -> BOOL {
        let 列 = unsafe { &mut *(l.0 as *mut Vec<String>) };
        let mut 信 = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        if unsafe { GetMonitorInfoW(h, &mut 信) }.as_bool() {
            let r = 信.rcMonitor;
            列.push(format!("{}x{}", r.right - r.left, r.bottom - r.top));
        }
        TRUE
    }
    let mut 列: Vec<String> = Vec::new();
    unsafe {
        let _ = EnumDisplayMonitors(None, None, Some(回调), LPARAM(&mut 列 as *mut _ as isize));
    }
    列.join(" + ")
}

#[cfg(not(windows))]
pub fn 收集所有屏幕() -> String {
    String::new()
}

// ══════════════════════ 底层 ══════════════════════

#[cfg(windows)]
fn 读取注册表字符串(路径: &str, 值名: &str) -> String {
    use windows::core::HSTRING;
    use windows::Win32::System::Registry::*;
    unsafe {
        let mut h = HKEY::default();
        if RegOpenKeyExW(
            HKEY_LOCAL_MACHINE,
            &HSTRING::from(路径),
            Some(0),
            KEY_READ,
            &mut h,
        )
        .is_err()
        {
            return String::new();
        }
        let mut buf = [0u16; 256];
        let mut 长 = (buf.len() * 2) as u32;
        let mut 型 = REG_VALUE_TYPE::default();
        let r = RegQueryValueExW(
            h,
            &HSTRING::from(值名),
            None,
            Some(&mut 型),
            Some(buf.as_mut_ptr() as *mut u8),
            Some(&mut 长),
        );
        let _ = RegCloseKey(h);
        if r.is_err() {
            return String::new();
        }
        let n = (长 as usize / 2).min(buf.len());
        String::from_utf16_lossy(&buf[..n])
            .trim_matches('\0')
            .trim()
            .to_string()
    }
}

/// 读 REG_QWORD（8 字节）。
#[cfg(windows)]
fn 读取注册表QWORD值(路径: &str, 值名: &str) -> u64 {
    use windows::core::HSTRING;
    use windows::Win32::System::Registry::*;
    unsafe {
        let mut h = HKEY::default();
        if RegOpenKeyExW(
            HKEY_LOCAL_MACHINE,
            &HSTRING::from(路径),
            Some(0),
            KEY_READ,
            &mut h,
        )
        .is_err()
        {
            return 0;
        }
        let mut 值: u64 = 0;
        let mut 长 = 8u32;
        let mut 型 = REG_VALUE_TYPE::default();
        let r = RegQueryValueExW(
            h,
            &HSTRING::from(值名),
            None,
            Some(&mut 型),
            Some(&mut 值 as *mut u64 as *mut u8),
            Some(&mut 长),
        );
        let _ = RegCloseKey(h);
        if r.is_err() || 长 != 8 {
            return 0;
        }
        值
    }
}

#[cfg(not(windows))]
fn 读取注册表QWORD值(_路径: &str, _值名: &str) -> u64 {
    0
}

#[cfg(windows)]
fn 读取物理内存MB() -> u64 {
    use windows::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
    unsafe {
        let mut 状 = MEMORYSTATUSEX {
            dwLength: std::mem::size_of::<MEMORYSTATUSEX>() as u32,
            ..Default::default()
        };
        if GlobalMemoryStatusEx(&mut 状).is_err() {
            return 0;
        }
        状.ullTotalPhys / (1024 * 1024)
    }
}

#[cfg(not(windows))]
fn 读取注册表字符串(_路径: &str, _值名: &str) -> String {
    String::new()
}

#[cfg(not(windows))]
fn 读取物理内存MB() -> u64 {
    0
}

#[cfg(test)]
mod tests {
    use super::*;

    fn 样例设备() -> 设备信息 {
        设备信息 {
            cpu型号: "Intel Core i9-14900HX".into(),
            cpu核心: 24,
            内存MB: 32 * 1024,
            gpu名称: "NVIDIA GeForce RTX 4060 Laptop GPU".into(),
            显存GB: 8,
            系统build: 22631,
            系统版本: "Windows 11 Pro 24H2".into(),
            屏幕: "2560x1600 + 1920x1080".into(),
        }
    }

    #[test]
    fn 拼装设备信息行_含关键字段() {
        let 行 = 拼装设备信息行(&样例设备());
        assert!(行.contains("i9-14900HX"), "{行}");
        assert!(行.contains("24 核"), "{行}");
        assert!(行.contains("32 GB"), "{行}");
        assert!(行.contains("RTX 4060"), "{行}");
        assert!(行.contains("（8 GB）"), "显存应带括号标注：{行}");
        assert!(行.contains("2560x1600"), "{行}");
        assert!(行.contains("Windows 11 Pro 24H2"), "{行}");
        assert!(行.contains("Build 22631"), "{行}");
    }

    #[test]
    fn 拼装设备信息行_缺数据用占位符不崩溃() {
        let 行 = 拼装设备信息行(&设备信息::default());
        assert!(行.contains("? 核"), "{行}");
        assert!(行.contains("内存 ?"), "{行}");
        assert!(行.contains("GPU ?"), "{行}");
        assert!(行.contains("屏幕 ?"), "{行}");
        assert!(!行.contains("（0 GB）"), "显存 0 不该显示：{行}");
    }
}
