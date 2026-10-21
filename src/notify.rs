//! 系统通知（Windows 通知中心）—— 与日志**共用信息码**：同一份文案既进日志也进 toast。
//!
//! # 用途纪律（用户定案 2026-10-18）
//! 只用于**重要到值得打断用户注意力**的事件。当前三处：
//! * `Info-Data-012` 分析完成
//! * `Info-Export-001` 导出完成
//! * `Warn-Data-005` 打开存档时源视频找不到了（用户定 2026-10-19）
//! 其余一切走普通日志（[`crate::log::记日志`]）——**不要**随便加通知。
//!
//! # 行为
//! * [`发送系统通知`]：① 照常记日志（同码同文案，含 UI 面板）；② 弹一条 Windows toast；
//! * 文案由**调用方拼好传进来**（日志与通知一字不差，对照 debug 方便）；
//! * 发送失败**不静默**：落 `Warn-Notify-001`（带原因），主流程不受影响；
//! * `ZT_NO_NOTIFY=1` → 只记日志不弹（批量跑 / 调试用），抑制也留痕 `Info-Notify-001`。
//!
//! # 实现注
//! * toast 走 windows-rs（0.62.2 本就在依赖树里 —— 体积实测 ≈ 0，见 10-18 评估）；
//! * AUMID = [`AUMID`]（`SetCurrentProcessExplicitAppUserModelID`）。

/// 发一条**系统通知**（同时照常记日志）。用途纪律见模块头注。
///
/// `信息码` 和 `通知文本` 都由调用方给：日志与 toast 用同一份文本。
use crate::log_codes as 码;

pub fn 发送系统通知(信息码: &str, 附加文本: impl Into<String>) {
    // 固定文案在码表里（与日志同一份），这里只接调用方拼好的动态部分
    let 通知文本 = 码::拼装日志文本(信息码, 附加文本.into().as_str());
    crate::log::记日志(信息码, &通知文本);
    if 检查通知已静音() {
        // **抑制也要留痕**：2026-10-19 排查「没看到通知」时，`ZT_NO_NOTIFY=0`
        // 被 `is_some()` 误判成静音 —— 现场没有任何痕迹，白查一轮。
        let 环境变量值 = std::env::var("ZT_NO_NOTIFY").unwrap_or_default();
        码::静默记日志(码::通知被抑制, format!("通知被 ZT_NO_NOTIFY={环境变量值} 抑制（只记了日志）"), );
        return;
    }
    if let Err(失败原因) = 弹出系统通知(&通知文本) {
        码::静默记日志(码::通知发送失败, format!("系统通知发送失败（{失败原因}）——不影响主流程"), );
    }
}

/// `ZT_NO_NOTIFY` 是否要求静音。
///
/// **只有「真」才算静音**：`1/true/on/yes`（以及不带值的空串）。
/// `0/false/off/no` 一律视为**开**——`is_some()` 会把 `ZT_NO_NOTIFY=0`
/// 也当静音，这个坑 2026-10-19 真踩过一次。
fn 检查通知已静音() -> bool {
    match std::env::var("ZT_NO_NOTIFY") {
        Ok(环境变量值) => {
            let 归一值 = 环境变量值.trim().to_ascii_lowercase();
            !matches!(归一值.as_str(), "" | "0" | "false" | "off" | "no" | "n")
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
pub fn 确保通知已注册() {
    use std::sync::Once;
    static 注册一次: Once = Once::new();
    注册一次.call_once(|| {
        if let Err(注册失败原因) = 写入通知户口注册表() {
            码::静默记日志(码::通知发送失败, format!("系统通知户口注册失败：{注册失败原因}"), );
        }
    });
}

/// 非发货平台：没有通知中心，什么都不用注册。
#[cfg(not(windows))]
pub fn 确保通知已注册() {}

/// 应用图标（PNG）—— 编译进二进制，首次运行落到「依赖/图标/」给 toast / 设置页用。
///
/// 为什么不用 exe 的 PE 图标：`AppUserModelId\\IconUri` 只认图片文件路径，
/// 指 exe 时 Windows 找不到图像 → 通知**有字没图**（2026-10-19 用户实测）。
#[cfg(windows)]
const 图标PNG: &[u8] = include_bytes!("../assets/icon.png");

/// 把图标写到 `依赖/图标/暂停喵.png`，返回路径。已有同尺寸就跳过写入。
#[cfg(windows)]
fn 确保通知图标已落盘() -> Result<String, String> {
    let 图标目录 = crate::paths::依赖目录().join("图标");
    let 图标路径 = 图标目录.join("暂停喵.png");
    let 需要写入 = match std::fs::metadata(&图标路径) {
        Ok(元信息) => 元信息.len() != 图标PNG.len() as u64,
        Err(_) => true,
    };
    if 需要写入 {
        std::fs::create_dir_all(&图标目录)
            .map_err(|失败原因| format!("建图标目录失败：{失败原因}"))?;
        std::fs::write(&图标路径, 图标PNG)
            .map_err(|失败原因| format!("写图标失败：{失败原因}"))?;
    }
    Ok(图标路径.to_string_lossy().to_string())
}

#[cfg(windows)]
fn 写入通知户口注册表() -> Result<(), String> {
    use windows::core::{HSTRING, PCWSTR};
    use windows::Win32::System::Registry::*;

    /// 写一个注册表值（HKCU 下）。
    fn 写入注册表值(
        注册表路径: &str,
        值名: &str,
        值类型: REG_VALUE_TYPE,
        值数据: &[u8],
    ) -> Result<(), String> {
        unsafe {
            let mut 键句柄 = HKEY::default();
            let mut 新建处置 = REG_CREATE_KEY_DISPOSITION::default();
            let 返回码 = RegCreateKeyExW(
                HKEY_CURRENT_USER,
                &HSTRING::from(注册表路径),
                None,
                PCWSTR::null(),
                REG_OPTION_NON_VOLATILE,
                KEY_WRITE,
                None,
                &mut 键句柄,
                Some(&mut 新建处置),
            );
            if 返回码.is_err() {
                return Err(format!("建键 {注册表路径} 失败：{返回码:?}"));
            }
            let 值名宽串 = HSTRING::from(值名);
            let 返回码 = RegSetValueExW(键句柄, &值名宽串, Some(0), 值类型, Some(值数据));
            let _ = RegCloseKey(键句柄);
            if 返回码.is_err() {
                return Err(format!("写值 {值名} 失败：{返回码:?}"));
            }
        }
        Ok(())
    }

    /// `REG_SZ` 的 UTF-16LE 字节（含结尾 0）。
    fn 按注册表文本编码(原文: &str) -> Vec<u8> {
        let mut 宽字符: Vec<u16> = 原文.encode_utf16().collect();
        宽字符.push(0);
        宽字符.iter().flat_map(|码元| 码元.to_le_bytes()).collect()
    }

    /// `REG_DWORD` 的启用值。
    const 启用值: u32 = 1;

    // 图标：`IconUri` 要的是**图片文件**（.png），指 exe 是不认的
    //（2026-10-19 实测：通知有标题没图标）。把内嵌的 PNG 落到「依赖/图标/」再指过去。
    let 图标路径 = 确保通知图标已落盘().unwrap_or_default();
    let 程序路径 = std::env::current_exe()
        .map(|路径| 路径.to_string_lossy().to_string())
        .unwrap_or_default();

    let 户口键路径 = format!("Software\\Classes\\AppUserModelId\\{AUMID}");
    写入注册表值(&户口键路径, "DisplayName", REG_SZ, &按注册表文本编码("暂停喵"))?;
    let 图标路径最终 = if 图标路径.is_empty() { 程序路径 } else { 图标路径 };
    if !图标路径最终.is_empty() {
        写入注册表值(&户口键路径, "IconUri", REG_SZ, &按注册表文本编码(&图标路径最终))?;
    }
    写入注册表值(&户口键路径, "ShowInSettings", REG_DWORD, &启用值.to_le_bytes())?;

    let 通知设置键路径 = format!(
        "Software\\Microsoft\\Windows\\CurrentVersion\\Notifications\\Settings\\{AUMID}"
    );
    写入注册表值(&通知设置键路径, "Enabled", REG_DWORD, &启用值.to_le_bytes())?;
    写入注册表值(
        &通知设置键路径,
        "ShowInActionCenter",
        REG_DWORD,
        &启用值.to_le_bytes(),
    )?;
    Ok(())
}

#[cfg(windows)]
fn 弹出系统通知(通知正文: &str) -> Result<(), String> {
    use windows::core::{HSTRING, PCWSTR};
    use windows::Data::Xml::Dom::XmlDocument;
    use windows::UI::Notifications::{ToastNotification, ToastNotificationManager};
    use windows::Win32::UI::Shell::SetCurrentProcessExplicitAppUserModelID;

    // AUMID（设一次；重复设无成本；失败不致命）
    let 用户模型标识 = HSTRING::from(AUMID);
    unsafe {
        let _ = SetCurrentProcessExplicitAppUserModelID(PCWSTR(用户模型标识.as_ptr()));
    }
    // 户口（没有它 Show() 会成功但桌面什么都不弹）
    确保通知已注册();

    let 通知文档 = XmlDocument::new()
        .map_err(|失败原因| format!("XmlDocument 创建失败：{失败原因}"))?;
    // 只留一条正文：标题由系统从 AUMID（= 暂停喵）取，重复写一遍会变成两行一样的字
    let 通知xml文本 = format!(
        "<toast><visual><binding template=\"ToastGeneric\"><text>{}</text></binding></visual></toast>",
        转义通知正文(通知正文)
    );
    通知文档
        .LoadXml(&HSTRING::from(通知xml文本))
        .map_err(|失败原因| format!("模板加载失败：{失败原因}"))?;
    let 通知对象 = ToastNotification::CreateToastNotification(&通知文档)
        .map_err(|失败原因| format!("toast 创建失败：{失败原因}"))?;
    let 通知发送器 =
        ToastNotificationManager::CreateToastNotifierWithId(&HSTRING::from(AUMID))
            .map_err(|失败原因| format!("notifier 创建失败：{失败原因}"))?;
    通知发送器
        .Show(&通知对象)
        .map_err(|失败原因| format!("展示失败：{失败原因}"))
}

/// 非发货平台：没有通知中心。
#[cfg(not(windows))]
fn 弹出系统通知(_通知正文: &str) -> Result<(), String> {
    Err("非 Windows 平台不支持系统通知".into())
}

/// toast 正文进 XML 前的转义（路径里可能有 `&` —— 不转义整条会解析失败）。
fn 转义通知正文(通知正文: &str) -> String {
    通知正文
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 转义通知正文_XML特殊字符() {
        assert_eq!(
            转义通知正文("路径 a&b<c>d\"e"),
            "路径 a&amp;b&lt;c&gt;d&quot;e"
        );
        assert_eq!(转义通知正文(""), "");
        assert_eq!(转义通知正文("没有特殊字符"), "没有特殊字符");
    }
}
