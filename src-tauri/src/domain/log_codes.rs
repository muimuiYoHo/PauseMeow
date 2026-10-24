//! 信息码喵 码与文案的唯一真源都是 src-tauri/文本/消息码.json。
//!
//! 分工：
//! - **码**：build.rs 从 JSON 生成常量（码::分析开始 → "Info-Data-001"），调用点只写码，写错编译期就报；
//! - **文案**：不进 Rust 常量、不复制，由本模块运行时按码查 JSON（JSON 用 include_str! 编进二进制，
//!   不依赖外部文件存在）。改文案 JSON 即可，重新构建不是代价。
//!
//! 码只增不减，禁止复用。

use std::collections::HashMap;
use std::sync::OnceLock;

// 构建期生成：只有码常量 + 全部码 数组，没有文案。
include!(concat!(env!("OUT_DIR"), "/消息码.rs"));

const 消息码源: &str = include_str!("../../文本/消息码.json");

/// 码 → 固定文案前缀（首次记日志时解析一次；损坏只会丢文案，不会 panic）。
fn 文案表() -> &'static HashMap<String, String> {
    static 表: OnceLock<HashMap<String, String>> = OnceLock::new();
    表.get_or_init(|| {
        let 值: serde_json::Value = match serde_json::from_str(消息码源) {
            Ok(值) => 值,
            Err(错误) => {
                // 构建期已校验过，这里几乎不可能失败；真失败了也不 panic，日志照常落
                crate::infrastructure::log::记日志("Error-Core-003", format!("消息码.json 解析失败：{错误}"));
                return HashMap::new();
            }
        };
        let mut 结果 = HashMap::new();
        if let Some(条们) = 值.get("codes").and_then(|值| 值.as_array()) {
            for 条 in 条们 {
                let (Some(码), Some(文案)) = (条.get("code").and_then(|值| 值.as_str()), 条.get("text").and_then(|值| 值.as_str())) else {
                    continue;
                };
                结果.insert(码.to_owned(), 文案.to_owned());
            }
        }
        结果
    })
}

/// 按码值查固定文案；未知码返回空串（不 panic，日志照常落附加文本）。
pub fn 查询固定文案(信息码: &str) -> &'static str {
    match 文案表().get(信息码) {
        Some(文案) => 文案.as_str(),
        None => "",
    }
}

/// 拼装日志文本喵 固定文案 + 附加文本；文案为空只留附加，附加为空只留文案。
pub fn 拼装日志文本(信息码: &str, 附加文本: &str) -> String {
    let 固定文案 = 查询固定文案(信息码);
    if 固定文案.is_empty() {
        return 附加文本.to_owned();
    }
    if 附加文本.is_empty() {
        return 固定文案.to_owned();
    }
    format!("{固定文案}{附加文本}")
}

/// 记日志喵 先按码补固定文案前缀再落盘（走 infrastructure 的日志器）。
pub fn 记日志(信息码: &str, 附加文本: impl AsRef<str>) {
    crate::infrastructure::log::记日志(信息码, 拼装日志文本(信息码, 附加文本.as_ref()));
}

/// 静默记日志喵 不刷屏的记法（周期性事件用），文案规则同 记日志。
pub fn 静默记日志(信息码: &str, 附加文本: impl AsRef<str>) {
    crate::infrastructure::log::静默记日志(信息码, 拼装日志文本(信息码, 附加文本.as_ref()));
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    /// 构建期已经校验过，这里再验一遍是防止有人放宽 build.rs 的断言。
    #[test]
    fn 码格式_全部合法() {
        let 合法域 = ["Data", "Export", "Plugin", "UI", "Core", "Notify"];
        for (名, 码) in 全部码 {
            let 段: Vec<&str> = 码.split('-').collect();
            assert_eq!(段.len(), 3, "{名} 不是三段式：{码}");
            assert!(matches!(段[0], "Info" | "Warn" | "Error"), "{名} 类型非法：{码}");
            assert!(合法域.contains(&段[1]), "{名} 域非法：{码}");
            assert_eq!(段[2].len(), 3, "{名} 序号不是 3 位：{码}");
            assert!(
                段[2].chars().all(|字符| 字符.is_ascii_digit()),
                "{名} 序号不是数字：{码}"
            );
        }
    }

    #[test]
    fn 码值_不重复() {
        let mut 已见 = HashSet::new();
        for (名, 码) in 全部码 {
            assert!(已见.insert(*码), "{名} 的 {码} 与其它码重复");
        }
    }

    /// 真源是 json，码数与文案数都应与 json 一致；防止生成/解析任一侧漏条。
    #[test]
    fn 码表_非空且覆盖各域() {
        assert!(全部码.len() >= 100, "码表只有 {} 条，json 被截断了？", 全部码.len());
        let 域们: HashSet<&str> = 全部码
            .iter()
            .map(|(_, 码)| 码.split('-').nth(1).unwrap_or(""))
            .collect();
        for 域 in ["Data", "Export", "Plugin", "UI", "Core", "Notify"] {
            assert!(域们.contains(域), "域 {域} 一条码都没有");
        }
    }

    /// 每条码都能查到文案条目（文案可以为空串，但键必须在）。
    #[test]
    fn 每条码_都能在文案表里找到() {
        for (名, 码) in 全部码 {
            assert!(文案表().contains_key(*码), "{名}（{码}）在 消息码.json 里没有文案条目");
        }
        assert_eq!(文案表().len(), 全部码.len(), "文案表与码表条数不一致");
    }

    #[test]
    fn 固定文案_拼装规则() {
        assert_eq!(拼装日志文本(分析开始, "x.mkv"), "开始真实分析: x.mkv");
        assert_eq!(拼装日志文本(打开插件窗, ""), "打开插件窗");
        assert_eq!(拼装日志文本(分析帧数, "视频共 600 帧"), "视频共 600 帧");
        assert_eq!(拼装日志文本("Info-Nope-999", "原样"), "原样");
        assert_eq!(拼装日志文本("Info-Nope-999", ""), "");
        assert_eq!(查询固定文案(设备信息), "设备：");
        assert_eq!(查询固定文案("Info-Nope-999"), "");
    }

    /// 未知码（含格式完全非法的）不能 panic，只丢固定文案
    #[test]
    fn 未知码_只输出附加文本() {
        assert_eq!(拼装日志文本("???-???-???", "附加"), "附加");
        assert!(拼装日志文本("???-???-???", "").is_empty());
    }

    /// 已知码：固定文案在前，附加文本紧接，不做分隔符
    #[test]
    fn 已知码_固定文案与附加文本相接() {
        let 固定 = 查询固定文案(打开存档);
        assert!(!固定.is_empty(), "打开存档应有固定文案");
        assert_eq!(拼装日志文本(打开存档, ""), 固定);
        assert_eq!(拼装日志文本(打开存档, "abc"), format!("{固定}abc"));
    }
}