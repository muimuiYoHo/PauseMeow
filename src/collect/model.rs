//! 采集的数据结构和错误喵

use std::path::Path;

#[derive(Clone, Default, Debug, PartialEq, Eq)]
pub struct 采集设置 {

    pub 同意: u8,
    pub 邮箱: String,

    pub 已上传: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct 上报回执 {

    pub 密文字符数: usize,
    pub 地址: String,
    pub 服务端回复: String,
    pub 耗时毫秒: u128,
}

impl 上报回执 {

    pub fn 摘要(&self) -> String {
        format!(
            "{} 字符 → {} 回复：{}",
            self.密文字符数,
            self.地址,
            if self.服务端回复.is_empty() {
                "(空)"
            } else {
                &self.服务端回复
            }
        )
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum 采集错误 {
    配置读取 { 路径: String, 原因: String },
    配置写入 { 路径: String, 原因: String },
    网络 { 地址: String, 原因: String },
    服务端 { 状态: u16, 响应: String },
}

impl 采集错误 {
    pub(crate) fn 配置读取(路径: &Path, 原因: impl std::fmt::Display) -> Self {
        Self::配置读取 {
            路径: 路径.display().to_string(),
            原因: 原因.to_string(),
        }
    }

    pub(crate) fn 配置写入(路径: &Path, 原因: impl std::fmt::Display) -> Self {
        Self::配置写入 {
            路径: 路径.display().to_string(),
            原因: 原因.to_string(),
        }
    }

    pub(crate) fn 网络(地址: &str, 原因: impl std::fmt::Display) -> Self {
        Self::网络 {
            地址: 地址.to_owned(),
            原因: 原因.to_string(),
        }
    }
}

impl std::fmt::Display for 采集错误 {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::配置读取 { 路径, 原因 } => write!(f, "读采集配置失败（{路径}）：{原因}"),
            Self::配置写入 { 路径, 原因 } => write!(f, "写采集配置失败（{路径}）：{原因}"),
            Self::网络 { 地址, 原因 } => write!(f, "上报网络失败（{地址}）：{原因}"),
            Self::服务端 { 状态, 响应 } => write!(f, "服务端拒绝：HTTP {状态}：{响应}"),
        }
    }
}

impl std::error::Error for 采集错误 {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 上报回执_摘要格式与空回复() {
        let 回执 = 上报回执 {
            密文字符数: 1220,
            地址: "https://example.com/collect".into(),
            服务端回复: "{\"ok\":true}".into(),
            耗时毫秒: 12,
        };
        assert_eq!(
            回执.摘要(),
            "1220 字符 → https://example.com/collect 回复：{\"ok\":true}"
        );
        let 空 = 上报回执 {
            服务端回复: String::new(),
            ..回执
        };
        assert!(空.摘要().ends_with("回复：(空)"), "{}", 空.摘要());
    }

    #[test]
    fn 采集错误_显示带上下文() {
        let 读 = 采集错误::配置读取 { 路径: "C:/a/信息采集.ini".into(), 原因: "拒绝访问".into() };
        assert!(读.to_string().contains("信息采集.ini"), "{读}");
        assert!(读.to_string().contains("拒绝访问"), "{读}");

        let 网 = 采集错误::网络 { 地址: "https://x/collect".into(), 原因: "超时".into() };
        assert!(网.to_string().contains("https://x/collect"), "{网}");
        assert!(网.to_string().contains("超时"), "{网}");

        let 服 = 采集错误::服务端 { 状态: 500, 响应: "boom".into() };
        assert!(服.to_string().contains("HTTP 500"), "{服}");
    }
}
