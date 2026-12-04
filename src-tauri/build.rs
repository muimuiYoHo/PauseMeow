//! 构建脚本喵 tauri-build（生成上下文/能力/图标资源）+ 应用清单覆盖。
//!
//! ## Windows 资源（图标 / VERSIONINFO / 清单）都由 tauri-build 嵌入
//!
//! 历史上本文件手写 rc.exe 扫描（见 git 历史），原因有二：
//!
//! 1. winres 0.1 的 WindowsResource::new() 会**起 reg.exe 子进程**查
//!    HKLM\SOFTWARE\Microsoft\Windows Kits\Installed Roots，本机安全策略把
//!    reg.exe 拉黑 ⇒ 拿不到 SDK 路径 ⇒ 拼出没有盘符的相对路径。
//! 2. 旧壳（egui 期）没有别的资源编译需求。
//!
//! 接入 Tauri 后 tauri-build 成为**必需**的 build-dependency（generate_context!
//! 依赖它生成上下文）。它经 tauri-winres → embed-resource 嵌资源，而
//! embed-resource 查 SDK 用的是**进程内** vswhom/winreg（不起 reg.exe 子进程），
//! 再调 rc.exe 编译 —— 与手写方案调的是同一个 rc.exe，无安全策略问题。
//! 它会无条件嵌入 VERSIONINFO（读 tauri.conf 的 version/productName）与图标
//! （读 bundle.icon），因此手写方案若保留会**资源 ID 重复**（VERSIONINFO 1 /
//! RT_MANIFEST 1），链接期直接冲突。故整体下线手写方案，只保留两件事：
//!
//! - 用 `assets/app.manifest` **覆盖** tauri 默认清单（默认清单只有公共控件依赖，
//!   缺 PerMonitorV2 DPI / UTF-8 代码页 / supportedOS 声明）；
//! - 纯 ASCII 自检（rc.exe 按 ANSI 解析 .rc，非 ASCII 会以「文件不存在」的
//!   假象失败 —— 曾经踩过，见下方测试）。
//!
//! ## ⚠️ 工程目录必须是纯 ASCII（曾经踩过）
//!
//! rc.exe 与 link.exe 都按 ANSI 解析路径，非 ASCII 会在第一个反斜杠处截断，
//! 报 RC2135 / LNK1181 这种极易误判的「找不到文件」。工作区已在纯 ASCII 路径
//! D:/work/MeowZanting；别搬回中文目录。

/// 应用清单：DPI 感知 + UTF-8 代码页 + supportedOS + 公共控件（与 tauri 默认清单合并）。
///
/// ⚠️ 内容必须纯 ASCII：这份文本会被 tauri-winres 写进 .rc 交给 rc.exe（ANSI 解析）。
const 应用清单: &str = include_str!("../assets/app.manifest");

fn main() {
    println!("cargo:rerun-if-changed=../assets/app.manifest");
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

    let 属性 = tauri_build::Attributes::new().windows_attributes(
        tauri_build::WindowsAttributes::new().app_manifest(应用清单),
    );
    if let Err(e) = tauri_build::try_build(属性) {
        panic!("tauri-build 失败：{e:#}");
    }

    编译_cpp_模块();
}

/// 可选 C++ 加速模块（NCC 内核）。
///
/// 三条约束决定它必须是「可选」的：
/// 1. 静态库要和 rustc 的 MSVC ABI 对齐 → 只能用 cl.exe（mingw 的 .a 与 MSVC 链接器混链会炸）；
/// 2. 没装 VS 的机器（CI / 别人 clone）不能因此编不过；
/// 3. 需要能一键关掉做 A/B（运行时 `ZT_NO_CPP_NCC=1`）。
///
/// 所以：编成了才定义 `has_cpp_ncc`，Rust 侧据此选择内核；编不成只发 warning，纯 Rust 照跑。
fn 编译_cpp_模块() {
    println!("cargo::rustc-check-cfg=cfg(has_cpp_ncc)");
    println!("cargo:rerun-if-changed=cpp/ncc.cpp");
    println!("cargo:rerun-if-changed=cpp/ncc.h");
    println!("cargo:rerun-if-env-changed=ZT_NO_CPP");

    if std::env::var("ZT_NO_CPP").is_ok() {
        println!("cargo:warning=ZT_NO_CPP 已设，跳过 C++ NCC 模块（纯 Rust 内核）");
        return;
    }

    let mut b = cc::Build::new();
    b.cpp(true)
        .file("cpp/ncc.cpp")
        .opt_level(3)
        .warnings(false);

    // 两套工具链都要能编：msvc 用 cl 的斜杠参数，gnu 用 gcc 的破折号参数。
    // 注意 AVX2 必须开在两个分支上——C++ 侧不做运行期探测，靠 Rust 侧查 CPU 特性后才进来。
    //
    // 标准选 C++23：
    // - MSVC 没有 `/std:c++23` 这个开关（只有 c++14/17/20/latest），`latest` 就是 C++23 档；
    // - g++ 有 `-std=c++23`；
    // - 实测同源文件 `c++20` 与 `latest` 反汇编 6150 行逐行相同 —— 换标准不影响代码生成。
    let 目标 = std::env::var("TARGET").unwrap_or_default();
    if 目标.contains("msvc") {
        b.flag_if_supported("/std:c++latest")
            .flag_if_supported("/EHsc")
            // 源文件是 UTF-8（注释含中文）；不给这条 MSVC 会按 936 代码页解析
            .flag_if_supported("/utf-8")
            .flag_if_supported("/arch:AVX2");
    } else {
        b.flag_if_supported("-std=c++23")
            .flag_if_supported("-mavx2")
            .flag_if_supported("-mfma");
    }

    match b.try_compile("pausemeow_ncc") {
        Ok(()) => println!("cargo:rustc-cfg=has_cpp_ncc"),
        Err(e) => println!(
            "cargo:warning=C++ NCC 模块未编译（{e}）——回退纯 Rust 内核，功能不受影响"
        ),
    }
}

/// `D:\work\自动处理暂停\暂停喵` → false
fn 工程路径是_ascii() -> bool {
    std::env::var("CARGO_MANIFEST_DIR").unwrap_or_default().is_ascii()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 这条测试是本文件存在的主要理由：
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
