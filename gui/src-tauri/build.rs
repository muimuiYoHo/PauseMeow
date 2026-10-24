//! 构建脚本：把 `assets/icon.ico` 与 `assets/app.manifest` 嵌进 Windows exe。
//!
//! ## 为什么不能「把 icon.ico 拷到 exe 旁边」
//!
//! exe 图标是 **PE 资源节**（`.rsrc`）里的一个项，跟文件系统里的 `icon.ico`
//! 两回事 —— 资源管理器读的是资源节。所以把 ico 拷到 exe 旁边完全无效
//! （这个项目里 `assets/icon.ico` 早就躺着了，图标照样是默认的）。
//!
//! ## 为什么不用 winres 之类的现成 crate
//!
//! 试过 `winres 0.1`：它的 `WindowsResource::new()` 会**起 `reg.exe`** 去查
//! `HKLM\SOFTWARE\Microsoft\Windows Kits\Installed Roots`，而本机安全策略把
//! `reg.exe` 拉黑了 ⇒ 拿到**空 SDK 路径** ⇒ 拼出 `bin\x64\rc.exe` 这种没有
//! 盘符的相对路径 ⇒ 只报一句含糊的「系统找不到指定的路径 (os error 3)」。
//! 它的 `set_toolkit_path()` 在 `new()` **之后**才生效，救不回来。
//!
//! 所以这里全手写：扫目录找 SDK 的 `rc.exe`（不起任何进程），生成 .rc，
//! 编译成 .res，直接把 .res 的绝对路径交给链接器。
//!
//! ## ⚠️ 工程目录必须是纯 ASCII（曾经踩过）
//!
//! `rc.exe` 与 `link.exe` 都按 **ANSI** 解析路径，非 ASCII 会直接断掉：
//! · `rc.exe`：.rc 里写 `ICON "D:\work\自动处理暂停\…\icon.ico"`
//!   → `RC2135: file not found: D:\work\`
//! · `link.exe`：`/LIBPATH:<中文目录>` + `app.lib`
//!   → `LNK1181: 无法打开输入文件"app.lib"`
//!
//! 两者都会在**第一个反斜杠处**把路径截断，看起来像"文件不存在"，极易误判成
//! 路径写错了。因此工作区已迁到 `D:/work/MeowZanting`（纯 ASCII）。
//! ⚠️ **以后别把工程搬回中文目录** —— 一搬回来图标与版本信息就会静默丢失。

use std::path::{Path, PathBuf};
use std::process::Command;

fn main() {
    println!("cargo:rerun-if-changed=../../assets/icon.ico");
    println!("cargo:rerun-if-changed=../../assets/app.manifest");
    println!("cargo:rerun-if-changed=build.rs");

    // 只在 Windows 上嵌；别的平台没有 PE 资源节这回事。
    if !cfg!(target_os = "windows") {
        return;
    }
    let 图标 = Path::new("../../assets/icon.ico");
    if !图标.exists() {
        println!("cargo:warning=assets/icon.ico 不存在，跳过图标嵌入");
        return;
    }

    // 先自检工程路径是不是纯 ASCII —— 不合格就**明确说清楚**，
    // 别让 rc.exe 报一句误导人的「文件不存在」（见文件头 ③）。
    if !工程路径是_ascii() {
        println!(
            "cargo:warning=工程路径含非 ASCII 字符，rc.exe / link.exe 会截断它（RC2135 / LNK1181），\
             图标与版本信息将无法嵌入。请把工程移到纯 ASCII 目录。"
        );
        return;
    }

    let Ok(out) = std::env::var("OUT_DIR").map(PathBuf::from) else {
        return;
    };
    let Some(rc) = 找_rc() else {
        println!("cargo:warning=找不到 Windows SDK 的 rc.exe，跳过图标嵌入（功能不受影响）");
        return;
    };

    // ── 生成 .rc ──
    // ⚠️ rc.exe 按 ANSI 读 .rc ⇒ 内容必须**纯 ASCII**，引用的路径也得是 ASCII。
    //    用绝对路径而不是相对路径，省得受调用方 cwd 影响。
    let 图标绝对 = 绝对化(图标);
    let 清单绝对 = 绝对化(Path::new("../../assets/app.manifest"));
    let mut 文本 = format!(
        "IDI_APP_ICON ICON \"{}\"\n\n",
        转义(&图标绝对.display().to_string())
    );
    文本.push_str(&版本信息块());
    if 清单绝对.exists() {
        文本.push_str(&format!(
            "\n1 RT_MANIFEST \"{}\"\n",
            转义(&清单绝对.display().to_string())
        ));
    } else {
        println!("cargo:warning=assets/app.manifest 不存在，只嵌图标与版本信息");
    }

    if std::fs::write(out.join("app.rc"), 文本.as_bytes()).is_err() {
        println!("cargo:warning=写 app.rc 失败，跳过图标嵌入");
        return;
    }

    // ── 编译 .res ──
    let res文件 = out.join("app.res");
    match Command::new(&rc)
        .current_dir(&out)
        .arg("/fo")
        .arg("app.res")
        .arg("app.rc")
        .output()
    {
        Ok(o) if o.status.success() => {
            // 直接把 .res 的绝对路径交给链接器，**不用** `link-search` +
            // `link-lib` 那对指令 —— 那会把（可能含中文的）OUT_DIR 塞进 LIBPATH。
            println!("cargo:rustc-link-arg-bins={}", res文件.display());
        }
        Ok(o) => println!(
            "cargo:warning=rc.exe 编译失败：{}",
            String::from_utf8_lossy(&o.stderr).trim()
        ),
        Err(e) => println!("cargo:warning=起 rc.exe 失败：{e}"),
    }
}

/// `D:\work\自动处理暂停\暂停喵` → false
fn 工程路径是_ascii() -> bool {
    std::env::var("CARGO_MANIFEST_DIR").unwrap_or_default().is_ascii()
}

/// 相对路径 → 绝对路径
fn 绝对化(p: &Path) -> PathBuf {
    if p.is_absolute() {
        return p.to_path_buf();
    }
    match std::env::var("CARGO_MANIFEST_DIR") {
        Ok(根) => PathBuf::from(根).join(p),
        Err(_) => p.to_path_buf(),
    }
}

/// .rc 里字符串字面量的转义（只处理反斜杠与引号，够 Windows 路径用）
fn 转义(s: &str) -> String {
    s.replace('\\', "\\\\").replace('"', "\\\"")
}

/// VERSIONINFO 块。
///
/// ⚠️ 这里**只放 ASCII**：rc.exe 用 ANSI 解析 .rc，中文字面量会被截断（实测同 ③）。
/// 中文产品名不靠这里 —— 文件名与 manifest 的 `<assemblyIdentity>` 已经带了。
fn 版本信息块() -> String {
    let v = env!("CARGO_PKG_VERSION");
    let (major, minor, patch) = 版本三元(v);
    format!(
        r#"1 VERSIONINFO
FILEVERSION {major},{minor},{patch},0
PRODUCTVERSION {major},{minor},{patch},0
FILEOS 0x4L
FILETYPE 0x1L
BEGIN
    BLOCK "StringFileInfo"
    BEGIN
        BLOCK "040904b0"
        BEGIN
            VALUE "CompanyName", "PauseMeow"
            VALUE "FileDescription", "PauseMeow - cut pause segments out of gameplay recordings"
            VALUE "FileVersion", "{v}"
            VALUE "InternalName", "pause-meow"
            VALUE "OriginalFilename", "pause-meow.exe"
            VALUE "ProductName", "PauseMeow"
            VALUE "ProductVersion", "{v}"
        END
    END
    BLOCK "VarFileInfo"
    BEGIN
        VALUE "Translation", 0x409, 1200
    END
END
"#
    )
}

/// `"0.1.0"` → `(0, 1, 0)`；解析不了的部分按 0
fn 版本三元(v: &str) -> (u32, u32, u32) {
    let mut it = v.split('.').map(|s| s.parse::<u32>().unwrap_or(0));
    (
        it.next().unwrap_or(0),
        it.next().unwrap_or(0),
        it.next().unwrap_or(0),
    )
}

/// 扫 `Windows Kits\10\bin\<版本>\<arch>\rc.exe`，按版本号取**最新**的那个。
///
/// 刻意**不用注册表**（`HKLM\...\Windows Kits\Installed Roots`）：
/// 在 Rust 里要么引 `winreg` 依赖，要么起 `reg.exe` —— 后者被安全策略拦死。
/// 目录遍历没有这个问题，而且 SDK 本来就装在固定位置。
fn 找_rc() -> Option<PathBuf> {
    let 子目录 = if cfg!(target_arch = "x86_64") { "x64" } else { "x86" };

    let mut 候选: Vec<(Vec<u32>, PathBuf)> = Vec::new();
    for 根 in sdk_根() {
        let Ok(版本们) = std::fs::read_dir(根.join("bin")) else {
            continue;
        };
        for 项 in 版本们.flatten() {
            let rc = 项.path().join(子目录).join("rc.exe");
            if !rc.exists() {
                continue;
            }
            // 版本目录名形如 `10.0.26100.0`，逐段转数字；转不动按 0
            let 名 = 项.file_name().to_string_lossy().into_owned();
            let 版本: Vec<u32> = 名.split('.').map(|s| s.parse().unwrap_or(0)).collect();
            候选.push((版本, rc));
        }
    }

    // 逐段比大小：`[10,0,26100,0] > [10,0,15063,0]`。
    // ⚠️ 不能比字符串 —— 那会让 "9.0" 判成比 "10.0" 大。
    候选.sort_by(|a, b| a.0.cmp(&b.0));
    候选.pop().map(|(_, p)| p)
}

/// SDK 的两个可能安装根（64 位系统上 `Program Files (x86)` 才是 Windows SDK 的老位置）
fn sdk_根() -> Vec<PathBuf> {
    let mut v = Vec::new();
    if let Ok(p) = std::env::var("ProgramFiles(x86)") {
        v.push(PathBuf::from(p).join(r"Windows Kits\10"));
    }
    if let Ok(p) = std::env::var("ProgramFiles") {
        v.push(PathBuf::from(p).join(r"Windows Kits\10"));
    }
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 版本号解析() {
        assert_eq!(版本三元("0.1.0"), (0, 1, 0));
        assert_eq!(版本三元("1.2.3"), (1, 2, 3));
        assert_eq!(版本三元("garbage"), (0, 0, 0));
        // 版本多于三段：只取前三段，第四段由 rc 侧补 0
        assert_eq!(版本三元("0.1.0.7"), (0, 1, 0));
    }

    /// 这条测试是本文件存在的**主要理由**：
    /// VERSIONINFO / .rc 里出现非 ASCII 字符，rc.exe 会解析失败，
    /// 而症状是「文件不存在」这种极易误判的报错。
    #[test]
    fn rc_文本必须是纯_ascii() {
        assert!(
            版本信息块().is_ascii(),
            "VERSIONINFO 里出现了非 ASCII 字符，rc.exe 会解析失败"
        );
    }

    #[test]
    fn 转义只处理反斜杠与引号() {
        assert_eq!(转义(r"C:\a\b.ico"), r"C:\\a\\b.ico");
        assert_eq!(转义(r#"a"b"#), r#"a\"b"#);
        // 普通字符不动
        assert_eq!(转义("plain/path.ico"), "plain/path.ico");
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