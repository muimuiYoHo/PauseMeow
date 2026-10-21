//! 暂停喵 —— 自动剪掉游戏录屏里的暂停段。
//!
//! ```text
//!   cargo run --release                        正常启动（**空界面**，要数据得自己开视频）
//!   cargo run --release -- --open <视频>         启动即分析指定视频
//!   cargo run --release -- --bench <视频>        无头跑完整判据，打印统计 + 导 CSV
//!   cargo run --release -- --dump [--open <视频>] egui 能力自检，打印报告后退出
//!   cargo run --release -- --ffcheck           只核查 ffmpeg（逐条候选结论）
//!   cargo run --release -- --ffget             下载定制 ffmpeg 到「喵干活的依赖」
//!   cargo run --release -- --ffget-mui         下载 ffmpeg_mui 到「喵干活的依赖」
//! ```
//!
//! ⚠️ 以前还有个「模拟分析」（`engine::sim` 造 2400 帧假数据）能让空界面看起来有内容，
//!    已整条删除；`--dump` 想点亮时间轴/曲线那几项自检，必须一起给 `--open <视频>`。
//!
//! # 生产端隐藏调试命令（2026-10-21）
//!
//! 发布版（release）对普通用户**不开放** `--bench / --export / --collect-test / --dump` 等
//! 调试/无头命令：只有 debug 构建、或显式设置 `ZT_DEV=1` 时才分发，否则按普通 GUI 启动
//! （`--open <视频>` 是用户功能，始终可用）。这样发布 exe 不会因为误带参数而写文件/
//! 触发上报/跑长任务。

#![allow(non_snake_case, non_upper_case_globals)]
// 项目命名约定（见 文档/架构与代码规范）：标识符用中文 + GPU/URL/QWORD/MB 等缩写；
// snake_case / UPPER_CASE 的 rustc 提示对中文命名没有意义，统一在 crate 级关掉。

mod acrylic;
mod collect; // 信息采集（10-20）：首次启动询问 + 喵加密
mod device; // 设备信息采集（10-20）：注册表 + Win32，不起进程 // 原生窗口效果（10-19）：新建项目窗的系统亚克力
mod app;
mod cli;
mod engine;
mod log; // 日志系统（10-18）：统一出口 + 信息码 + 落盘
mod log_codes; // 日志信息码表（唯一维护点）
mod log_text;
mod paths; // 程序目录（文件系统基础设施，2026-10-21 从 ffmpeg_setup 拆出）
mod platform; // 操作系统/平台能力（系统 build 等） // 引擎的进度/日志/结果文案（2026-10-21 从 ui_text 拆出：业务层不再依赖界面文案）
mod notify;
mod palette; // 独立颜色管理（10-20）：依赖/颜色.ini + 热更新 // 系统通知（10-18）：同套信息码，只给"值得打断"的事件
mod save; // 存档系统（10-19）：.MuiSave + 索引
mod selftest;
mod theme;
mod timeline;
mod ui_text;

use crate::log_codes as 码;

use eframe::egui;
/// 进程启动时刻（bench 计时用：量「墙钟 − 引擎内部耗时」的缺口分布）
static 启动时刻: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();

/// 距进程启动过了多少秒（没记上就返回 0）
pub(crate) fn 计算启动以来秒数() -> f64 {
    启动时刻
        .get()
        .map(|t| t.elapsed().as_secs_f64())
        .unwrap_or(0.0)
}

/// 命令行参数（**含 Git-Bash 路径防御**，2026-10-19）
///
/// Git-Bash 启动 Windows 程序时会把 `/d/x` 形式的参数自动转成 `D:\x`，但**含
/// `[` `]` 等字符的参数会被它判成"非路径"而跳过转换**——实测把
/// `测试集/[Sakurato] …！[01]….mkv` 原样传进来，ffmpeg 收到字面 `/d/work/…`
/// 直接 `No such file or directory`（表现是分析 0 帧、什么都不报）。CLI 侧统一补救。
/// 当前生效的 ZT_* 调试开关（启动快照用；没有就返回「无」）。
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

/// 本次启动的命令行模式（启动日志用；按 main 里各分支的先后顺序判断）。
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

/// 生产端是否允许调试/无头命令（纯函数，便于单测）。
///
/// * debug 构建：始终允许（开发调试）
/// * release：只有显式 `ZT_DEV=1` 才允许 —— 发布版对普通用户隐藏调试入口
fn 允许调试命令(是调试构建: bool, 环境值: Option<&str>) -> bool {
    是调试构建 || 环境值.map(|v| v.trim() == "1").unwrap_or(false)
}

fn 命令行参数() -> Vec<String> {
    std::env::args().map(|a| 规范化路径(&a)).collect()
}

/// `/d/work/x` → `D:/work/x`（只认「斜杠 + 单字母 + 斜杠」开头的形态，别的一律原样）。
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
    // 日志目录注入（唯一入口；必须早于任何一条日志，panic 钩子也算）
    let 日志目录路径 = crate::paths::依赖目录().join("日志");
    log::初始化日志目录(日志目录路径.clone());
    安装崩溃钩子();
    let _ = 启动时刻.set(std::time::Instant::now());
    let args: Vec<String> = 命令行参数();

    // ── Core：启动快照（版本 / 程序 / 工作目录 / 命令行 / 调试开关）──
    // 出问题时先看这几条，能直接判断「跑的是哪个 exe、什么参数、哪些 ZT_* 开着」。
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
    // 生产端隐藏调试命令：release + 未设 ZT_DEV 时，调试模式按 GUI 启动并留痕。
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
    // 日志目录探针：真的建一次、写一个探针文件再删掉（只影响启动，不阻塞）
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
    // 无头模式：由 cli 分发（--collect-test/--bench/--export/...）；None = 继续开 GUI。
    // 生产端（release 且未设 ZT_DEV=1）不开放这些调试入口。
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

    // 初始窗口尺寸：ZT_WIN 覆盖，否则屏幕 85%（拿不到显示器信息时 1380×920）。
    // 调试入口 ZT_WIN=900x600 用来复现"面板挤到极窄"的边界情况。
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
            // ⚠️ 主窗口**默认不透明**（2026-10-20 实测）：eframe/glow 的
            // `transparent` 在 Windows 上是 **layered 窗口**，而 DWM 的
            // **Mica（DWMSBT_MAINWINDOW）在 layered 窗口上不生效** ——
            // 结果就是"背景干没了"：只透出未模糊的桌面，面板底色也带不住。
            // 亚克力只在**原生子窗口**（新建项目 / 关于）上用 Acrylic，那边是好的。
            // ⚠️ **窗口不透明**（2026-10-20 实测结论）：
            // `with_transparent(true)` 会让窗口变成 **layered 窗口**，而 DWM 的
            // Acrylic / Mica **在 layered 窗口上不生效** —— 结果就是"透明的地方
            // 全黑"，既没有模糊也没有桌面。
            //
            // 两条路选一条（当前选前者）：
            // ① 不透明窗口 + `palette::预混` 管线（面板"半透明"靠预混模拟，
            //    配色有层次，但没有真模糊）；
            // ② 透明窗口 + 不要 backdrop（`ZT_CLEAR`），能看到桌面但**不模糊**、
            //    且窗口底色是黑。
            //
            // Acrylic 只留给**原生子窗口**（新建项目 / 关于），那边实测有模糊。
            v = v.with_transparent(false);
            // 打开位置 = **屏幕中心**（用户 2026-10-17 要求）。拿不到显示器
            // 信息就不设（交给系统默认位置）。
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
            // 渲染后端（glow 起来才有 GL 上下文；没有说明退回软件路径）
            码::记日志(
                码::渲染后端,
                if cc.gl.is_some() {
                    "OpenGL (glow)"
                } else {
                    "无 GL 上下文（软件/未知后端）"
                },
            );
            // 通知户口 + 应用图标 PNG 落到「依赖/图标/」——**应用初始化就做**
            // （用户定 2026-10-19：别等第一次通知才释放；通知图标已确认必须走
            //   图片文件路径，指 exe 是不认的）
            crate::notify::确保通知已注册();
            // 字体：系统字体优先，内嵌子集兜底（见 theme.rs）
            let 字体来源 = theme::安装字体(&cc.egui_ctx);
            // 默认深色（Premiere Pro 配色）；`ZT_THEME=light` 起浅色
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

/// 默认窗口尺寸 = 屏幕的 60% 宽 / 60% 高。
///
/// ⚠️ **不能用 winit 查**：winit 0.30 的 `EVENT_LOOP_CREATED` 是**进程级 one-shot**，
/// 自己建一个 EventLoop 去问显示器，之后 eframe 再建就会拿到
/// `WinitEventLoop(RecreationAttempt)` 直接起不来（实测踩过）。
/// 所以这里直接问操作系统：Windows 走 `GetSystemMetrics`，其余平台退回固定尺寸。
/// 默认窗口尺寸 = 屏幕的 **85%**（用户 2026-10-17 定）。
fn 屏幕默认尺寸() -> [f32; 2] {
    let 兜底 = [1380.0, 920.0];
    #[cfg(windows)]
    {
        // SM_CXSCREEN = 0, SM_CYSCREEN = 1（主显示器像素）
        // 先试着走"工作区"（排除任务栏），拿不到再退回整屏
        #[link(name = "user32")]
        extern "system" {
            fn GetSystemMetrics(nIndex: i32) -> i32;
        }
        let (w, h) = unsafe {
            // SPI_GETWORKAREA 要 SystemParametersInfo，这里用更简单的整屏
            (GetSystemMetrics(0), GetSystemMetrics(1))
        };
        if w > 0 && h > 0 {
            return [w as f32 * 0.85, h as f32 * 0.85];
        }
    }
    兜底
}

/// 窗口默认位置 = **屏幕中心**（用户 2026-10-17 要求）。
///
/// 与 [`屏幕默认尺寸`] 同源（`GetSystemMetrics` 主显示器），拿不到显示器信息
/// 返回 None（不设位置，交给系统）。多显示器时按主屏中心算（简单口径）。
/// ⚠️ 传入的是**窗口内尺寸**，而 `with_position` 定位的是含边框的窗口外框——
/// 会有约「标题栏/2」的偏移（几十像素级），视觉居中足够；想要像素级居中得等
/// 窗口创建后按 outer_size 校正，收益不值。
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

/// 把 panic 变成「看得见的东西」—— GUI 程序没有控制台，
/// 原来一出错就是静静地消失（用户口中的"闪退"）。
/// 现在：控制台打印 + 落盘到临时目录 + 弹窗直接告诉用户。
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
        // 弹窗要短，详细内容在日志里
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


/// 无头跑完整判据，打印统计并导出逐帧 CSV（便于与 Python 探针逐帧对照）
/// 矩阵表的一行











/// 载入应用图标（借自 `D:/work/MeowNovels`，512×512 PNG）
///
/// 这里是**窗口/任务栏图标**（运行时生效）。`.exe` 文件本身的图标要等 P3 打包时
/// 用 `assets/icon.ico`（6 个尺寸）走资源编译。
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

/// 命令行解析/规范化测试（纯函数，不启动 GUI、不读环境变量）。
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
        // 优先级：自检类先于 bench（与跑无头模式的分发顺序一致）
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
        // 已是 Windows 形态 / 普通参数 / 形态不符 → 原样
        assert_eq!(规范化路径("D:\\work\\x"), "D:\\work\\x");
        assert_eq!(规范化路径("--bench"), "--bench");
        assert_eq!(规范化路径("/"), "/");
        assert_eq!(规范化路径("/a"), "/a");
        assert_eq!(规范化路径("/1abc/x"), "/1abc/x");
    }
}
