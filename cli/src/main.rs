//! 无头入口喵 调试命令要 ZT_DEV=1 才给用（原 main 的无头入口迁移）
//!
//! gui 壳在 src-tauri；这里是 bench/export/ffmpeg/grab 等调试子命令的独立入口。

#![allow(non_snake_case, non_upper_case_globals)]

mod bench;
mod export;
mod ffmpeg;
mod grab;

use gui_shell::application;
use gui_shell::domain::log_codes as 日志;
use gui_shell::infrastructure::{log, notify, paths};
use gui_shell::infrastructure::hw;

use self::bench::{run_bench, run_hudbench, run_matrix};
use self::export::run_export;
use self::ffmpeg::{run_ffcheck, run_ffget, run_ffget_mui};
use self::grab::run_grab;

static 启动时刻: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();

pub(crate) fn 计算启动以来秒数() -> f64 {
    启动时刻
        .get()
        .map(|t| t.elapsed().as_secs_f64())
        .unwrap_or(0.0)
}

pub(crate) fn 退出错误(文: impl std::fmt::Display) -> ! {
    eprintln!("✗ {文}");
    std::process::exit(1);
}

fn 收集调试开关() -> String {
    let mut 开关: Vec<String> = std::env::vars()
        .filter(|(名, _)| 名.starts_with("ZT_"))
        .map(|(名, 值)| format!("{名}={值}"))
        .collect();
    开关.sort();
    if 开关.is_empty() {
        "无".to_owned()
    } else {
        开关.join(" ")
    }
}

fn 判断命令行模式(args: &[String]) -> &'static str {
    let 有 = |名: &str| args.iter().any(|a| a == 名);
    if 有("--collect-test") {
        "信息采集自检"
    } else if 有("--notify-test") {
        "系统通知自检"
    } else if 有("--bench") || 有("--analyze") {
        if 有("--matrix") { "判据矩阵" } else { "无头分析" }
    } else if 有("--grab") {
        "抓帧"
    } else if 有("--ffcheck") {
        "ffmpeg 能力核查"
    } else if 有("--hudbench") {
        "HUD 探针"
    } else if 有("--hw") {
        "硬件探针"
    } else if 有("--export") {
        "无头导出"
    } else if 有("--ffget-mui") {
        "下载 ffmpeg_mui"
    } else if 有("--ffget") {
        "下载 ffmpeg"
    } else if 有("--dump") {
        "界面自检"
    } else {
        "无命令"
    }
}

fn 允许调试命令(是调试构建: bool, 环境值: Option<&str>) -> bool {
    是调试构建 || 环境值.map(|v| v.trim() == "1").unwrap_or(false)
}

fn 命令行参数() -> Vec<String> {
    std::env::args().map(|a| 规范化路径(&a)).collect()
}

fn 规范化路径(a: &str) -> String {
    let b = a.as_bytes();
    if b.len() >= 3 && b[0] == b'/' && b[1].is_ascii_alphabetic() && b[2] == b'/' {
        let mut s = String::with_capacity(a.len());
        s.push((b[1] as char).to_ascii_uppercase());
        s.push(':');
        s.push_str(&a[2..]);
        return s;
    }
    a.to_owned()
}

fn main() {
    let 日志目录路径 = paths::依赖目录().join("日志");
    log::初始化日志目录(日志目录路径.clone());
    log::安装崩溃钩子();
    let _ = 启动时刻.set(std::time::Instant::now());
    let args: Vec<String> = 命令行参数();

    let 编译版本 = env!("CARGO_PKG_VERSION");
    let 程序路径 = std::env::current_exe()
        .map(|p| p.display().to_string())
        .unwrap_or_else(|_| "?".to_owned());
    let 当前目录 = std::env::current_dir()
        .map(|p| p.display().to_string())
        .unwrap_or_else(|_| "?".to_owned());
    日志::记(
        "Info-Core-018",
        format!(
            "PauseMeow（暂停喵）无头入口 · 版本 {编译版本} · pid {} · 程序 {程序路径} · 工作目录 {当前目录} · 参数 {args:?} · 调试开关 {}",
            std::process::id(),
            收集调试开关(),
        ),
    );

    let 开发模式 = 允许调试命令(
        cfg!(debug_assertions),
        std::env::var("ZT_DEV").ok().as_deref(),
    );
    let 命令模式 = 判断命令行模式(&args);
    if 开发模式 {
        日志::记("Info-Core-020", 命令模式);
    } else {
        日志::记(
            "Info-Core-020",
            format!("{命令模式}（生产端隐藏调试命令，须 ZT_DEV=1）"),
        );
    }

    let 探针路径 = 日志目录路径.join(".写盘探针");
    let 日志可写 = std::fs::create_dir_all(&日志目录路径).is_ok()
        && std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&探针路径)
            .is_ok();
    let _ = std::fs::remove_file(&探针路径);
    if 日志可写 {
        日志::记("Info-Core-019", 日志目录路径.display().to_string());
    } else {
        日志::记(
            "Warn-Core-007",
            format!("{} 不可写 —— 日志可能写不进去", 日志目录路径.display()),
        );
    }

    if !开发模式 {
        日志::记("Info-Core-003", "调试命令须 ZT_DEV=1 才可用（release 默认隐藏）");
        std::process::exit(2);
    }
    if 跑无头模式(&args).is_none() {
        日志::记(
            "Info-Core-003",
            "未识别的无头命令：--bench <视频> [--matrix] / --hudbench <视频> / --grab <视频> <帧号> / --export <视频> / --ffcheck / --ffget / --ffget-mui / --hw / --collect-test [邮] / --notify-test",
        );
        std::process::exit(2);
    }
}

fn 跑无头模式(args: &[String]) -> Option<()> {

    if args.iter().any(|a| a == "--collect-test") {
        let 邮 = args
            .iter()
            .skip_while(|a| *a != "--collect-test")
            .nth(1)
            .cloned()
            .unwrap_or_else(|| "test@example.com".to_string());
        let 服务 = application::collect::信息采集服务::default();
        println!("读取上报地址：{}", 服务.上报地址());
        match 服务.上报(&邮) {
            Ok(回执) => println!("✓ {}", 回执.摘要()),
            Err(错误) => println!("✗ {错误}"),
        }
        return Some(());
    }

    if args.iter().any(|a| a == "--notify-test") {
        notify::发送系统通知(
            "Info-Data-012",
            "600 帧 / 1028 ms · 1.0s · 19.5× 实时（自检）",
        );
        return Some(());
    }

    if let Some(i) = args.iter().position(|a| a == "--bench" || a == "--analyze") {
        if let Some(p) = args.get(i + 1) {

            if args.iter().any(|a| a == "--matrix") {
                run_matrix(p);
                return Some(());
            }
            run_bench(p);
            日志::记("Info-Core-002", format!("启动→run_bench返回: {:.3}s", 计算启动以来秒数()));
            return Some(());
        }
        日志::记("Info-Core-003", "--bench <视频路径> [--matrix] [--skip N] [--rule 0|1] [--k N] [--dhw N] [--chw N] [--pool N] [--cthreads N");
        std::process::exit(2);
    }

    if let Some(i) = args.iter().position(|a| a == "--grab") {
        let p = args.get(i + 1);
        let f: usize = args.get(i + 2).and_then(|s| s.parse().ok()).unwrap_or(0);
        if let Some(p) = p {
            run_grab(p, f);
            return Some(());
        }
        日志::记("Info-Core-003", "--grab <视频路径> <帧号>");
        std::process::exit(2);
    }

    if args.iter().any(|a| a == "--ffcheck") {
        run_ffcheck();
        return Some(());
    }

    if let Some(i) = args.iter().position(|a| a == "--hudbench") {
        let p = args.get(i + 1);
        if let Some(p) = p {
            run_hudbench(p);
            return Some(());
        }
        日志::记("Info-Core-003", "--hudbench <视频路径> [--帧数 N]");
        std::process::exit(2);
    }

    if args.iter().any(|a| a == "--hw") {
        hw::打印方案();
        return Some(());
    }

    if let Some(i) = args.iter().position(|a| a == "--export") {
        let Some(p) = args.get(i + 1) else {
            日志::记("Info-Core-003", "--export <视频> [选项]");
            std::process::exit(2);
        };
        let 后 = &args[i + 2..];
        let 数值 = |键: &str, 缺: usize| -> usize {
            后.iter()
                .position(|a| a == 键)
                .and_then(|j| 后.get(j + 1))
                .and_then(|s| s.parse().ok())
                .unwrap_or(缺)
        };
        run_export(
            p,
            后.windows(2)
                .find(|w| w[0] == "--out")
                .map(|w| w[1].clone())
                .unwrap_or_else(|| "导出测试.mp4".to_owned()),
            数值("--codec", 0),
            数值("--format", 0),
            数值("--dhw", 0),
            数值("--chw", 0),
            数值("--cthreads", hw::默认线程()),
            数值("--container", 0),
            !后.iter().any(|a| a == "--no-audio"),

            后.iter().any(|a| a == "--audio-full"),

            数值("--audio-format", 0),

            后.iter()
                .any(|a| a == "--lossless" || a == "--no-copy")
                .then_some(1usize)
                .unwrap_or(0),

            数值("--sr", 0),
            数值("--interp", 0),

            数值("--cpu-seg", 2),
            后.iter()
                .position(|a| a == "--fps")
                .and_then(|j| 后.get(j + 1))
                .and_then(|s| s.parse::<f32>().ok())
                .unwrap_or(30.0),
        );
        return Some(());
    }

    if args.iter().any(|a| a == "--ffget") {
        run_ffget();
        return Some(());
    }

    if args.iter().any(|a| a == "--ffget-mui") {
        run_ffget_mui();
        return Some(());
    }

    None
}

#[cfg(test)]
mod 命令行测试 {
    use super::*;

    fn 参数(v: &[&str]) -> Vec<String> {
        v.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn 判断命令行模式_优先级与矩阵() {
        assert_eq!(判断命令行模式(&参数(&[])), "无命令");
        assert_eq!(判断命令行模式(&参数(&["--bench", "a.mp4"])), "无头分析");
        assert_eq!(判断命令行模式(&参数(&["--analyze", "a.mp4"])), "无头分析");
        assert_eq!(
            判断命令行模式(&参数(&["--bench", "a.mp4", "--matrix"])),
            "判据矩阵"
        );
        assert_eq!(判断命令行模式(&参数(&["--export", "a.mp4"])), "无头导出");
        assert_eq!(判断命令行模式(&参数(&["--dump"])), "界面自检");
        assert_eq!(判断命令行模式(&参数(&["--collect-test"])), "信息采集自检");

        assert_eq!(
            判断命令行模式(&参数(&["--bench", "a.mp4", "--collect-test"])),
            "信息采集自检"
        );
    }

    #[test]
    fn 允许调试命令_仅debug或显式ZT_DEV() {
        assert!(允许调试命令(true, None), "debug 构建始终允许");
        assert!(允许调试命令(true, Some("0")), "debug 构建不受环境值影响");
        assert!(!允许调试命令(false, None), "release 默认隐藏");
        assert!(!允许调试命令(false, Some("0")));
        assert!(!允许调试命令(false, Some("true")), "只认 1，避免误开");
        assert!(允许调试命令(false, Some("1")));
        assert!(允许调试命令(false, Some(" 1 ")), "允许前后空白");
    }

    #[test]
    fn 规范化路径_gitbash形态转windows() {
        assert_eq!(规范化路径("/d/work/x"), "D:/work/x");
        assert_eq!(规范化路径("/c/Users/a b/c.mkv"), "C:/Users/a b/c.mkv");

        assert_eq!(规范化路径("D:\\work\\x"), "D:\\work\\x");
        assert_eq!(规范化路径("--bench"), "--bench");
        assert_eq!(规范化路径("/"), "/");
        assert_eq!(规范化路径("/a"), "/a");
        assert_eq!(规范化路径("/1abc/x"), "/1abc/x");
    }
}
