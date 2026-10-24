//! 构建脚本：tauri-build（生成上下文/能力/图标资源）+ 应用清单覆盖 + 信息码表代码生成。
//!
//! ## Windows 资源（图标 / VERSIONINFO / 清单）都由 tauri-build 嵌入
//!
//! 历史上本文件手写 rc.exe 扫描（见 git 历史），原因有二：
//!
//! 1. `winres 0.1` 的 `WindowsResource::new()` 会**起 `reg.exe` 子进程**查
//!    `HKLMSOFTWAREMicrosoftWindows KitsInstalled Roots`，本机安全策略把
//!    `reg.exe` 拉黑 ⇒ 拿不到 SDK 路径 ⇒ 拼出没有盘符的相对路径。
//! 2. 旧壳（egui 期）没有别的资源编译需求。
//!
//! 接入 Tauri 后 tauri-build 成为**必需**的 build-dependency（`generate_context!`
//! 依赖它生成上下文）。它经 tauri-winres → embed-resource 嵌资源，而
//! embed-resource 查 SDK 用的是 **进程内** vswhom/winreg（不起 reg.exe 子进程），
//! 再调 rc.exe 编译 —— 与手写方案调的是同一个 rc.exe，无安全策略问题。
//! 它会无条件嵌入 VERSIONINFO（读 tauri.conf 的 version/productName）与图标
//! （读 bundle.icon），因此手写方案若保留会**资源 ID 重复**（VERSIONINFO 1 /
//! RT_MANIFEST 1），链接期直接冲突。故整体下线手写方案，只保留三件事：
//!
//! - 用 `assets/app.manifest` **覆盖** tauri 默认清单（默认清单只有公共控件依赖，
//!   缺 PerMonitorV2 DPI / UTF-8 代码页 / supportedOS 声明）；
//! - 纯 ASCII 自检（rc.exe 按 ANSI 解析 .rc，非 ASCII 会以「文件不存在」的
//!   假象失败 —— 曾经踩过，见下方测试）；
//! - **信息码表代码生成**：`文本/消息码.json` 是唯一真源，这里校验并生成
//!   `$OUT_DIR/消息码.rs`（见 `生成信息码表`）。
//!
//! ## ⚠️ 工程目录必须是纯 ASCII（曾经踩过）
//!
//! `rc.exe` 与 `link.exe` 都按 ANSI 解析路径，非 ASCII 会在第一个反斜杠处截断，
//! 报 `RC2135 / LNK1181` 这种极易误判的「找不到文件」。工作区已在纯 ASCII 路径
//! `D:/work/MeowZanting`；别搬回中文目录。

use std::fmt::Write as _;
use std::path::Path;

/// 应用清单：DPI 感知 + UTF-8 代码页 + supportedOS + 公共控件（与 tauri 默认清单合并）。
///
/// ⚠️ 内容必须纯 ASCII：这份文本会被 tauri-winres 写进 .rc 交给 rc.exe（ANSI 解析）。
const 应用清单: &str = include_str!("../assets/app.manifest");

/// 信息码表：码 + 固定文案 + 说明，日志与通知共用。
const 消息码源: &str = include_str!("文本/消息码.json");

fn main() {
    println!("cargo:rerun-if-changed=../assets/app.manifest");
    println!("cargo:rerun-if-changed=文本/消息码.json");
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=tauri.conf.json");
    println!("cargo:rerun-if-changed=capabilities");

    // 先自检再构建：清单含非 ASCII 时明确报错，
    // 别让 rc.exe 报一句误导人的「file not found」（见文件头）。
    assert!(
        应用清单.is_ascii(),
        "assets/app.manifest 含非 ASCII 字符，rc.exe 按 ANSI 解析 .rc 会失败"
    );
    if !工程路径是_ascii() {
        println!(
            "cargo:warning=工程路径含非 ASCII 字符，rc.exe / link.exe 会截断它（RC2135 / LNK1181），\
             图标与版本信息将无法嵌入。请把工程移到纯 ASCII 目录。"
        );
    }

    生成信息码表();

    let 属性 = tauri_build::Attributes::new().windows_attributes(
        tauri_build::WindowsAttributes::new().app_manifest(应用清单),
    );
    if let Err(e) = tauri_build::try_build(属性) {
        panic!("tauri-build 失败：{e:#}");
    }
}

/// 信息码表生成喵 校验 `文本/消息码.json` 后写出 `$OUT_DIR/消息码.rs`。
///
/// 为什么在构建期生成而不是运行时读文件：
/// - 301 处调用点用 `码::分析开始` 这种常量，构建期生成才能保住**编译期拼写检查**；
/// - 运行时读 JSON 会让「启动第一条日志」依赖文件存在，坏文件即静默丢文案；
/// - 校验（码格式/唯一性/标识符合法）前移到构建期，坏数据直接构建失败而不是线上才发现。
///
/// 代价：改文案要重新构建。要热改就等以后加「运行时覆盖层」，别在这里开口子。
fn 生成信息码表() {
    let 表: 消息码表 = serde_json::from_str(消息码源)
        .unwrap_or_else(|e| panic!("文本/消息码.json 不是合法 JSON：{e}"));

    assert_eq!(表.schema_version, 1, "消息码.json schemaVersion 必须是 1");
    assert!(!表.codes.is_empty(), "消息码.json 里一条码都没有");

    let mut 已见码 = std::collections::HashSet::new();
    let mut 已见名 = std::collections::HashSet::new();
    let mut 输出 = String::new();
    输出.push_str("// 由 build.rs 从 文本/消息码.json 生成，请勿手改。\n\n");

    for 条 in &表.codes {
        校验一条(条, &mut 已见码, &mut 已见名);

        if let Some(说明) = &条.doc {
            writeln!(输出, "/// {说明}").expect("写 String 不会失败");
        }
        if 条.allow_unused {
            输出.push_str("#[allow(dead_code)]\n");
        }
        writeln!(输出, "pub const {}: &str = {:?};", 条.name, 条.code).expect("写 String 不会失败");
    }

    输出.push_str("\n/// 全部码 (标识符, 码值, 固定文案)；测试与自检共用。\n");
    输出.push_str("#[allow(dead_code)]\n");
    输出.push_str("pub const 全部码: &[(&str, &str, &str)] = &[\n");
    for 条 in &表.codes {
        writeln!(输出, "    ({:?}, {:?}, {:?}),", 条.name, 条.code, 条.text)
            .expect("写 String 不会失败");
    }
    输出.push_str("];\n\n");

    输出.push_str("/// 按码值查固定文案；未知码返回空串（不 panic，日志照常落附加文本）。\n");
    输出.push_str("pub fn 查询固定文案(信息码: &str) -> &'static str {\n    match 信息码 {\n");
    for 条 in &表.codes {
        writeln!(输出, "        {:?} => {:?},", 条.code, 条.text).expect("写 String 不会失败");
    }
    输出.push_str("        _ => \"\",\n    }\n}\n");

    let 目标 = Path::new(&std::env::var("OUT_DIR").expect("OUT_DIR 必然存在")).join("消息码.rs");
    std::fs::write(&目标, 输出)
        .unwrap_or_else(|e| panic!("写 {} 失败：{e}", 目标.display()));
}

/// 单条校验喵 标识符/码格式/重复/换行，任一不过直接构建失败。
fn 校验一条(条: &消息码条, 已见码: &mut std::collections::HashSet<String>, 已见名: &mut std::collections::HashSet<String>) {
    let 名 = 条.name.trim();
    assert!(!名.is_empty(), "消息码里有空 name");
    assert_eq!(名, 条.name, "name 不能带前后空白：{:?}", 条.name);
    assert!(
        !名.chars().next().unwrap_or('0').is_ascii_digit(),
        "name 不能以数字开头：{名}"
    );
    assert!(
        名.chars().all(|字| 字.is_alphanumeric() || 字 == '_'),
        "name 只能是字母数字下划线（会生成 Rust 常量名）：{名}"
    );
    assert!(已见名.insert(条.name.clone()), "name 重复：{}", 条.name);

    let 段: Vec<&str> = 条.code.split('-').collect();
    assert_eq!(段.len(), 3, "码必须是三段式 Info/Warn/Error-域-序号：{}", 条.code);
    assert!(
        matches!(段[0], "Info" | "Warn" | "Error"),
        "码类型只能是 Info/Warn/Error：{}",
        条.code
    );
    assert!(
        matches!(段[1], "Data" | "Export" | "Plugin" | "UI" | "Core" | "Notify"),
        "码域未登记（要加域先改本函数与 log_codes 测试）：{}",
        条.code
    );
    assert_eq!(段[2].len(), 3, "码序号必须是 3 位：{}", 条.code);
    assert!(
        段[2].chars().all(|字符| 字符.is_ascii_digit()),
        "码序号必须是数字：{}",
        条.code
    );
    assert!(已见码.insert(条.code.clone()), "码重复：{}", 条.code);

    for (字段, 值) in [("text", Some(&条.text)), ("doc", 条.doc.as_ref())] {
        if let Some(值) = 值 {
            assert!(!值.contains('\n'), "{字段} 不能含换行（{}）", 条.code);
            assert!(!值.contains('\r'), "{字段} 不能含回车（{}）", 条.code);
        }
    }
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
struct 消息码表 {
    schema_version: u32,
    codes: Vec<消息码条>,
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
struct 消息码条 {
    name: String,
    code: String,
    #[serde(default)]
    text: String,
    #[serde(default)]
    doc: Option<String>,
    #[serde(default)]
    allow_unused: bool,
}

/// `D:work自动处理暂停暂停喵` → false
fn 工程路径是_ascii() -> bool {
    std::env::var("CARGO_MANIFEST_DIR").unwrap_or_default().is_ascii()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 这条测试是本文件存在的**主要理由**：
    /// 清单文本里出现非 ASCII 字符，rc.exe 会解析失败，
    /// 而症状是「文件不存在」这种极易误判的报错。
    #[test]
    fn 清单文本必须是纯_ascii() {
        assert!(
            应用清单.is_ascii(),
            "assets/app.manifest 出现了非 ASCII 字符，rc.exe 会解析失败"
        );
    }

    /// 工程路径必须是纯 ASCII —— 这是 rc.exe / link.exe 能工作的前提
    #[test]
    fn 工程路径当前是_ascii() {
        assert!(
            工程路径是_ascii(),
            "工程被移到了含中文的目录（{}），图标与版本信息将无法嵌入",
            std::env::var("CARGO_MANIFEST_DIR").unwrap_or_default()
        );
    }
}