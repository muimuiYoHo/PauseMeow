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
//! * 系统 build（复用 [`crate::acrylic::系统build`]）
//!
//! 全部**只采一次**（`OnceLock` 缓存），之后 `采集()` 直接拿引用。

use std::sync::OnceLock;

#[derive(Clone, Default)]
pub struct 设备信息 {
    pub cpu型号: String,
    pub cpu核心: usize,
    pub 内存MB: u64,
    /// 第一块显卡（多卡时只取枚举顺序的第一块）
    pub gpu名称: String,
    pub 系统build: u32,
}

/// 采集（首次调用真的去读，之后走缓存）。
pub fn 采集() -> &'static 设备信息 {
    static 缓: OnceLock<设备信息> = OnceLock::new();
    缓.get_or_init(|| 设备信息 {
        cpu型号: 注_读串(
            r"HARDWARE\DESCRIPTION\System\CentralProcessor\0",
            "ProcessorNameString",
        ),
        cpu核心: std::thread::available_parallelism()
            .map(|n| n.get())
            .unwrap_or(0),
        内存MB: 物理内存MB(),
        gpu名称: 所有gpu(),
        系统build: crate::acrylic::系统build(),
    })
}

/// 拼成一条给人看/给日志用的文本。
pub fn 一行(设: &设备信息) -> String {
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
    format!(
        "{} · {} 核 · 内存 {} · GPU {} · Build {}",
        设.cpu型号.trim(),
        核,
        存,
        卡,
        设.系统build
    )
}

/// 枚举所有显卡（注册表 `Class\{显卡类}\0000..0003` 的 `DriverDesc`）。
///
/// 只取 `\0000` 会**只拿到核显**（Intel UHD），独显（NVIDIA）通常在 `\0001`。
pub fn 所有gpu() -> String {
    let mut 名: Vec<String> = Vec::new();
    for i in 0..4 {
        let 路径 = format!(
            r"SYSTEM\CurrentControlSet\Control\Class\{{4d36e968-e325-11ce-bfc1-08002be10318}}\{i:04}"
        );
        let n = 注_读串(&路径, "DriverDesc");
        if !n.is_empty() && !名.contains(&n) {
            名.push(n);
        }
    }
    名.join(" + ")
}

// ══════════════════════ 底层 ══════════════════════

#[cfg(windows)]
fn 注_读串(路径: &str, 值名: &str) -> String {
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

#[cfg(windows)]
fn 物理内存MB() -> u64 {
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
fn 注_读串(_路径: &str, _值名: &str) -> String {
    String::new()
}

#[cfg(not(windows))]
fn 物理内存MB() -> u64 {
    0
}
