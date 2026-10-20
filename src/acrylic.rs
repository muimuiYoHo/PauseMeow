//! 原生窗口效果（2026-10-19）：给「新建项目」子窗口开**系统亚克力**。
//!
//! # 为什么必须开独立窗口
//!
//! egui 的 `Window` 只是画在主画布上的一块区域（没有 HWND），而亚克力是
//! DWM 对**窗口**做的合成效果 —— 所以只能走 `show_viewport_deferred`
//! （真·第二个系统窗口），再对它调 DWM。
//!
//! # 支持的版本
//!
//! * **Win11 22H2+**：`DWMWA_SYSTEMBACKDROP_TYPE = 38`，值 `3` = Acrylic
//!   （`DWMSBT_TRANSIENTWINDOW`）。
//! * 更老的系统：这里直接返回 Err，调用方回退成纯色背景（不闪不黑）。
//!
//! # 怎么找到那个窗口
//!
//! egui 不把 HWND 交出来，所以用 `EnumWindows` 扫一遍：**同进程 + 标题相等**
//! 的那个顶层窗口就是它。标题来自 `ui_text`（窗口标题必须唯一）。
//!
//! ⚠️ 亚克力模糊的是**该窗口 z 序之下的内容** —— 也就是主窗口画面。
//! 所以下面的 UI 要留透明（不铺底色），否则糊不糊都看不见。

/// 给标题为 `标题` 的本进程顶层窗口开亚克力。
///
/// 失败不致命：调用方保留纯色背景即可。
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
        /// 回调里置位；用静态是因为 `EnumWindows` 只给 `LPARAM`
        找到: Option<HWND>,
    }

    unsafe extern "system" fn 回调(hwnd: HWND, l: LPARAM) -> BOOL {
        // SAFETY: 调用方保证 l 指向一个活着的 `找窗`
        let s = unsafe { &mut *(l.0 as *mut 找窗) };
        let mut 进程 = 0u32;
        unsafe {
            GetWindowThreadProcessId(hwnd, Some(&mut 进程));
        }
        if 进程 != s.pid {
            return BOOL(1); // 继续找
        }
        let mut buf = [0u16; 512];
        let n = unsafe { GetWindowTextW(hwnd, &mut buf) };
        if n > 0 && buf[..n as usize] == s.标题[..] {
            s.找到 = Some(hwnd);
            return BOOL(0); // 找到就停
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

    // DWMWA_SYSTEMBACKDROP_TYPE = 38；DWMSBT_TRANSIENTWINDOW = 3（Acrylic）
    const DWMWA_SYSTEMBACKDROP_TYPE: DWMWINDOWATTRIBUTE = DWMWINDOWATTRIBUTE(38);
    const DWMSBT_MAINWINDOW: i32 = 2; // Mica（主窗口用，性能更好更含蓄）
    const DWMSBT_TRANSIENTWINDOW: i32 = 3; // Acrylic（小窗用）
    // DWMWA_WINDOW_CORNER_PREFERENCE = 33；DWMWCP_ROUND = 2
    const DWMWA_WINDOW_CORNER_PREFERENCE: DWMWINDOWATTRIBUTE = DWMWINDOWATTRIBUTE(33);
    const DWMWCP_ROUND: i32 = 2;
    // DWMWA_USE_IMMERSIVE_DARK_MODE = 20（标题栏跟随应用的深浅色）
    const DWMWA_USE_IMMERSIVE_DARK_MODE: DWMWINDOWATTRIBUTE = DWMWINDOWATTRIBUTE(20);

    // ── 按系统分流（用户 2026-10-20：区分 Win10 高斯 / Win11 亚克力）──
    // Win11（build ≥ 22000）：DWM 的 backdrop 材质。主窗口 Mica、小窗 Acrylic。
    //   ⚠️ Mica 在 layered 窗口上不生效 —— 主窗口实测"面板干没"过，所以**主窗口
    //   也用 Acrylic**（`主窗口` 参数只留给将来非 layered 的场景）。
    // Win10：没有 DWM backdrop，走老的 `SetWindowCompositionAttribute`（高斯）。
    // `强制`：0 = 按系统自动；1 = 强制 Win11 亚克力；2 = 强制 Win10 高斯
    let 用高斯 = 强制 == 2 || (强制 == 0 && 系统build() < 22000);
    if 用高斯 {
        设高斯(hwnd, 深色)?;
        // 圆角/暗色 Win10 不认，直接返回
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

    // 标题栏深浅色跟随应用主题（用户 2026-10-19：亚克力要跟颜色模式走）
    let 深: i32 = if 深色 { 1 } else { 0 };
    let _ = unsafe {
        DwmSetWindowAttribute(
            hwnd,
            DWMWA_USE_IMMERSIVE_DARK_MODE,
            &深 as *const _ as *const _,
            std::mem::size_of::<i32>() as u32,
        )
    };

    // 圆角（Win11 默认就有，这里显式要一下；老系统失败也不管）
    let 圆 = DWMWCP_ROUND;
    let _ = unsafe {
        DwmSetWindowAttribute(
            hwnd,
            DWMWA_WINDOW_CORNER_PREFERENCE,
            &圆 as *const _ as *const _,
            std::mem::size_of::<i32>() as u32,
        )
    };

    // 记一笔"成过" —— 之后不再重试（窗口重建才重来）
    static 已设: AtomicBool = AtomicBool::new(false);
    已设.store(true, Ordering::Relaxed);
    Ok(())
}

#[cfg(not(windows))]
pub fn 设亚克力(_标题: &str, _深色: bool, _主窗口: bool, _强制: u8) -> Result<(), String> {
    Err("只有 Windows 有亚克力".into())
}

/// 关掉亚克力（背景材质设回 NONE）。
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
    let 零: i32 = 0; // DWMSBT_NONE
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

/// Win10 的「高斯模糊」：`SetWindowCompositionAttribute(ACCENT_ENABLE_BLURBEHIND)`。
///
/// 这个 API 从来没进 SDK（`windows` crate 也没有）→ 只能 `GetProcAddress` 摸出来。
#[cfg(windows)]
fn 设高斯(hwnd: windows::Win32::Foundation::HWND, 深色: bool) -> Result<(), String> {
    use windows::core::{HSTRING, PCSTR};
    use windows::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};

    #[repr(C)]
    struct AccentPolicy {
        state: u32,
        flags: u32,
        /// ABGR 色调（0 附近 = 无色；深色给一点点黑、浅色给一点点白）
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
