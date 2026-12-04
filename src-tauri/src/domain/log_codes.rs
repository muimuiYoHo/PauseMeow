//! 日志文本喵 信息码 → 固定文案前缀的唯一查询点。
//!
//! 码与文案的唯一真源是 src/shared/log/消息码.json（include_str! 编进二进制，不依赖外部文件）；
//! 放前端共享目录是为了前后端同读一份真源，路径跨出 crate 是有意的。
//! 调用点直接写码字面量：日志::记("Info-Data-006", ...)，不搞码常量。
//!
//! 为什么不要码常量：写对码是开发者的基本功，AI 更不会写错；常量只是把「写错」从运行期挪到编译期，
//! 却要额外养一套构建期代码生成 + 生成物 + 测试，换来的只是「懒得查 json」。
//! 码表由 json 单点维护，格式/唯一性/域覆盖由本文件测试守住，够了。
//!
//! 码只增不减，禁止复用。

use std::collections::HashMap;
use std::sync::OnceLock;

const 消息码源: &str = include_str!("../../../src/shared/log/消息码.json");

/// 码 → 固定文案前缀（首次查时解析一次；损坏只丢文案，不 panic）。
fn 文案表() -> &'static HashMap<String, String> {
    static 表: OnceLock<HashMap<String, String>> = OnceLock::new();
    表.get_or_init(|| {
        let 值: serde_json::Value = match serde_json::from_str(消息码源) {
            Ok(值) => 值,
            Err(错误) => {
                // 构建期 tests 已校验；真走到这里也不 panic，日志照常落附加文本
                crate::infrastructure::log::记日志("Error-Core-003", format!("消息码.json 解析失败：{错误}"));
                return HashMap::new();
            }
        };
        let mut 结果 = HashMap::new();
        if let Some(条们) = 值.get("codes").and_then(|值| 值.as_array()) {
            for 条 in 条们 {
                let (Some(码), Some(文案)) = (
                    条.get("代码").and_then(|值| 值.as_str()),
                    条.get("描述").and_then(|值| 值.as_str()),
                ) else {
                    continue;
                };
                结果.insert(码.to_owned(), 文案.to_owned());
            }
        }
        结果
    })
}

/// 按码查固定文案；未知码返回空串（不 panic，日志照常落附加文本）。
pub fn 查询(信息码: &str) -> &'static str {
    match 文案表().get(信息码) {
        Some(文案) => 文案.as_str(),
        None => "",
    }
}

/// 拼装喵 固定文案 + 附加文本；文案为空只留附加，附加为空只留文案。
pub fn 拼装(信息码: &str, 附加文本: &str) -> String {
    let 固定文案 = 查询(信息码);
    if 固定文案.is_empty() {
        return 附加文本.to_owned();
    }
    if 附加文本.is_empty() {
        return 固定文案.to_owned();
    }
    format!("{固定文案}{附加文本}")
}

/// 记日志喵 先按码补固定文案前缀再落盘。
pub fn 记(信息码: &str, 附加文本: impl AsRef<str>) {
    crate::infrastructure::log::记日志(信息码, 拼装(信息码, 附加文本.as_ref()));
}

/// 静默记日志喵 不刷屏的记法（周期性事件用），文案规则同 [`记`]。
pub fn 静默(信息码: &str, 附加文本: impl AsRef<str>) {
    crate::infrastructure::log::静默记日志(信息码, 拼装(信息码, 附加文本.as_ref()));
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    /// 直接解析真源，不依赖任何生成物：json 才是唯一真源。
    fn 码表() -> Vec<(String, String)> {
        let 值: serde_json::Value =
            serde_json::from_str(消息码源).expect("消息码.json 必须是合法 JSON");
        assert_eq!(值["schemaVersion"], 1, "schemaVersion 必须是 1");
        let 条们 = 值["codes"].as_array().expect("codes 必须是数组");
        assert!(条们.len() >= 100, "码表只有 {} 条，json 被截断了？", 条们.len());
        条们
            .iter()
            .map(|条| {
                let 码 = 条["代码"].as_str().expect("代码 必须是字符串").to_owned();
                let 文案 = 条["描述"].as_str().unwrap_or_default().to_owned();
                (码, 文案)
            })
            .collect()
    }

    #[test]
    fn 码格式_全部合法() {
        let 合法域 = ["Data", "Export", "Plugin", "UI", "Core", "Notify"];
        for (码, _) in 码表() {
            let 段: Vec<&str> = 码.split('-').collect();
            assert_eq!(段.len(), 3, "不是三段式：{码}");
            assert!(matches!(段[0], "Info" | "Warn" | "Error"), "类型非法：{码}");
            assert!(合法域.contains(&段[1]), "域非法：{码}");
            assert_eq!(段[2].len(), 3, "序号不是 3 位：{码}");
            assert!(段[2].chars().all(|字符| 字符.is_ascii_digit()), "序号不是数字：{码}");
        }
    }

    #[test]
    fn 码值_不重复() {
        let mut 已见 = HashSet::new();
        for (码, _) in 码表() {
            assert!(已见.insert(码.clone()), "{码} 与其它码重复");
        }
    }

    #[test]
    fn 各域_都有码() {
        let 码们 = 码表();
        let 域们: HashSet<&str> = 码们
            .iter()
            .filter_map(|(码, _)| 码.split('-').nth(1))
            .collect();
        for 域 in ["Data", "Export", "Plugin", "UI", "Core", "Notify"] {
            assert!(域们.contains(域), "域 {域} 一条码都没有");
        }
    }

    /// 每条 json 里的码都能查到文案条目（文案可为空串，但键要在）
    #[test]
    fn 每条码_都能在文案表里找到() {
        let 码们 = 码表();
        assert_eq!(文案表().len(), 码们.len(), "文案表与码表条数不一致");
        for (码, _) in 码们 {
            assert!(文案表().contains_key(&码), "{码} 在文案表里没有条目");
        }
    }

    #[test]
    fn 固定文案_拼装规则() {
        assert_eq!(拼装("Info-Data-001", "x.mkv"), "开始真实分析: x.mkv");
        assert_eq!(拼装("Info-UI-007", ""), "打开插件窗");
        assert_eq!(拼装("Info-Data-002", "视频共 600 帧"), "视频共 600 帧");
        assert_eq!(拼装("Info-Nope-999", "原样"), "原样");
        assert_eq!(拼装("Info-Nope-999", ""), "");
        assert_eq!(查询("Info-Core-007"), "设备：");
        assert_eq!(查询("Info-Nope-999"), "");
    }

    /// 未知码（含格式完全非法的）不能 panic，只丢固定文案
    #[test]
    fn 未知码_只输出附加文本() {
        assert_eq!(拼装("???-???-???", "附加"), "附加");
        assert!(拼装("???-???-???", "").is_empty());
    }

    /// 已知码：固定文案在前，附加文本紧接，不做分隔符
    #[test]
    fn 已知码_固定文案与附加文本相接() {
        let 固定 = 查询("Info-Data-019");
        assert!(!固定.is_empty(), "Info-Data-019 应有固定文案");
        assert_eq!(拼装("Info-Data-019", ""), 固定);
        assert_eq!(拼装("Info-Data-019", "abc"), format!("{固定}abc"));
    }
}
