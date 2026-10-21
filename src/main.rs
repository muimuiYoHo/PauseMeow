//! 程序入口喵 启动 分发 开窗口

#![allow(non_snake_case, non_upper_case_globals)]

mod acrylic;
mod collect;
mod device;
mod app;
mod cli;
mod engine;
mod log;
mod log_codes;
mod log_text;
mod paths;
mod platform;
mod notify;
mod palette;
mod save;
mod selftest;
mod theme;
mod timeline;
mod ui_text;

use crate::log_codes as 码;

use eframe::egui;

static 启动时刻: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();

pub(crate) fn 计算启动以来秒数() -> f64 {
    启动时刻
        .get()
        .map(|t| t.elapsed().as_secs_f64())
        .unwrap_or(0.0)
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
        "GUI"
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

fn main() -> eframe::Result<()> {

    let 日志目录路径 = crate::paths::依赖目录().join("日志");
    log::初始化日志目录(日志目录路径.clone());
    安装崩溃钩子();
    let _ = 启动时刻.set(std::time::Instant::now());
    let args: Vec<String> = 命令行参数();

    let 编译版本 = env!("CARGO_PKG_VERSION");
    let 程序路径 = std::env::current_exe()
        .map(|p| p.display().to_string())
        .unwrap_or_else(|_| "?".to_owned());
    let 当前目录 = std::env::current_dir()
        .map(|p| p.display().to_string())
        .unwrap_or_else(|_| "?".to_owned());
    码::记日志(
        码::启动环境快照,
        format!(
            "版本 {编译版本} · pid {} · 程序 {程序路径} · 工作目录 {当前目录} · 参数 {args:?} · 调试开关 {}",
            std::process::id(),
            收集调试开关(),
        ),
    );

    let 开发模式 = 允许调试命令(
        cfg!(debug_assertions),
        std::env::var("ZT_DEV").ok().as_deref(),
    );
    let 命令模式 = 判断命令行模式(&args);
    if 开发模式 || 命令模式 == "GUI" {
        码::记日志(码::命令行模式, 命令模式);
    } else {
        码::记日志(
            码::命令行模式,
            format!("{命令模式}（生产端隐藏调试命令，按 GUI 启动）"),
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
        码::记日志(码::日志目录排查, 日志目录路径.display().to_string());
    } else {
        码::记日志(
            码::日志目录异常,
            format!("{} 不可写 —— 日志可能写不进去", 日志目录路径.display()),
        );
    }

    if 开发模式 {
        if let Some(结果) = cli::跑无头模式(&args) {
            return 结果;
        }
    }
    let dump = 开发模式 && args.iter().any(|a| a == "--dump");
    let open_path = args
        .iter()
        .position(|a| a == "--open")
        .and_then(|i| args.get(i + 1))
        .cloned();

    let 初始尺寸 = std::env::var("ZT_WIN")
        .ok()
        .and_then(|s| {
            let mut it = s.split(['x', 'X', ',']);
            Some([
                it.next()?.trim().parse().ok()?,
                it.next()?.trim().parse().ok()?,
            ])
        })
        .unwrap_or_else(屏幕默认尺寸);
    let 初始位置 = 屏幕居中位置(初始尺寸);
    码::记日志(
        码::窗口参数,
        format!(
            "初始尺寸 {:.0}×{:.0} · 位置 {} · ZT_WIN={}",
            初始尺寸[0],
            初始尺寸[1],
            match 初始位置 {
                Some([x, y]) => format!("{x:.0},{y:.0}"),
                None => "交给系统默认".to_owned(),
            },
            std::env::var("ZT_WIN").unwrap_or_else(|_| "未设置".to_owned()),
        ),
    );
    let opts = eframe::NativeOptions {
        viewport: {
            let mut v = egui::ViewportBuilder::default()
                .with_inner_size(初始尺寸)
                .with_min_inner_size([960.0, 640.0])
                .with_title(ui_text::应用标题);

            v = v.with_transparent(false);

            if let Some(位置) = 初始位置 {
                v = v.with_position(位置);
            }
            if let Some(icon) = load_icon() {
                v = v.with_icon(std::sync::Arc::new(icon));
            }
            v
        },
        ..Default::default()
    };

    let 运行结果 = eframe::run_native(
        "zanting-miao",
        opts,
        Box::new(move |cc| {

            码::记日志(
                码::渲染后端,
                if cc.gl.is_some() {
                    "OpenGL (glow)"
                } else {
                    "无 GL 上下文（软件/未知后端）"
                },
            );

            crate::notify::确保通知已注册();

            let 字体来源 = theme::安装字体(&cc.egui_ctx);

            let 深色 = std::env::var("ZT_THEME").map(|v| v != "light").unwrap_or(true);
            theme::应用(&cc.egui_ctx, 深色);
            码::记日志(
                码::主题与字体,
                format!(
                    "{} · 字体来源：{字体来源}",
                    if 深色 { "深色" } else { "浅色" }
                ),
            );
            Ok(Box::new(app::App::new(cc, dump, open_path)))
        }),
    );
    码::记日志(
        码::程序退出,
        format!(
            "界面主循环结束 · 运行 {:.1}s · 结果 {}",
            计算启动以来秒数(),
            if 运行结果.is_ok() { "正常" } else { "报错" }
        ),
    );
    运行结果
}

// winit 的事件环只能建一次喵 别自己去问显示器 会起不来
fn 屏幕默认尺寸() -> [f32; 2] {
    let 兜底 = [1380.0, 920.0];
    #[cfg(windows)]
    {

        #[link(name = "user32")]
        extern "system" {
            fn GetSystemMetrics(nIndex: i32) -> i32;
        }
        let (w, h) = unsafe {

            (GetSystemMetrics(0), GetSystemMetrics(1))
        };
        if w > 0 && h > 0 {
            return [w as f32 * 0.85, h as f32 * 0.85];
        }
    }
    兜底
}

fn 屏幕居中位置(窗口: [f32; 2]) -> Option<[f32; 2]> {
    #[cfg(windows)]
    {
        #[link(name = "user32")]
        extern "system" {
            fn GetSystemMetrics(nIndex: i32) -> i32;
        }
        let (w, h) = unsafe { (GetSystemMetrics(0), GetSystemMetrics(1)) };
        if w > 0 && h > 0 {
            return Some([
                ((w as f32 - 窗口[0]) * 0.5).max(0.0),
                ((h as f32 - 窗口[1]) * 0.5).max(0.0),
            ]);
        }
    }
    #[cfg(not(windows))]
    {
        let _ = 窗口;
    }
    None
}

fn 安装崩溃钩子() {
    std::panic::set_hook(Box::new(|info| {
        let mut msg = format!("[panic] {info}\n");
        if let Some(loc) = info.location() {
            msg += &format!("  位置: {}:{}:{}\n", loc.file(), loc.line(), loc.column());
        }
        msg += "--- backtrace ---\n";
        msg += &std::backtrace::Backtrace::force_capture().to_string();
        码::记日志(码::程序崩溃, format!("{msg}"));

        let 路径 = std::env::temp_dir().join("zanting-miao-panic.log");
        let 落盘 = std::fs::write(&路径, &msg);
        let 提示 = match 落盘 {
            Ok(_) => format!("日志已写入：\n{}", 路径.display()),
            Err(e) => format!("日志写入失败：{e}"),
        };

        let _ = rfd::MessageDialog::new()
            .set_level(rfd::MessageLevel::Error)
            .set_title(ui_text::崩溃_标题)
            .set_description(format!(
                "{}\n\n{}\n\n{}",
                info,
                ui_text::崩溃_建议,
                提示
            ))
            .set_buttons(rfd::MessageButtons::Ok)
            .show();
    }));
}

pub(crate) fn load_icon() -> Option<egui::IconData> {
    use png::ColorType;
    let bytes: &[u8] = include_bytes!("../assets/icon.png");
    let mut dec = png::Decoder::new(std::io::Cursor::new(bytes));
    dec.set_transformations(png::Transformations::normalize_to_color8());
    let mut rdr = dec.read_info().ok()?;
    let pal: Option<Vec<u8>> = rdr.info().palette.as_ref().map(|p| p.to_vec());
    let mut raw = vec![0u8; rdr.output_buffer_size()];
    let info = rdr.next_frame(&mut raw).ok()?;
    let (w, h) = (info.width, info.height);
    let n = (w as usize) * (h as usize);
    let mut rgba = Vec::with_capacity(n * 4);
    match info.color_type {
        ColorType::Rgba => rgba.extend_from_slice(&raw[..n * 4]),
        ColorType::Rgb => {
            for i in 0..n {
                rgba.extend_from_slice(&[raw[i * 3], raw[i * 3 + 1], raw[i * 3 + 2], 255]);
            }
        }
        ColorType::Grayscale => {
            for i in 0..n {
                rgba.extend_from_slice(&[raw[i], raw[i], raw[i], 255]);
            }
        }
        ColorType::GrayscaleAlpha => {
            for i in 0..n {
                let v = raw[i * 2];
                rgba.extend_from_slice(&[v, v, v, raw[i * 2 + 1]]);
            }
        }
        ColorType::Indexed => {
            let pal = pal?;
            let alpha: Vec<u8> = rdr.info().trns.as_ref().map(|t| t.to_vec()).unwrap_or_default();
            for i in 0..n {
                let ix = raw[i] as usize;
                let c = &pal[ix * 3..ix * 3 + 3];
                rgba.extend_from_slice(&[
                    c[0],
                    c[1],
                    c[2],
                    alpha.get(ix).copied().unwrap_or(255),
                ]);
            }
        }
    }
    Some(egui::IconData { rgba, width: w, height: h })
}

#[cfg(test)]
mod 命令行测试 {
    use super::*;

    fn 参数(v: &[&str]) -> Vec<String> {
        v.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn 判断命令行模式_优先级与矩阵() {
        assert_eq!(判断命令行模式(&参数(&[])), "GUI");
        assert_eq!(判断命令行模式(&参数(&["--open", "x.mp4"])), "GUI");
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
