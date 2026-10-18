//! 系统通知（Windows 通知中心）—— 与日志**共用信息码机制**。
//!
//! # 用途纪律（用户定案 2026-10-18）
//! 只用于**重要到值得打断用户注意力**的事件。当前仅两处：
//! * `Info-Data-012` 分析完成
//! * `Info-Export-001` 导出完成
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
    crate::log::记(码, 参, true);
    if std::env::var_os("ZT_NO_NOTIFY").is_some() {
        return;
    }
    let 文本 = crate::log::文案(码, 参);
    if let Err(e) = 弹(&文本) {
        crate::log::记(crate::log::码::通知_发送失败, &[&e], false);
    }
}

/// 应用用户模型 ID —— 未打包 exe 的 toast 归户口。
pub const AUMID: &str = "Miao.PauseMeow";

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

    let doc = XmlDocument::new().map_err(|e| format!("XmlDocument 创建失败：{e}"))?;
    let xml = format!(
        "<toast><visual><binding template=\"ToastGeneric\"><text>暂停喵</text><text>{}</text></binding></visual></toast>",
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
