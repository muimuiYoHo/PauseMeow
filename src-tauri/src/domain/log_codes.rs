//! 信息码喵 码与固定文案的唯一真源是 src-tauri/文本/消息码.json，本文件只做两件事：
//!
//! 1. include! 构建期生成的常量表（build.rs 校验 json 后写进 $OUT_DIR/消息码.rs）；
//! 2. 提供拼装 + 记日志的便利函数。
//!
//! 为什么不像以前那样用 macro_rules! 把 152 条码写死在这个 .rs 里：
//! 码是跨语言契约（Rust 落盘 / 前端按码查文案 / 文档引用），放 JSON 才能被脚本、
//! 前端和未来的插件文档工具直接读；放 Rust 宏里只能靠人肉同步。
//!
//! 代价与对策：改 json 要重新构建。构建期校验（格式/唯一性/标识符）让坏数据直接挂构建，
//! 不会等到线上才发现。码只增不减，禁止复用。

// 构建期生成：全部码常量 + 全部码 数组 + 查询固定文案。
include!(concat!(env!("OUT_DIR"), "/消息码.rs"));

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
        for (名, 码, _) in 全部码 {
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
        for (名, 码, _) in 全部码 {
            assert!(已见.insert(*码), "{名} 的 {码} 与其它码重复");
        }
    }

    /// 真源是 json，行数应与表一致；防止有人把 include 删了却测试还绿。
    #[test]
    fn 码表_非空且覆盖各域() {
        assert!(全部码.len() >= 100, "码表只有 {} 条，json 被截断了？", 全部码.len());
        let 域们: HashSet<&str> = 全部码
            .iter()
            .map(|(_, 码, _)| 码.split('-').nth(1).unwrap_or(""))
            .collect();
        for 域 in ["Data", "Export", "Plugin", "UI", "Core", "Notify"] {
            assert!(域们.contains(域), "域 {域} 一条码都没有");
        }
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