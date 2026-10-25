//! 外观配置服务喵 主题 / 窗口风格 / 高级材质 / 保持焦点透明 四轴的模型与持久化
//!
//! 为什么是这四个轴（而不是旧的 theme/style/effect）：
//! - 旧「风格轴 mui/windows」把材质和视觉语言混在一根轴上，导致「想要 mui 的观感但不要模糊」无解；
//! - 实测证明模糊只能由系统合成器给（CSS backdrop-filter 在透明窗口上等于模糊空气），
//!   所以材质必须是可以单独开关的独立轴；
//! - 「保持焦点透明」不是材质，而是同一材质下的两种系统实现路径，单独一轴才能表达组合。
//!
//! 本模块不依赖 tauri，也不调 Windows API —— 只负责取值合法性、默认值、旧配置兼容与磁盘读写，
//! 材质落地在 platform/window_frame.rs。配置落 配置/外观.json，schema = wire schema（camelCase）。

use serde::{Deserialize, Deserializer, Serialize};
use std::fmt;
use std::path::PathBuf;

/// 主题轴（data-theme）。wire/配置值 = light | dark。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum 主题轴 {
    #[serde(rename = "light")]
    浅色,
    #[serde(rename = "dark")]
    深色,
}

/// 窗口风格轴（data-material）。wire/配置值 = acrylic | mica。
///
/// 注意这里没有「不模糊」：模糊是 v1 的前提，只能在 acrylic 的两种实现与 mica 之间选。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum 材质轴 {
    #[serde(rename = "acrylic")]
    Acrylic,
    #[serde(rename = "mica")]
    Mica,
}

/// 高级模式轴（data-mode）。wire/配置值 = explore | concise。
///
/// 只影响前端色层（是否铺简洁底色），**不参与 Rust 材质逻辑**；
/// 放进配置是因为它要和窗口材质一起被持久化、被同一套命令校验。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum 模式轴 {
    #[serde(rename = "explore")]
    探索,
    #[serde(rename = "concise")]
    简洁,
}

impl 主题轴 {
    /// wire 字面量（与 serde rename 一致，命令层拼事件负载用）。
    pub fn wire值(self) -> &'static str {
        match self {
            Self::浅色 => "light",
            Self::深色 => "dark",
        }
    }

    /// 解析 wire 字符串；非法返回 None（命令层映射 appearance.invalidTheme）。
    pub fn 解析(值: &str) -> Option<Self> {
        match 值 {
            "light" => Some(Self::浅色),
            "dark" => Some(Self::深色),
            _ => None,
        }
    }
}

impl 材质轴 {
    pub fn wire值(self) -> &'static str {
        match self {
            Self::Acrylic => "acrylic",
            Self::Mica => "mica",
        }
    }

    pub fn 解析(值: &str) -> Option<Self> {
        match 值 {
            "acrylic" => Some(Self::Acrylic),
            "mica" => Some(Self::Mica),
            _ => None,
        }
    }
}

impl 模式轴 {
    pub fn wire值(self) -> &'static str {
        match self {
            Self::探索 => "explore",
            Self::简洁 => "concise",
        }
    }

    pub fn 解析(值: &str) -> Option<Self> {
        match 值 {
            "explore" => Some(Self::探索),
            "concise" => Some(Self::简洁),
            _ => None,
        }
    }
}

/// 一次外观修改（appearance.set 入参解析结果）：None = 该轴不动。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct 外观修改 {
    pub 主题: Option<主题轴>,
    pub 材质: Option<材质轴>,
    pub 模式: Option<模式轴>,
    pub 保持焦点透明: Option<bool>,
}

impl 外观修改 {
    /// 解析 set 命令的入参（bool 轴已类型安全，无需字符串解析）。
    ///
    /// # 错误
    /// 非法值 → 外观输入错误（带轴名与原值，命令层映射 wire code）。
    pub fn 解析(
        主题: Option<&str>,
        材质: Option<&str>,
        模式: Option<&str>,
        保持焦点透明: Option<bool>,
    ) -> Result<Self, 外观输入错误> {
        Ok(Self {
            主题: 解析轴(主题, 主题轴::解析, 外观输入错误::主题非法)?,
            材质: 解析轴(材质, 材质轴::解析, 外观输入错误::材质非法)?,
            模式: 解析轴(模式, 模式轴::解析, 外观输入错误::模式非法)?,
            保持焦点透明,
        })
    }
}

/// 单轴解析喵 None = 该轴不动；Some(非法值) → 对应轴的非法错误（原值进 detail）。
fn 解析轴<T>(
    输入: Option<&str>,
    解析器: fn(&str) -> Option<T>,
    非法: fn(String) -> 外观输入错误,
) -> Result<Option<T>, 外观输入错误> {
    match 输入 {
        None => Ok(None),
        Some(值) => 解析器(值).map(Some).ok_or_else(|| 非法(值.to_owned())),
    }
}

/// 非法外观输入（wire code 的依据；detail 带原值进日志）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum 外观输入错误 {
    主题非法(String),
    材质非法(String),
    模式非法(String),
}

impl 外观输入错误 {
    /// 命令层映射的 wire code（契约 §3.3：域.原因）。
    pub fn wire码(&self) -> &'static str {
        match self {
            Self::主题非法(_) => "appearance.invalidTheme",
            Self::材质非法(_) => "appearance.invalidMaterial",
            Self::模式非法(_) => "appearance.invalidMode",
        }
    }
}

impl fmt::Display for 外观输入错误 {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::主题非法(值) => write!(f, "主题值不合法：{值}"),
            Self::材质非法(值) => write!(f, "材质值不合法：{值}"),
            Self::模式非法(值) => write!(f, "模式值不合法：{值}"),
        }
    }
}

impl std::error::Error for 外观输入错误 {}

/// 外观设置（持久化 schema = wire schema）。字段名经 serde rename 对齐前端 contracts.ts。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct 外观设置 {
    #[serde(rename = "theme")]
    pub 主题: 主题轴,
    #[serde(rename = "material")]
    pub 材质: 材质轴,
    #[serde(rename = "mode")]
    pub 模式: 模式轴,
    #[serde(rename = "keepOnBlur")]
    pub 保持焦点透明: bool,
}

/// 旧配置兼容用的草稿：新字段与旧字段都收进来，再统一归一。
///
/// 为什么不用字段级 default 糊过去：旧文件里的 effect 需要**语义翻译**
/// （mica→mica、acrylic→acrylic、none→acrylic+clear），字段缺省只能给默认值，
/// 表达不了这层映射；而 style 直接忽略（旧风格轴已删除，读进来也无处安放）。
#[derive(Debug, Deserialize)]
struct 配置草稿 {
    // 逐字段 rename：serde 的 rename_all 遇到中文字段名会在字符边界上 panic，用不了
    #[serde(rename = "theme")]
    theme: Option<String>,
    #[serde(rename = "material")]
    material: Option<String>,
    #[serde(rename = "mode")]
    mode: Option<String>,
    #[serde(rename = "keepOnBlur")]
    keep_on_blur: Option<bool>,
    /// 旧字段：v0.5.0 及以前是 none | acrylic | mica
    #[serde(rename = "effect")]
    effect: Option<String>,
}

impl<'de> Deserialize<'de> for 外观设置 {
    fn deserialize<D: Deserializer<'de>>(反序列化器: D) -> Result<Self, D::Error> {
        use serde::de::Error as _;

        let 草稿 = <配置草稿 as Deserialize>::deserialize(反序列化器)?;
        let 默认 = 外观设置::默认;

        let 主题 = match 草稿.theme.as_deref() {
            None => 默认.主题,
            Some(值) => 主题轴::解析(值)
                .ok_or_else(|| D::Error::custom(format!("主题值不合法：{值}")))?,
        };

        // 新字段优先；没有新字段时才翻译旧 effect。
        let 材质 = match (草稿.material.as_deref(), 草稿.effect.as_deref()) {
            (Some(值), _) => 材质轴::解析(值)
                .ok_or_else(|| D::Error::custom(format!("材质值不合法：{值}")))?,
            (None, Some("mica")) => 材质轴::Mica,
            // 旧 none = 不模糊；新模型没有这个取值，按默认 acrylic 处理（宁可模糊也别没材质）
            (None, Some("acrylic")) | (None, Some("none")) => 材质轴::Acrylic,
            (None, Some(值)) => {
                return Err(D::Error::custom(format!("旧效果值无法翻译：{值}")))
            }
            (None, None) => 默认.材质,
        };

        let 模式 = match 草稿.mode.as_deref() {
            None => 默认.模式,
            Some(值) => 模式轴::解析(值)
                .ok_or_else(|| D::Error::custom(format!("模式值不合法：{值}")))?,
        };

        Ok(Self {
            主题,
            材质,
            模式,
            保持焦点透明: 草稿.keep_on_blur.unwrap_or(默认.保持焦点透明),
        })
    }
}

impl 外观设置 {
    /// 默认外观：light + acrylic + clear + 保持焦点透明。
    ///
    /// 为什么默认 acrylic + 保持焦点：它对应「常驻模糊」，失焦不塌成实色，
    /// 最接近用户对磨砂窗口的预期；mica 取壁纸更省，但失焦会变实色，不适合当默认。
    pub const 默认: Self = Self {
        主题: 主题轴::浅色,
        材质: 材质轴::Acrylic,
        模式: 模式轴::探索,
        保持焦点透明: true,
    };

    /// 生效的「保持焦点透明」：mica 恒 false。
    ///
    /// 实测结论：云母由 DWM 绘制且仅活动窗口可见，失焦即回退实色；
    /// 失焦后重新应用 DWMWA_SYSTEMBACKDROP_TYPE 也恢复不了材质，所以只能按 false 处理。
    pub fn 生效保持焦点透明(&self) -> bool {
        match self.材质 {
            材质轴::Mica => false,
            材质轴::Acrylic => self.保持焦点透明,
        }
    }

    /// 用户勾了「保持焦点透明」但材质是云母 —— 调用方据此记一条 Info，说明为什么没生效。
    pub fn 云母忽略保持焦点透明(&self) -> bool {
        self.材质 == 材质轴::Mica && self.保持焦点透明
    }

    /// 应用一次修改（None = 该轴保持）；返回新设置，不改自身。
    pub fn 应用修改(&self, 修改: &外观修改) -> Self {
        Self {
            主题: 修改.主题.unwrap_or(self.主题),
            材质: 修改.材质.unwrap_or(self.材质),
            模式: 修改.模式.unwrap_or(self.模式),
            保持焦点透明: 修改.保持焦点透明.unwrap_or(self.保持焦点透明),
        }
    }
}

/// 外观配置读写失败（类型化错误；路径/来源带上下文）。
#[derive(Debug)]
pub enum 外观错误 {
    读取失败 { 路径: PathBuf, 来源: std::io::Error },
    解析失败 { 路径: PathBuf, 来源: serde_json::Error },
    写入失败 { 路径: PathBuf, 来源: std::io::Error },
}

impl fmt::Display for 外观错误 {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::读取失败 { 路径, 来源 } => write!(f, "外观配置读取失败 {}：{来源}", 路径.display()),
            Self::解析失败 { 路径, 来源 } => write!(f, "外观配置解析失败 {}：{来源}", 路径.display()),
            Self::写入失败 { 路径, 来源 } => write!(f, "外观配置写入失败 {}：{来源}", 路径.display()),
        }
    }
}

impl std::error::Error for 外观错误 {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::读取失败 { 来源, .. } | Self::写入失败 { 来源, .. } => Some(来源),
            Self::解析失败 { 来源, .. } => Some(来源),
        }
    }
}

/// 外观配置存储喵 配置/外观.json（启动恢复，切换立即生效）。
pub struct 外观存储 {
    文件路径: PathBuf,
}

impl 外观存储 {
    pub fn 新(配置目录: PathBuf) -> Self {
        Self {
            文件路径: 配置目录.join("外观.json"),
        }
    }

    pub fn 路径(&self) -> &PathBuf {
        &self.文件路径
    }

    /// 读取配置；文件不存在 → 默认值（首次启动），损坏 → 类型化错误（调用方回退默认并记日志）。
    pub fn 读取(&self) -> Result<外观设置, 外观错误> {
        let 文本 = match std::fs::read_to_string(&self.文件路径) {
            Ok(文本) => 文本,
            Err(来源) if 来源.kind() == std::io::ErrorKind::NotFound => return Ok(外观设置::默认),
            Err(来源) => {
                return Err(外观错误::读取失败 {
                    路径: self.文件路径.clone(),
                    来源,
                })
            }
        };
        serde_json::from_str(&文本).map_err(|来源| 外观错误::解析失败 {
            路径: self.文件路径.clone(),
            来源,
        })
    }

    /// 写入配置（pretty JSON；原子性 P0 不做 —— 外观配置损坏可回退默认，不致命）。
    pub fn 写入(&self, 设置: &外观设置) -> Result<(), 外观错误> {
        let 文本 = serde_json::to_string_pretty(设置).map_err(|来源| 外观错误::写入失败 {
            路径: self.文件路径.clone(),
            来源: std::io::Error::other(来源.to_string()),
        })?;
        std::fs::write(&self.文件路径, 文本).map_err(|来源| 外观错误::写入失败 {
            路径: self.文件路径.clone(),
            来源,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn 默认值_是_light_acrylic_clear_保持焦点() {
        let 设置 = 外观设置::默认;
        assert_eq!(设置.主题, 主题轴::浅色);
        assert_eq!(设置.材质, 材质轴::Acrylic);
        assert_eq!(设置.模式, 模式轴::探索);
        assert!(设置.保持焦点透明, "默认保持焦点透明：常驻模糊失焦不塌");
        assert!(设置.生效保持焦点透明());
    }

    #[test]
    fn 序列化_字段与值为wire形状() {
        let 值 = serde_json::to_value(外观设置::默认).unwrap();
        assert_eq!(
            值,
            json!({
                "theme": "light",
                "material": "acrylic",
                "mode": "explore",
                "keepOnBlur": true
            }),
            "配置 schema = wire schema（camelCase 字段 + 小写值 + 布尔）"
        );
    }

    #[test]
    fn 反序列化_接受wire形状_拒绝非法取值() {
        let 设置: 外观设置 = serde_json::from_value(json!({
            "theme": "dark",
            "material": "mica",
            "mode": "concise",
            "keepOnBlur": false
        }))
        .unwrap();
        assert_eq!(设置.主题, 主题轴::深色);
        assert_eq!(设置.材质, 材质轴::Mica);
        assert_eq!(设置.模式, 模式轴::简洁);
        assert!(!设置.保持焦点透明);

        assert!(serde_json::from_value::<外观设置>(json!({ "theme": "auto" })).is_err());
        assert!(serde_json::from_value::<外观设置>(json!({ "material": "blur" })).is_err());
        assert!(serde_json::from_value::<外观设置>(json!({ "mode": "solid" })).is_err());
    }

    /// 旧配置兼容：v0.5.0 及以前写的是 {theme, style, effect}。
    /// style 直接忽略（旧风格轴已删），effect 按语义翻译成 material。
    #[test]
    fn 旧配置_style被忽略_effect翻译成material() {
        let 旧: 外观设置 = serde_json::from_value(json!({
            "theme": "dark",
            "style": "windows",
            "effect": "mica"
        }))
        .unwrap();
        assert_eq!(旧.主题, 主题轴::深色);
        assert_eq!(旧.材质, 材质轴::Mica);
        assert_eq!(旧.模式, 模式轴::探索, "旧配置没有模式概念，按默认 clear");
        assert!(旧.保持焦点透明, "旧配置没有该开关，按默认 true");

        // 旧 none（不模糊）在新模型里不存在：落回 acrylic，避免读一次配置就把材质弄丢
        let 旧无: 外观设置 =
            serde_json::from_value(json!({ "theme": "light", "style": "mui", "effect": "none" }))
                .unwrap();
        assert_eq!(旧无.材质, 材质轴::Acrylic);
        assert_eq!(旧无.模式, 模式轴::探索);

        // 新字段优先于旧 effect
        let 混合: 外观设置 = serde_json::from_value(json!({
            "material": "mica",
            "effect": "acrylic"
        }))
        .unwrap();
        assert_eq!(混合.材质, 材质轴::Mica, "新字段优先于旧 effect");
    }

    #[test]
    fn 解析_合法值成枚举_非法值报对应轴() {
        assert_eq!(
            外观修改::解析(Some("dark"), Some("mica"), Some("concise"), Some(false)).unwrap(),
            外观修改 {
                主题: Some(主题轴::深色),
                材质: Some(材质轴::Mica),
                模式: Some(模式轴::简洁),
                保持焦点透明: Some(false),
            }
        );
        assert_eq!(
            外观修改::解析(Some("purple"), None, None, None).unwrap_err().wire码(),
            "appearance.invalidTheme"
        );
        assert_eq!(
            外观修改::解析(None, Some("glossy"), None, None).unwrap_err().wire码(),
            "appearance.invalidMaterial"
        );
        assert_eq!(
            外观修改::解析(None, None, Some("frosted"), None).unwrap_err().wire码(),
            "appearance.invalidMode"
        );
    }

    #[test]
    fn 应用修改_缺省轴保持() {
        let 当前 = 外观设置::默认;
        let 新 = 当前.应用修改(&外观修改 {
            主题: Some(主题轴::深色),
            ..Default::default()
        });
        assert_eq!(新.主题, 主题轴::深色);
        assert_eq!(新.材质, 材质轴::Acrylic);
        assert_eq!(新.模式, 模式轴::探索);
        assert!(新.保持焦点透明);

        let 新2 = 新.应用修改(&外观修改 {
            材质: Some(材质轴::Mica),
            模式: Some(模式轴::简洁),
            保持焦点透明: Some(false),
            ..Default::default()
        });
        assert_eq!(新2.材质, 材质轴::Mica);
        assert_eq!(新2.模式, 模式轴::简洁);
        assert!(!新2.保持焦点透明);
        assert_eq!(新2.主题, 主题轴::深色, "未指定的轴保持原值");
    }

    /// 云母不支持保持焦点透明：生效值恒 false，但要能被上层识别去记 Info。
    #[test]
    fn 云母_强制不保持焦点透明_且可被识别() {
        let 设置 = 外观设置 {
            材质: 材质轴::Mica,
            保持焦点透明: true,
            ..外观设置::默认
        };
        assert!(设置.保持焦点透明, "用户的选择按原样存下来");
        assert!(!设置.生效保持焦点透明(), "但生效值恒 false");
        assert!(设置.云母忽略保持焦点透明(), "上层据此记 Info");

        let 丙烯 = 外观设置 {
            材质: 材质轴::Acrylic,
            保持焦点透明: true,
            ..外观设置::默认
        };
        assert!(丙烯.生效保持焦点透明());
        assert!(!丙烯.云母忽略保持焦点透明());
    }

    /// 存储往返：临时目录里写 → 读回一致（副作用测试用唯一子目录，不污染仓库）。
    #[test]
    fn 存储_写入后读取_往返一致() {
        let 目录 = std::env::temp_dir().join(format!("pausemeow-外观测试-{}", std::process::id()));
        std::fs::create_dir_all(&目录).unwrap();
        let 存储 = 外观存储::新(目录.clone());
        let 设置 = 外观设置 {
            主题: 主题轴::深色,
            材质: 材质轴::Mica,
            模式: 模式轴::简洁,
            保持焦点透明: false,
        };
        存储.写入(&设置).unwrap();
        assert_eq!(存储.读取().unwrap(), 设置);
        std::fs::remove_dir_all(&目录).ok();
    }

    #[test]
    fn 存储_文件不存在_返回默认值() {
        let 目录 = std::env::temp_dir().join(format!("pausemeow-外观测试空-{}", std::process::id()));
        let 存储 = 外观存储::新(目录);
        assert_eq!(存储.读取().unwrap(), 外观设置::默认);
    }
}