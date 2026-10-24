//! 系统通知喵 同码同文案

use crate::domain::log_codes as 日志;

pub fn 发送系统通知(信息码: &str, 附加文本: impl Into<String>) {

    let 通知文本 = 日志::拼装(信息码, 附加文本.into().as_str());
    crate::infrastructure::log::记日志(信息码, &通知文本);
    if 检查通知已静音() {

        let 环境变量值 = std::env::var("ZT_NO_NOTIFY").unwrap_or_default();
        日志::静默("Info-Notify-001", format!("通知被 ZT_NO_NOTIFY={环境变量值} 抑制（只记了日志）"), );
        return;
    }
    if let Err(失败原因) = 弹出系统通知(&通知文本) {
        日志::静默("Warn-Notify-001", format!("系统通知发送失败（{失败原因}）——不影响主流程"), );
    }
}

fn 检查通知已静音() -> bool {
    match std::env::var("ZT_NO_NOTIFY") {
        Ok(环境变量值) => {
            let 归一值 = 环境变量值.trim().to_ascii_lowercase();
            !matches!(归一值.as_str(), "" | "0" | "false" | "off" | "no" | "n")
        }
        Err(_) => false,
    }
}

pub const AUMID: &str = "暂停喵";

#[cfg(windows)]
pub fn 确保通知已注册() {
    use std::sync::Once;
    static 注册一次: Once = Once::new();
    注册一次.call_once(|| {
        if let Err(注册失败原因) = 写入通知户口注册表() {
            日志::静默("Warn-Notify-001", format!("系统通知户口注册失败：{注册失败原因}"), );
        }
    });
}

#[cfg(not(windows))]
pub fn 确保通知已注册() {}

#[cfg(windows)]
const 图标PNG: &[u8] = include_bytes!("../../../assets/icon.png");

#[cfg(windows)]
fn 确保通知图标已落盘() -> Result<String, String> {
    let 图标目录 = crate::infrastructure::paths::依赖目录().join("图标");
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

    fn 按注册表文本编码(原文: &str) -> Vec<u8> {
        let mut 宽字符: Vec<u16> = 原文.encode_utf16().collect();
        宽字符.push(0);
        宽字符.iter().flat_map(|码元| 码元.to_le_bytes()).collect()
    }

    const 启用值: u32 = 1;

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

    let 用户模型标识 = HSTRING::from(AUMID);
    unsafe {
        let _ = SetCurrentProcessExplicitAppUserModelID(PCWSTR(用户模型标识.as_ptr()));
    }

    确保通知已注册();

    let 通知文档 = XmlDocument::new()
        .map_err(|失败原因| format!("XmlDocument 创建失败：{失败原因}"))?;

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

#[cfg(not(windows))]
fn 弹出系统通知(_通知正文: &str) -> Result<(), String> {
    Err("非 Windows 平台不支持系统通知".into())
}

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