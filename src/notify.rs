//! 系统通知（Windows 通知中心）—— 与日志**共用信息码机制**。
//!
//! # 用途纪律（用户定案 2026-10-18）
//! 只用于**重要到值得打断用户注意力**的事件。当前三处：
//! * `Info-Data-012` 分析完成
//! * `Info-Export-001` 导出完成
//! * `Warn-Data-005` 打开存档时源视频找不到了（用户定 2026-10-19）
//! 其余一切走普通日志（[`crate::log::记`]）——**不要**随便加通知。
//!
//! # 行为
//! * [`通知`]：① 照常记日志（同码同文案，含 UI 面板）；② 弹一条 Windows toast；
//! * 文案**复用 [`crate::log::文案`]** —— 同一码，日志与通知一字不差（对照 debug 方便）；
//! * 发送失败**不静默**：落 `Warn-Notify-001`（带原因），主流程不受影响；
//! * `ZT_NO_NOTIFY=1` → 只记日志不弹（批量跑 / 调试用）。
//!
//! # 实现注
//! * toast 走 windows-rs（0.62.2 本就在依赖树里 —— 体积实测 ≈ 0，见 10-18 评估）；
//! * AUMID = [`AUMID`]（`SetCurrentProcessExplicitAppUserModelID`）。

/// 发一条**系统通知**（同时照常记日志）。用途纪律见模块头注。
pub fn 通知(码: &str, 参: &[&str]) {
    crate::log::记日志(码, 参, true);
    if 静音() {
        // **抑制也要留痕**：2026-10-19 排查「没看到通知」时，`ZT_NO_NOTIFY=0`
        // 被 `is_some()` 误判成静音 —— 现场没有任何痕迹，白查一轮。
        let v = std::env::var("ZT_NO_NOTIFY").unwrap_or_default();
        crate::log::记日志(crate::log::码::通知_已抑制, &[&v], false);
        return;
    }
    let 文本 = crate::log::文案(码, 参);
    if let Err(e) = 弹(&文本) {
        crate::log::记日志(crate::log::码::通知_发送失败, &[&e], false);
    }
}

/// `ZT_NO_NOTIFY` 是否要求静音。
///
/// **只有「真」才算静音**：`1/true/on/yes`（以及不带值的空串）。
/// `0/false/off/no` 一律视为**开**——`is_some()` 会把 `ZT_NO_NOTIFY=0`
/// 也当静音，这个坑 2026-10-19 真踩过一次。
fn 静音() -> bool {
    match std::env::var("ZT_NO_NOTIFY") {
        Ok(v) => {
            let v = v.trim().to_ascii_lowercase();
            !matches!(v.as_str(), "" | "0" | "false" | "off" | "no" | "n")
        }
        Err(_) => false,
    }
}

/// 应用用户模型 ID —— 未打包 exe 的 toast 归户口。
pub const AUMID: &str = "暂停喵";

/// 确保 AUMID 已被 Windows 认识（**toast 能不能显示的关键**）。
///
/// 未打包的 exe 光有 `SetCurrentProcessExplicitAppUserModelID` **不够**：
/// Windows 找不到这个 AUMID 的"户口"时，`Show()` 照样返回成功，
/// 但通知**静默丢弃**——2026-10-18 的探针就是这个情况（API 全绿、桌面没弹）。
///
/// 户口写在两处（都是 HKCU，不需要管理员）：
/// * `Software\\Classes\\AppUserModelId\\<AUMID>` —— 显示名 / 图标 / 允许出现在设置里；
/// * `...\\Notifications\\Settings\\<AUMID>` —— 显式 Enable（部分系统上默认是关）。
///
/// 只在进程内做一次（`Once`）；失败不致命（照旧尝试弹，失败另有留痕）。
#[cfg(windows)]
pub fn 确保注册() {
    use std::sync::Once;
    static 一次: Once = Once::new();
    一次.call_once(|| {
        if let Err(e) = 写户口() {
            crate::log::记日志(crate::log::码::通知_发送失败, &[&format!("AUMID 注册失败：{e}")], false);
        }
    });
}

#[cfg(not(windows))]
pub fn 确保注册() {}

/// 应用图标（PNG）—— 编译进二进制，首次运行落到「依赖/图标/」给 toast / 设置页用。
///
/// 为什么不用 exe 的 PE 图标：`AppUserModelId\IconUri` 只认图片文件路径，
/// 指 exe 时 Windows 找不到图像 → 通知**有字没图**（2026-10-19 用户实测）。
#[cfg(windows)]
const 图标PNG: &[u8] = include_bytes!("../assets/icon.png");

/// 把图标写到 `依赖/图标/暂停喵.png`，返回路径。已有同尺寸就跳过写入。
#[cfg(windows)]
fn 确保图标文件() -> Result<String, String> {
    let 目录 = crate::engine::ffmpeg_setup::依赖目录().join("图标");
    let 路径 = 目录.join("暂停喵.png");
    let 需要写 = match std::fs::metadata(&路径) {
        Ok(m) => m.len() != 图标PNG.len() as u64,
        Err(_) => true,
    };
    if 需要写 {
        std::fs::create_dir_all(&目录).map_err(|e| format!("建图标目录失败：{e}"))?;
        std::fs::write(&路径, 图标PNG).map_err(|e| format!("写图标失败：{e}"))?;
    }
    Ok(路径.to_string_lossy().to_string())
}

#[cfg(windows)]
fn 写户口() -> Result<(), String> {
    use windows::core::{HSTRING, PCWSTR};
    use windows::Win32::System::Registry::*;

    fn 写(路径: &str, 名: &str, 类型: REG_VALUE_TYPE, 数据: &[u8]) -> Result<(), String> {
        unsafe {
            let mut h = HKEY::default();
            let mut 处置 = REG_CREATE_KEY_DISPOSITION::default();
            let rc = RegCreateKeyExW(
                HKEY_CURRENT_USER,
                &HSTRING::from(路径),
                None,
                PCWSTR::null(),
                REG_OPTION_NON_VOLATILE,
                KEY_WRITE,
                None,
                &mut h,
                Some(&mut 处置),
            );
            if rc.is_err() {
                return Err(format!("建键 {路径} 失败：{rc:?}"));
            }
            let 值名 = HSTRING::from(名);
            let rc = RegSetValueExW(h, &值名, Some(0), 类型, Some(数据));
            let _ = RegCloseKey(h);
            if rc.is_err() {
                return Err(format!("写值 {名} 失败：{rc:?}"));
            }
        }
        Ok(())
    }

    fn 文本(s: &str) -> Vec<u8> {
        let mut v: Vec<u16> = s.encode_utf16().collect();
        v.push(0);
        v.iter().flat_map(|u| u.to_le_bytes()).collect()
    }
    const 整数: u32 = 1;

    // 图标：`IconUri` 要的是**图片文件**（.png），指 exe 是不认的（2026-10-19 实测：
    // 通知有标题没图标）。把内嵌的 PNG 落到「依赖/图标/」再指过去。
    let 图标 = 确保图标文件().unwrap_or_default();
    let exe = std::env::current_exe()
        .map(|p| p.to_string_lossy().to_string())
        .unwrap_or_default();

    let 甲 = format!("Software\\Classes\\AppUserModelId\\{AUMID}");
    写(&甲, "DisplayName", REG_SZ, &文本("暂停喵"))?;
    let 图形 = if 图标.is_empty() { exe } else { 图标 };
    if !图形.is_empty() {
        写(&甲, "IconUri", REG_SZ, &文本(&图形))?;
    }
    写(&甲, "ShowInSettings", REG_DWORD, &整数.to_le_bytes())?;

    let 乙 = format!(
        "Software\\Microsoft\\Windows\\CurrentVersion\\Notifications\\Settings\\{AUMID}"
    );
    写(&乙, "Enabled", REG_DWORD, &整数.to_le_bytes())?;
    写(&乙, "ShowInActionCenter", REG_DWORD, &整数.to_le_bytes())?;
    Ok(())
}

#[cfg(windows)]
fn 弹(正文: &str) -> Result<(), String> {
    use windows::core::{HSTRING, PCWSTR};
    use windows::Data::Xml::Dom::XmlDocument;
    use windows::UI::Notifications::{ToastNotification, ToastNotificationManager};
    use windows::Win32::UI::Shell::SetCurrentProcessExplicitAppUserModelID;

    // AUMID（设一次；重复设无成本；失败不致命）
    let id = HSTRING::from(AUMID);
    unsafe {
        let _ = SetCurrentProcessExplicitAppUserModelID(PCWSTR(id.as_ptr()));
    }
    // 户口（没有它 Show() 会成功但桌面什么都不弹）
    确保注册();

    let doc = XmlDocument::new().map_err(|e| format!("XmlDocument 创建失败：{e}"))?;
    // 只留一条正文：标题由系统从 AUMID（= 暂停喵）取，重复写一遍会变成两行一样的字
    let xml = format!(
        "<toast><visual><binding template=\"ToastGeneric\"><text>{}</text></binding></visual></toast>",
        转义(正文)
    );
    doc.LoadXml(&HSTRING::from(xml))
        .map_err(|e| format!("模板加载失败：{e}"))?;
    let t = ToastNotification::CreateToastNotification(&doc)
        .map_err(|e| format!("toast 创建失败：{e}"))?;
    let n = ToastNotificationManager::CreateToastNotifierWithId(&HSTRING::from(AUMID))
        .map_err(|e| format!("notifier 创建失败：{e}"))?;
    n.Show(&t).map_err(|e| format!("展示失败：{e}"))
}

#[cfg(not(windows))]
fn 弹(_正文: &str) -> Result<(), String> {
    Err("非 Windows 平台不支持系统通知".into())
}

/// toast 正文进 XML 前的转义（路径里可能有 `&` —— 不转义整条会解析失败）。
fn 转义(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}
