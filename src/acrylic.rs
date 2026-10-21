//! 窗口磨砂喵 第一帧可能找不到窗口 找不到就再试

#[cfg(windows)]
pub fn 设亚克力(标题: &str, 深色: bool, 主窗口: bool, 强制: u8) -> Result<(), String> {
    use std::sync::atomic::{AtomicBool, Ordering};
    use windows::core::BOOL;
    use windows::Win32::Foundation::{HWND, LPARAM};
    use windows::Win32::Graphics::Dwm::{DwmSetWindowAttribute, DWMWINDOWATTRIBUTE};
    use windows::Win32::UI::WindowsAndMessaging::{
        EnumWindows, GetWindowTextW, GetWindowThreadProcessId,
    };

    struct 找窗 {
        pid: u32,
        标题: Vec<u16>,

        找到: Option<HWND>,
    }

    unsafe extern "system" fn 回调(hwnd: HWND, l: LPARAM) -> BOOL {

        let s = unsafe { &mut *(l.0 as *mut 找窗) };
        let mut 进程 = 0u32;
        unsafe {
            GetWindowThreadProcessId(hwnd, Some(&mut 进程));
        }
        if 进程 != s.pid {
            return BOOL(1);
        }
        let mut buf = [0u16; 512];
        let n = unsafe { GetWindowTextW(hwnd, &mut buf) };
        if n > 0 && buf[..n as usize] == s.标题[..] {
            s.找到 = Some(hwnd);
            return BOOL(0);
        }
        BOOL(1)
    }

    let mut 状 = 找窗 {
        pid: std::process::id(),
        标题: 标题.encode_utf16().collect(),
        找到: None,
    };
    unsafe {
        let _ = EnumWindows(Some(回调), LPARAM(&mut 状 as *mut _ as isize));
    }
    let hwnd = 状
        .找到
        .ok_or_else(|| format!("没找到标题为「{标题}」的本进程窗口（窗口还没建出来？）"))?;

    const DWMWA_SYSTEMBACKDROP_TYPE: DWMWINDOWATTRIBUTE = DWMWINDOWATTRIBUTE(38);
    const DWMSBT_MAINWINDOW: i32 = 2;
    const DWMSBT_TRANSIENTWINDOW: i32 = 3;

    const DWMWA_WINDOW_CORNER_PREFERENCE: DWMWINDOWATTRIBUTE = DWMWINDOWATTRIBUTE(33);
    const DWMWCP_ROUND: i32 = 2;

    const DWMWA_USE_IMMERSIVE_DARK_MODE: DWMWINDOWATTRIBUTE = DWMWINDOWATTRIBUTE(20);

    let 用高斯 = 强制 == 2 || (强制 == 0 && crate::platform::系统build() < 22000);
    if 用高斯 {
        设高斯(hwnd, 深色)?;

        return Ok(());
    }
    let 值 = if 主窗口 {
        DWMSBT_MAINWINDOW
    } else {
        DWMSBT_TRANSIENTWINDOW
    };
    unsafe {
        DwmSetWindowAttribute(
            hwnd,
            DWMWA_SYSTEMBACKDROP_TYPE,
            &值 as *const _ as *const _,
            std::mem::size_of::<i32>() as u32,
        )
    }
    .map_err(|e| format!("DwmSetWindowAttribute(backdrop) 失败：{e}"))?;

    let 深: i32 = if 深色 { 1 } else { 0 };
    let _ = unsafe {
        DwmSetWindowAttribute(
            hwnd,
            DWMWA_USE_IMMERSIVE_DARK_MODE,
            &深 as *const _ as *const _,
            std::mem::size_of::<i32>() as u32,
        )
    };

    let 圆 = DWMWCP_ROUND;
    let _ = unsafe {
        DwmSetWindowAttribute(
            hwnd,
            DWMWA_WINDOW_CORNER_PREFERENCE,
            &圆 as *const _ as *const _,
            std::mem::size_of::<i32>() as u32,
        )
    };

    static 已设: AtomicBool = AtomicBool::new(false);
    已设.store(true, Ordering::Relaxed);
    Ok(())
}

#[cfg(not(windows))]
pub fn 设亚克力(_标题: &str, _深色: bool, _主窗口: bool, _强制: u8) -> Result<(), String> {
    Err("只有 Windows 有亚克力".into())
}

#[cfg(windows)]
pub fn 取消亚克力(标题: &str) -> Result<(), String> {
    use windows::Win32::Foundation::{HWND, LPARAM};
    use windows::Win32::Graphics::Dwm::{DwmSetWindowAttribute, DWMWINDOWATTRIBUTE};
    use windows::Win32::UI::WindowsAndMessaging::{
        EnumWindows, GetWindowTextW, GetWindowThreadProcessId,
    };
    unsafe extern "system" fn 回调(hwnd: HWND, l: LPARAM) -> windows::core::BOOL {
        let s = unsafe { &mut *(l.0 as *mut (u32, Vec<u16>, Option<HWND>)) };
        let mut 进程 = 0u32;
        unsafe {
            GetWindowThreadProcessId(hwnd, Some(&mut 进程));
        }
        if 进程 != s.0 {
            return windows::core::BOOL(1);
        }
        let mut buf = [0u16; 512];
        let n = unsafe { GetWindowTextW(hwnd, &mut buf) };
        if n > 0 && buf[..n as usize] == s.1[..] {
            s.2 = Some(hwnd);
            return windows::core::BOOL(0);
        }
        windows::core::BOOL(1)
    }
    let mut 状 = (std::process::id(), 标题.encode_utf16().collect::<Vec<u16>>(), None);
    unsafe {
        let _ = EnumWindows(Some(回调), LPARAM(&mut 状 as *mut _ as isize));
    }
    let hwnd = 状.2.ok_or_else(|| format!("没找到「{标题}」窗口"))?;
    let 零: i32 = 0;
    unsafe {
        DwmSetWindowAttribute(
            hwnd,
            DWMWINDOWATTRIBUTE(38),
            &零 as *const _ as *const _,
            4,
        )
    }
    .map_err(|e| format!("取消亚克力失败：{e}"))
}

#[cfg(not(windows))]
pub fn 取消亚克力(_标题: &str) -> Result<(), String> {
    Err("只有 Windows".into())
}

#[cfg(windows)]
fn 设高斯(hwnd: windows::Win32::Foundation::HWND, 深色: bool) -> Result<(), String> {
    use windows::core::{HSTRING, PCSTR};
    use windows::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};

    #[repr(C)]
    struct AccentPolicy {
        state: u32,
        flags: u32,

        gradient: u32,
        anim: u32,
    }
    #[repr(C)]
    struct 数据 {
        attr: u32,
        data: *mut core::ffi::c_void,
        size: usize,
    }
    const ACCENT_ENABLE_BLURBEHIND: u32 = 3;
    const WCA_ACCENT_POLICY: u32 = 19;

    unsafe {
        let 库 =
            LoadLibraryW(&HSTRING::from("user32.dll")).map_err(|e| format!("载入 user32：{e}"))?;
        let 地 = GetProcAddress(库, PCSTR(b"SetWindowCompositionAttribute\0".as_ptr()))
            .ok_or_else(|| "SetWindowCompositionAttribute 不存在".to_string())?;
        let 函: unsafe extern "system" fn(
            windows::Win32::Foundation::HWND,
            *mut 数据,
        ) -> i32 = std::mem::transmute(地);
        let mut 策 = AccentPolicy {
            state: ACCENT_ENABLE_BLURBEHIND,
            flags: 0,
            gradient: if 深色 { 0x40000000 } else { 0x40FF_FFFF },
            anim: 0,
        };
        let mut d = 数据 {
            attr: WCA_ACCENT_POLICY,
            data: &mut 策 as *mut _ as *mut core::ffi::c_void,
            size: std::mem::size_of::<AccentPolicy>(),
        };
        if 函(hwnd, &mut d) == 0 {
            return Err("SetWindowCompositionAttribute 返回 0".into());
        }
    }
    Ok(())
}
