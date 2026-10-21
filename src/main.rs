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

#![allow(non_snake_case, non_upper_case_globals)]
// 项目命名约定（见 文档/架构与代码规范）：标识符用中文 + GPU/URL/QWORD/MB 等缩写；
// snake_case / UPPER_CASE 的 rustc 提示对中文命名没有意义，统一在 crate 级关掉。

mod acrylic;
mod collect; // 信息采集（10-20）：首次启动询问 + 喵加密
mod device; // 设备信息采集（10-20）：注册表 + Win32，不起进程 // 原生窗口效果（10-19）：新建项目窗的系统亚克力
mod app;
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
use std::io::Write;
use std::sync::{Arc, Mutex};
/// 进程启动时刻（bench 计时用：量「墙钟 − 引擎内部耗时」的缺口分布）
static 启动时刻: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();

/// 距进程启动过了多少秒（没记上就返回 0）
fn 计算启动以来秒数() -> f64 {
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
    码::记日志(码::命令行模式, 判断命令行模式(&args));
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
    // `--collect-test [邮箱]`：信息采集上报自检（真发一次 HTTP，打印服务端回复）
    if args.iter().any(|a| a == "--collect-test") {
        let 邮 = args
            .iter()
            .skip_while(|a| *a != "--collect-test")
            .nth(1)
            .cloned()
            .unwrap_or_else(|| "test@example.com".to_string());
        let 服务 = collect::service::信息采集服务::default();
        println!("读取上报地址：{}", 服务.上报地址());
        match 服务.上报(&邮) {
            Ok(回执) => println!("✓ {}", 回执.摘要()),
            Err(错误) => println!("✗ {错误}"),
        }
        return Ok(());
    }

    // `--notify-test`：系统通知自检（真弹一条，走完整的"共用信息码"链路）
    if args.iter().any(|a| a == "--notify-test") {
        notify::发送系统通知(
            码::分析完成,
            "600 帧 / 1028 ms · 1.0s · 19.5× 实时（自检）",
        );
        return Ok(());
    }

    if let Some(i) = args.iter().position(|a| a == "--bench" || a == "--analyze") {
        if let Some(p) = args.get(i + 1) {
            // `--matrix` = 把「跳帧判据 × 窗口 × 抽样步长」整张表跑完，
            // 拿逐帧全算当基准，量出「省了多少时间 / 少删了哪些帧」。
            if args.iter().any(|a| a == "--matrix") {
                return run_matrix(p);
            }
            let r = run_bench(p);
            码::记日志(码::启动计时, format!("启动→run_bench返回: {:.3}s", 计算启动以来秒数()));
            return r;
        }
        码::记日志(码::用法提示, "--bench <视频路径> [--matrix] [--skip N] [--rule 0|1] [--k N] [--dhw N] [--chw N] [--pool N] [--cthreads N]");
        std::process::exit(2);
    }

    // 无头取帧：验证「时间轴指针 → 预览」这条链路（不受 GUI 影响）
    if let Some(i) = args.iter().position(|a| a == "--grab") {
        let p = args.get(i + 1);
        let f: usize = args.get(i + 2).and_then(|s| s.parse().ok()).unwrap_or(0);
        if let Some(p) = p {
            return run_grab(p, f);
        }
        码::记日志(码::用法提示, "--grab <视频路径> <帧号>");
        std::process::exit(2);
    }

    // 无头核查 ffmpeg（含候选逐条结论）—— 验证「能力核查」这条链路
    if args.iter().any(|a| a == "--ffcheck") {
        return run_ffcheck();
    }

    // 并行探针：量第 2 遍那笔定点匹配（NCC）的**并行加速比**。
    // ⚠️ 结论已经写进 README：NCC 本身能并行到 5.56×（16 线程），但**端到端没用** ——
    //    本机分析已 CPU 饱和，真正的工作池实现过、量过，逐项平局后**已删除**。
    //    这个探针留着是为了以后换机器/换素材时能重跑一遍。
    if let Some(i) = args.iter().position(|a| a == "--hudbench") {
        let p = args.get(i + 1);
        if let Some(p) = p {
            return run_hudbench(p);
        }
        码::记日志(码::用法提示, "--hudbench <视频路径> [--帧数 N]");
        std::process::exit(2);
    }

    // 无头打印本机硬件（CPU/GPU 型号）—— 验证注册表读取这条链路。
    // 不起图形界面，所以可以在没有显示器/远程桌面里跑。
    if args.iter().any(|a| a == "--hw") {
        engine::hw::打印方案();
        return Ok(());
    }

    // 无头导出：跑完整判据 → 直接调engine::export → 打印结果。
    // GUI 里的导出按钮不好自动点，而导出是**最容易出错的一段**
    // （滤镜图拼接 / 音频分支 / 参数拼装），所以必须有一条无头通路。
    //
    //   --export <视频> [--out名] [--codec N] [--format N] [--dhw N] [--chw N] [--pool N] [--cthreads N]
    //          [--seg N] [--gpu-seg N] [--gpu-seg-idx K] [--skip N] [--noskip] [--skiplf]
    //          （GPU 混合：`--gpu-seg 1 --seg 4 --cthreads 32` + `ZT_FFMPEG_MUI` → 分析提速近 2×）
    //          [--container N] [--no-audio] [--lossless] [--fps N] [--sr N] [--interp N] [--cpu-seg N]
    //          （`--lossless` = 视觉无损档；默认 = 关键帧直通。旧旗标 `--no-copy` 等价于 --lossless）
    //          （`--codec 3` = DLSS 档；`--sr 0|1|2|3` = 超分 DLAA/×2/×4/×8；`--interp 0|1|2` = 帧生成 1×/2×/4×）
    //          （`--codec` = 导出硬件档：0=CPU 1=GPU 2=CUDA〔硬解+硬编〕3=DLSS〔未接入，会拒绝〕）
    //
    // ⚠️ 原来的 `--preset` / `--quality` 两个开关**已删除**：
    //    视频参数不再有可调档位 —— 编码一律无损（「编码效率选择」两档都零损失）。
    //    这两个参数现在传了也无效（不再解析），保留删除痕迹是为了让人知道
    //    「不是忘了实现」，而是产品决策上砍掉了。
    if let Some(i) = args.iter().position(|a| a == "--export") {
        let Some(p) = args.get(i + 1) else {
            码::记日志(码::用法提示, "--export <视频> [选项]");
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
        let r = run_export(
            p,
            后.windows(2)
                .find(|w| w[0] == "--out")
                .map(|w| w[1].clone())
                .unwrap_or_else(|| "导出测试.mp4".to_owned()),
            数值("--codec", 0),
            数值("--format", 0),
            数值("--dhw", 0),
            数值("--chw", 0),
            数值("--cthreads", engine::hw::默认线程()),
            数值("--container", 0),
            !后.iter().any(|a| a == "--no-audio"),
            // `--audio-full`：音频完整导出（源音频不剪，整条导出为独立音频文件）
            后.iter().any(|a| a == "--audio-full"),
            // `--audio-format N`：完整导出格式（0=跟随原格式 1=FLAC 2=WAV 3=MP3 4=AAC）
            数值("--audio-format", 0),
            // 编码效率：默认 0 = 关键帧直通（吸附内建，直通失败自动转视觉无损）；
            // `--lossless`（或其前身 `--no-copy`）→ 1 = 视觉无损（不直通、切点帧精确）。
            后.iter()
                .any(|a| a == "--lossless" || a == "--no-copy")
                .then_some(1usize)
                .unwrap_or(0),
            // DLSS 链（`--codec 3` 时生效）：
            // `--sr 0|1|2` = 超分倍数 ×2/×4/×8（默认 0）；`--interp 0|1|2` = 插帧 关/60/120（默认 0）
            数值("--sr", 0),
            数值("--interp", 0),
            // `--cpu-seg N`：CPU 档并行分段数 1~4（默认 2；仅 CPU 编码路径生效）
            数值("--cpu-seg", 2),
            后.iter()
                .position(|a| a == "--fps")
                .and_then(|j| 后.get(j + 1))
                .and_then(|s| s.parse::<f32>().ok())
                .unwrap_or(30.0),
        );
        return r;
    }

    // 无头下载定制 ffmpeg 到「喵干活的依赖」—— 验证「下载 + 校验 + 解压」这条链路
    if args.iter().any(|a| a == "--ffget") {
        return run_ffget();
    }
    // 无头下载 ffmpeg_mui（分片+断点续传，直链兜底）
    if args.iter().any(|a| a == "--ffget-mui") {
        return run_ffget_mui();
    }

    let dump = args.iter().any(|a| a == "--dump");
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

/// 无头取一帧并写成 PNG —— 用来验证「时间轴指针 → 预览」的取帧逻辑
fn run_grab(path: &str, frame: usize) -> eframe::Result<()> {
    let ff = engine::decode::resolve_ffmpeg("").expect("未找到 ffmpeg");
    let t0 = std::time::Instant::now();
    let pf = engine::preview::decode_one(&ff, path, frame, 30.0).expect("取帧失败");
    let ms = t0.elapsed().as_secs_f64() * 1000.0;

    let out = format!("grab_{}.png", frame);
    let file = std::fs::File::create(&out).expect("建文件失败");
    let mut enc = png::Encoder::new(std::io::BufWriter::new(file), pf.w as u32, pf.h as u32);
    enc.set_color(png::ColorType::Rgb);
    enc.set_depth(png::BitDepth::Eight);
    let mut w = enc.write_header().expect("写 PNG 头失败");
    w.write_image_data(&pf.rgb).expect("写 PNG 数据失败");

    println!("帧 {} → {}  ({}×{}, 耗时 {:.0} ms)", frame, out, pf.w, pf.h, ms);
    Ok(())
}

/// 无头跑完整判据，打印统计并导出逐帧 CSV（便于与 Python 探针逐帧对照）
/// 矩阵表的一行
struct 跑次 {
    名: String,
    毫秒: f64,
    实算: usize,
    段: usize,
    删: usize,
    /// 基准删了、这次没删的帧数（**漏删**，越少越好）
    漏删: usize,
    /// 这次删了、基准没删的帧数（**误删**，必须为 0）
    误删: usize,
}

/// 造一个矩阵配置（界面里判据/k 已定稿隐藏，这里靠 CLI 复现做 A/B）。
fn 构建配置(名: &str, skip: usize, 判据: engine::跳帧判据, k: usize) -> (String, engine::Cfg) {
    let mut c = engine::Cfg::default();
    c.skip = skip;
    c.跳帧判据 = 判据;
    c.跳帧子步长 = k;
    (名.to_owned(), c)
}

/// 跑一次完整分析（阻塞到出结果），把结论压成一行；顺便把 `Analysis` 交回给出题人。
fn 跑一次分析(
    path: &str,
    ff: &str,
    cfg: engine::Cfg,
    名: &str,
    基准: Option<&engine::Analysis>,
) -> (跑次, Option<engine::Analysis>) {
    let 共享状态 = Arc::new(Mutex::new(engine::Shared::default()));
    engine::安装日志显示端(&共享状态);
    let t0 = std::time::Instant::now();
    engine::spawn_real(共享状态.clone(), path.to_string(), ff.to_string(), 30.0, cfg);
    loop {
        std::thread::sleep(std::time::Duration::from_millis(300));
        let (running, done) = {
            let g = 共享状态.lock().unwrap_or_else(|e| e.into_inner());
            (g.running, g.result.is_some())
        };
        if !running && done {
            break;
        }
        if t0.elapsed().as_secs() > 3600 {
            码::记日志(码::关闭窗口超时, format!("超时: {名}"));
            break;
        }
    }
    let 毫秒 = t0.elapsed().as_secs_f64() * 1000.0;
    let g = 共享状态.lock().unwrap_or_else(|e| e.into_inner());
    let Some(r) = g.result.clone() else {
        return (
            跑次 { 名: 名.into(), 毫秒, 实算: 0, 段: 0, 删: 0, 漏删: 0, 误删: 0 },
            None,
        );
    };
    let 是删 = |s: u8| s == engine::FRAME_AUTO_DEL || s == engine::FRAME_MANUAL_DEL;
    let 删 = r.states.iter().filter(|s| 是删(**s)).count();
    let (漏删, 误删) = match 基准 {
        None => (0, 0),
        Some(b) => {
            let n = r.states.len().min(b.states.len());
            let (mut 漏, mut 误) = (0usize, 0usize);
            for i in 0..n {
                let (我, 基) = (是删(r.states[i]), 是删(b.states[i]));
                if 基 && !我 {
                    漏 += 1;
                }
                if !基 && 我 {
                    误 += 1;
                }
            }
            (漏, 误)
        }
    };
    (
        跑次 { 名: 名.into(), 毫秒, 实算: r.实算, 段: r.segments.len(), 删, 漏删, 误删 },
        Some(r),
    )
}

/// `--hudbench <视频> [--帧数 N]`：量第 2 遍定点匹配（NCC）的**并行加速比**。
///
/// ⚠️ 它是**上界探针，不是端到端收益**：本机实测「装上真工作池」后墙钟逐项平局
/// （软解 28/16/4 下串行与池分别 69.4/69.6、85.7/85.2、153.7/157.1 s），
/// 因为分析端到端已 CPU 饱和。所以生产路径**没有工作池**，这个探针只量 NCC 的并行上界。
///
/// 做法很朴素：
/// 把同一批**真实**的 HUD 裁图（就是第 2 遍天天在算的那些 360×150 灰度图），
/// 分别用 1/2/4/8/16 个线程各跑一遍，比墙上时间。
///
/// ⚠️ 每个线程要**自己一份 `Detector`**（`Detector` 里有 `RefCell`，不是 Sync）——
/// 这正是工作池必须面对的成本，所以本探针也照这个来。
///
/// 另外单独量一遍**纯解码**的吞吐：工作池的上限是
/// `max(解码耗时, 计算耗时 / 线程数)`，不把解码量出来就说不清"能快多少"。
fn run_hudbench(path: &str) -> eframe::Result<()> {
    use std::time::Instant;
    let ff = match engine::decode::resolve_ffmpeg("") {
        Some(p) => p,
        None => {
            码::记日志(码::未找到ffmpeg, "");
            std::process::exit(1);
        }
    };
    let args: Vec<String> = 命令行参数();
    let n: usize = args
        .iter()
        .position(|a| a == "--帧数")
        .and_then(|i| args.get(i + 1))
        .and_then(|v| v.parse().ok())
        .unwrap_or(600);

    println!("[并行探针] 第 2 遍定点匹配（NCC）的加速比");
    println!("  视频 = {path}");
    println!("  ffmpeg = {ff}");
    println!("  采样帧数 = {n}（原生分辨率裁 360×150 灰度，与第 2 遍同一命令）\n");

    // ── ① 取图，顺便量"纯解码"这一段 ──
    let t0 = Instant::now();
    let 帧 = engine::decode::取hud帧(&ff, path, n, &[]);
    let 解码秒 = t0.elapsed().as_secs_f64();
    if 帧.is_empty() {
        码::记日志(码::未取到帧, "");
        return Ok(());
    }
    let 实帧 = 帧.len();
    println!(
        "  纯解码取 {} 帧 = {:.2} s（{:.0} 帧/秒）← 单条 ffmpeg 管道，这是串行天花板",
        实帧,
        解码秒,
        实帧 as f64 / 解码秒
    );
    println!(
        "  Detector::load() 单份 = {:.0} ms（每个线程都要一份）\n",
        {
            let t = Instant::now();
            let _ = engine::hud::Detector::load().expect("模板加载失败");
            t.elapsed().as_secs_f64() * 1000.0
        }
    );

    println!(
        "{:>6} {:>10} {:>12} {:>10} {:>10}",
        "线程数", "墙上时间", "相对单线程", "ms/帧", "有效核数"
    );
    let mut 基准秒 = 0.0f64;
    for w in [1usize, 2, 4, 8, 16] {
        let t = Instant::now();
        std::thread::scope(|s| {
            let 每块 = 帧.len().div_ceil(w).max(1);
            for 块 in 帧.chunks(每块) {
                s.spawn(move || {
                    // 每个 worker 一份 Detector（RefCell → 不是 Sync）
                    let det = engine::hud::Detector::load().expect("模板加载失败");
                    let mut 累 = 0.0f32;
                    for f in 块 {
                        let h = det.detect(f, 360, 150);
                        累 += h.btn_pause;
                    }
                    std::hint::black_box(累);
                });
            }
        });
        let 秒 = t.elapsed().as_secs_f64();
        if w == 1 {
            基准秒 = 秒;
        }
        println!(
            "{:>6} {:>9.2}s {:>11.2}× {:>10.2} {:>10.2}",
            w,
            秒,
            基准秒 / 秒,
            秒 * 1000.0 / 实帧 as f64,
            基准秒 / 秒
        );
    }
    println!(
        "\n  读法：「相对单线程」= 单线程耗时 / 该线程数耗时。超过总核数会开始掉头（调度开销）。\n         真正的端到端上限 = max(解码, 计算/线程数)：解码那一行是串行的，\n         所以只要「计算/N」降到解码以下，再加线程就白加了。"
    );
    Ok(())
}

/// `--bench <视频> --matrix`：把「跳帧判据 × 窗口 × 抽样步长」整张表跑一遍。
///
/// 基准 = **逐帧全算**（`窗口 = 0`）：它的判定结果是"标准答案"，
/// 后面每一行的「漏删 / 误删」都是拿它逐帧比出来的 ——
/// 这才是"跳帧省的时间值不值"真正该看的数字（光看耗时会被"跳得越狠越快"骗）。
fn run_matrix(path: &str) -> eframe::Result<()> {
    use engine::跳帧判据::{定长, 状态窗口};
    let ff = match engine::decode::resolve_ffmpeg("") {
        Some(p) => p,
        None => {
            码::记日志(码::未找到ffmpeg, "");
            std::process::exit(1);
        }
    };
    println!("[算法验证] 跳帧判据矩阵");
    println!("  视频   = {path}");
    println!("  ffmpeg = {ff}");
    println!("  判据   = 帧差<{} AND 大按钮=▶ AND 倍速图标在（阈值 {}）", engine::Cfg::default().freeze_diff, engine::Cfg::default().hud_thresh);
    println!();

    let 表 = vec![
        构建配置("基准 · 逐帧全算", 0, 状态窗口, 1),
        构建配置("定长 n=1（旧）", 1, 定长, 1),
        构建配置("定长 n=2（旧）", 2, 定长, 1),
        构建配置("定长 n=3（旧）", 3, 定长, 1),
        构建配置("帧状态 n=1 k=1", 1, 状态窗口, 1),
        构建配置("帧状态 n=2 k=1", 2, 状态窗口, 1),
        构建配置("帧状态 n=3 k=1", 3, 状态窗口, 1),
        构建配置("帧状态 n=2 k=2", 2, 状态窗口, 2),
        构建配置("帧状态 n=3 k=2", 3, 状态窗口, 2),
        构建配置("帧状态 n=3 k=3", 3, 状态窗口, 3),
    ];

    // 可选过滤：`--cfg 基准,帧状态` 只跑名字里含这些关键词的配置（做局部复测用）。
    // ⚠️ 必须把「基准」也带上 —— 漏删/误删是跟同一进程里的第一行比出来的。
    let 过滤: Vec<String> = std::env::args()
        .collect::<Vec<_>>()
        .iter()
        .position(|a| a == "--cfg")
        .and_then(|i| std::env::args().nth(i + 1))
        .map(|v| v.split(',').map(|s| s.trim().to_owned()).collect())
        .unwrap_or_default();
    let 表: Vec<(String, engine::Cfg)> = if 过滤.is_empty() {
        表
    } else {
        表.into_iter()
            .filter(|(名, _)| 过滤.iter().any(|k| 名.contains(k.as_str())))
            .collect()
    };
    println!("  本次配置 = {}", 表.iter().map(|(n, _)| n.as_str()).collect::<Vec<_>>().join(" / "));
    println!();

    let mut 参照: Option<engine::Analysis> = None;
    let mut 行: Vec<跑次> = Vec::new();
    for (名, cfg) in 表 {
        print!("  跑 {名} … ");
        let _ = std::io::Write::flush(&mut std::io::stdout());
        let (r, a) = 跑一次分析(path, &ff, cfg, &名, 参照.as_ref());
        if 参照.is_none() {
            参照 = a;
        }
        println!(
            "{:6.1}s  实算 {:>6} 帧  段 {:>3}  删 {:>6} 帧  漏 {:>5}  误 {:>5}",
            r.毫秒 / 1000.0,
            r.实算,
            r.段,
            r.删,
            r.漏删,
            r.误删
        );
        行.push(r);
    }

    println!("\n[汇总]（基准 = 逐帧全算；漏删/误删 都是相对它逐帧比出来的）");
    println!(
        "{:<20} {:>8} {:>10} {:>8} {:>6} {:>9} {:>7} {:>7}",
        "配置", "总耗时", "实算帧", "实算占比", "段数", "删除帧", "漏删", "误删"
    );
    let 总帧 = 行.first().map(|r| r.实算).unwrap_or(1).max(1);
    for r in &行 {
        println!(
            "{:<20} {:>7.1}s {:>10} {:>7.1}% {:>6} {:>9} {:>7} {:>7}",
            r.名,
            r.毫秒 / 1000.0,
            r.实算,
            r.实算 as f32 / 总帧 as f32 * 100.0,
            r.段,
            r.删,
            r.漏删,
            r.误删
        );
    }
    println!("\n（实算占比 = 该配置真正跑过定点匹配的帧数 / 基准的帧数，越小越省；\n  漏删 = 基准删了它没删的帧，误删 = 它多删的帧 —— 误删必须为 0）");
    Ok(())
}

/// 把 CLI 通用分析参数应用到 `cfg`（`--bench` 与 `--export` 共用）。
///
/// 识别：`--skip` `--rule` `--k` `--dhw` `--chw` `--nopipe` `--nohebing`
/// `--skiplf` `--noskip` `--seg` `--gpu-seg` `--gpu-seg-idx` `--pool` `--cthreads`
///
/// （2026-10-16 从 `run_bench` 抽出——用户指出「导出里没有 3k 分析效率」：
///  根因即 `--export` 以前不解析这些参数、只能纯 CPU 分析。抽出后导出同样
///  可 `--gpu-seg 1 --seg 4 --cthreads 32` 吃上 GPU 混合（实测全片 15.2s→8.9s）。）
fn 应用分析参数(cfg: &mut engine::Cfg) {
    let args: Vec<String> = 命令行参数();
    if let Some(i) = args.iter().position(|a| a == "--skip") {
        if let Some(v) = args.get(i + 1).and_then(|s| s.parse::<usize>().ok()) {
            cfg.skip = v.min(3);
        }
    }
    // `--rule 0` = 帧状态（新，默认）  `--rule 1` = 定长（旧）
    if let Some(i) = args.iter().position(|a| a == "--rule") {
        if let Some(v) = args.get(i + 1).and_then(|s| s.parse::<usize>().ok()) {
            cfg.跳帧判据 = if v == 0 {
                engine::跳帧判据::状态窗口
            } else {
                engine::跳帧判据::定长
            };
        }
    }
    // `--k N` = 状态窗口内的抽样步长
    if let Some(i) = args.iter().position(|a| a == "--k") {
        if let Some(v) = args.get(i + 1).and_then(|s| s.parse::<usize>().ok()) {
            cfg.跳帧子步长 = v.clamp(1, 3);
        }
    }
    // `--dhw N` = **冻结分析的解码硬件**（0=CPU 1=CUDA）；`--chw N` = 计算硬件。
    // 2026-10-12 从一个 `--ahw` 拆成两个（与界面同步）。
    // 用来无头量"各档到底有没有用"（实测除 CPU 全都更慢，见 文档/CUDA-调查与选型.md）。
    if let Some(i) = args.iter().position(|a| a == "--dhw") {
        if let Some(v) = args.get(i + 1).and_then(|s| s.parse::<usize>().ok()) {
            cfg.冻结解码 = engine::hw::解码硬件表
                .get(v)
                .copied()
                .unwrap_or(engine::hw::解码硬件::CPU);
        }
    }
    if let Some(i) = args.iter().position(|a| a == "--chw") {
        if let Some(v) = args.get(i + 1).and_then(|s| s.parse::<usize>().ok()) {
            cfg.冻结计算 = engine::hw::计算硬件表
                .get(v)
                .copied()
                .unwrap_or(engine::hw::计算硬件::CPU);
        }
    }
    // `--nopipe` = 关闭两遍流水线（用串行跑第1遍→第2遍，做 A/B 对照）
    if args.iter().any(|a| a == "--nopipe") {
        cfg.流水线 = false;
    }
    // `--nohebing` = 关闭合并链（回到旧两遍路径，做 A/B 对照）
    if args.iter().any(|a| a == "--nohebing") {
        cfg.合并链 = false;
    }
    // `--skiplf` = 跳过 H.264 去块滤波（解码提速 ~9.5%，会改像素值，见 README）
    if args.iter().any(|a| a == "--skiplf") {
        cfg.跳过去块滤波 = true;
    }
    // `--noskip` = 强制不跳去块滤波（对照实验用；GPU 混合会话会自动关）
    if args.iter().any(|a| a == "--noskip") {
        cfg.跳过去块滤波 = false;
    }
    // `--seg N` = 段版（多段合并链）段数（0/1 = 关，≥2 = 开）
    if let Some(i) = args.iter().position(|a| a == "--seg") {
        if let Some(v) = args.get(i + 1).and_then(|s| s.parse::<usize>().ok()) {
            cfg.分片段数 = v;
        }
    }
    // `--gpu-seg N` = 末尾 N 段用 GPU 链（ffmpeg_mui + canvasgrab；需 `ZT_FFMPEG_MUI`）
    if let Some(i) = args.iter().position(|a| a == "--gpu-seg") {
        if let Some(v) = args.get(i + 1).and_then(|s| s.parse::<usize>().ok()) {
            cfg.gpu段数 = v;
        }
    }
    // `--gpu-seg-idx K` = 指定第 K 段（0 基）用 GPU，忽略「末尾 N 段」默认。
    // 实测（B70，通用-1 素材）：K=2（内容最慢的中后段）比默认再省 ~0.15s
    // —— NVDEC 不挑内容，把 GPU 给可能最慢的段收益最大。
    if let Some(i) = args.iter().position(|a| a == "--gpu-seg-idx") {
        if let Some(v) = args.get(i + 1).and_then(|s| s.parse::<usize>().ok()) {
            std::env::set_var("ZT_GPUSEG_IDX", v.to_string());
        }
    }
    // `--pool N` = NCC 工作池线程数（0 = 自动、1 = 关、≥2 = 指定）
    if let Some(i) = args.iter().position(|a| a == "--pool") {
        if let Some(v) = args.get(i + 1).and_then(|s| s.parse::<usize>().ok()) {
            cfg.工作池 = v;
        }
    }
    // `--cthreads N` = ffmpeg 软解线程数。⚠️ 实测**很吃线程**：28→16→4 会让整片
    // 分析从 69 s 涨到 86 / 154 s，别为了给别的程序让路把它压太小。
    if let Some(i) = args.iter().position(|a| a == "--cthreads") {
        if let Some(v) = args.get(i + 1).and_then(|s| s.parse::<usize>().ok()) {
            cfg.cpu线程 = v;
        }
    }
}

fn run_bench(path: &str) -> eframe::Result<()> {
    use std::time::Instant;

    let ff = match engine::decode::resolve_ffmpeg("") {
        Some(p) => p,
        None => {
            码::记日志(码::未找到ffmpeg, "");
            std::process::exit(1);
        }
    };
    码::记日志(码::启动计时, format!("启动→ffmpeg定位: {:.3}s", 计算启动以来秒数()));
    println!("ffmpeg  = {}", ff);
    println!("video   = {}", path);

    let mut cfg = engine::Cfg::default();
    // 通用分析参数（--skip/--slug 等——见 `应用分析参数`）
    应用分析参数(&mut cfg);
    let 共享状态 = Arc::new(Mutex::new(engine::Shared::default()));
    engine::安装日志显示端(&共享状态);
    match engine::hud::Detector::load() {
        Ok(d) => println!("模板    = {}", d.describe_templates()),
        Err(e) => println!("模板加载失败: {e}"),
    }
    println!(
        "判据    = 帧差<{} AND 大按钮=▶ AND 倍速图标在（阈值 {}，逐帧={}，跳帧窗口={}，跳帧判据={:?}，抽样步长 k={}，软解线程={}，解码硬件={} · 计算硬件={}，工作池={}）\n",
        cfg.freeze_diff,
        cfg.hud_thresh,
        cfg.per_frame,
        cfg.skip,
        cfg.跳帧判据,
        cfg.跳帧子步长,
        cfg.cpu线程,
        cfg.冻结解码.取短名(),
        cfg.冻结计算.取短名(),
        if cfg.工作池 >= 2 {
            cfg.工作池.to_string()
        } else if cfg.工作池 == 1 {
            "关（手动）".to_owned()
        } else if cfg.合并链 && cfg.use_hud {
            // 0 = 自动：合并链下按 CPU 线程数启池（见 hw::自动池线程）
            format!("自动({})", engine::hw::自动池线程(cfg.cpu线程))
        } else {
            "关".to_owned()
        }
    );
    {
        let 实 = engine::hw::解析方案(cfg.冻结解码, cfg.冻结计算, &ff, path);
        println!(
            "  硬件实际落点 = 解码 {} · 计算 {}{}",
            实.实际解码.取短名(),
            实.实际计算.取短名(),
            match &实.备注 {
                Some(r) => format!(" —— {r}"),
                None => String::new(),
            }
        );
    }

    let t0 = Instant::now();
    engine::spawn_real(共享状态.clone(), path.to_string(), ff, 30.0, cfg.clone());
    码::记日志(码::启动计时, format!("启动→引擎线程派出: {:.3}s", 计算启动以来秒数()));

    loop {
        std::thread::sleep(std::time::Duration::from_millis(400));
        let (running, stage, done) = {
            let g = 共享状态.lock().unwrap_or_else(|e| e.into_inner());
            (g.running, g.stage.clone(), g.result.is_some())
        };
        println!("  {}", stage);
        if !running && done {
            break;
        }
        if t0.elapsed().as_secs() > 1800 {
            码::记日志(码::关闭窗口超时, "超时");
            break;
        }
    }
    码::记日志(码::启动计时, format!("启动→轮询发现完成: {:.3}s", 计算启动以来秒数()));

    let g = 共享状态.lock().unwrap_or_else(|e| e.into_inner());
    let Some(r) = &g.result else { return Ok(()) };
    let st = engine::classify::stats(&r.diffs, &r.hud, &r.states, &r.segments, &r.签名, &cfg);

    // 两遍各自的耗时 —— 优化性能时先看是哪一遍在吃时间（别再靠猜）
    // 「细分」= 合并链的次瓶颈拆分（帧差/拆帧/NCC）；「退回」= 静默降级留痕。
    let 耗时行: Vec<&String> = g
        .日志行
        .iter()
        .filter(|l| {
            l.contains("用时") || l.contains("工作池") || l.contains("分析硬件")
                || l.contains("细分") || l.contains("退回")
        })
        .collect();
    if !耗时行.is_empty() {
        println!("\n[分段耗时]");
        for l in &耗时行 {
            println!("  {}", l);
        }
    }

    println!("\n[完成]");
    println!("  帧数      : {}", st.frames);
    println!("  耗时      : {:.0} ms（{:.2} ms/帧）", r.elapsed_ms, r.elapsed_ms / st.frames.max(1) as f64);
    println!("  吞吐      : {:.0} 帧/秒", st.frames as f64 / (r.elapsed_ms / 1000.0).max(1e-6));
    println!("\n  ── 信号分布 ──");
    println!(
        "  帧差冻结  : {} 帧 ({:.1}%)",
        st.frozen,
        st.frozen as f32 / st.frames.max(1) as f32 * 100.0
    );
    println!(
        "  大按钮=▶  : {} 帧 ({:.1}%)   其中倍速在 {} / 操作中 {}",
        st.paused,
        st.paused as f32 / st.frames.max(1) as f32 * 100.0,
        st.paused_free,
        st.paused_busy
    );
    println!("\n  ── 判定结果 ──");
    println!("  暂停段    : {} 段", st.segments);
    println!(
        "  拟删除    : {} 帧 / {:.1}s ({:.2}%)",
        st.deleted,
        // 秒数按**素材真帧率**折算（60fps 素材按 30 算会翻倍，2026-10-19 修）
        st.deleted as f32 / r.fps.max(1.0),
        st.deleted_ratio * 100.0
    );
    println!(
        "  确定误删  : {} 帧 ({:.3}%)  ← 目标 0",
        st.misdelete,
        st.misdelete_ratio * 100.0
    );

    // 逐帧导出：Python 探针的 frame 是 1-based，Rust 下标 i 对应 frame = i+1
    // ⚠️ 必须 BufWriter —— 28432 行逐行 writeln! 到裸 File 是 ~5.7 万次写系统调用，
    //    实测无缓冲要 ~0.7s，缓冲后 ~30ms。
    let out = "rust_bench.csv";
    if let Ok(f) = std::fs::File::create(out) {
        let mut f = std::io::BufWriter::new(f);
        let _ = writeln!(f, "frame,diff,btn_pause,btn_run,spd1,spd2,state");
        for i in 0..st.frames {
            let h = r.hud.get(i).copied().unwrap_or_default();
            let _ = writeln!(
                f,
                "{},{:.4},{:.4},{:.4},{:.4},{:.4},{}",
                i + 1,
                r.diffs.get(i).copied().unwrap_or(0.0),
                h.btn_pause,
                h.btn_run,
                h.spd1,
                h.spd2,
                r.states.get(i).copied().unwrap_or(0)
            );
        }
        let _ = f.flush();
        println!("\n  已导出: {}（{} 行）", out, st.frames);
    }
    // ⚠️ 日志会走显示端（显示端要再拿 Shared 锁）——必须先放掉这里的守卫，
    //    否则同线程二次加锁直接死锁（2026-10-26 修复 —— 这就是 --bench 跑完卡死的原因）
    drop(g);
    码::记日志(码::启动计时, format!("启动→CSV落盘: {:.3}s", 计算启动以来秒数()));
    Ok(())
}

/// 无头导出：跑判据 → `engine::export::导出实跑` → 打印结果。
///
/// 为什么需要它：导出是**最容易悄悄出错**的一段（滤镜图拼接、音频分支、
/// `-c copy` 直通判定），而 GUI 的导出按钮没法自动点。没有这条通路就只能
/// 靠肉眼验证 —— 那等于没有验证。
#[allow(clippy::too_many_arguments)]
fn run_export(
    视频: &str,
    输出名: String,
    codec: usize,
    format: usize,
    冻结解码: usize,
    冻结计算: usize,
    cpu线程: usize,
    container: usize,
    要音频: bool,
    音频完整导出: bool,
    音频导出格式: usize,
    编码效率: usize,
    超分倍数: usize,
    插帧帧率: usize,
    cpu分段: usize,
    fps: f32,
) -> eframe::Result<()> {
    let ff = match engine::decode::resolve_ffmpeg("") {
        Some(p) => p,
        None => {
            码::记日志(码::未找到ffmpeg, "");
            std::process::exit(1);
        }
    };
    println!("ffmpeg = {ff}");
    println!("video  = {视频}");

    // ── 先跑判据 ──
    // 分析硬件：0=CPU 1=GPU 2=CUDA（与 `engine::hw::分析硬件表` 同序）
    // 走这条路是为了能**无头**验证 `hw::解析` 的实测/回退逻辑。
    let mut cfg = engine::Cfg::default();
    // 通用分析参数（--seg/--gpu-seg/--pool/--skip 等——与 `--bench` 一套）
    应用分析参数(&mut cfg);
    cfg.冻结解码 = engine::hw::解码硬件表
        .get(冻结解码)
        .copied()
        .unwrap_or(engine::hw::解码硬件::CPU);
    cfg.冻结计算 = engine::hw::计算硬件表
        .get(冻结计算)
        .copied()
        .unwrap_or(engine::hw::计算硬件::CPU);
    // CPU 线程预算（默认 = 逻辑线程 − 4，与 GUI 一致）；0 = 不写 -threads
    cfg.cpu线程 = cpu线程.min(engine::hw::线程上限());
    // ⚠️ 打印**实际生效**的档位，不是用户所选 —— 两者可能不同：
    //    「计算 = CUDA」会**自动把解码也切到 CUDA**（`scale_cuda` 要求帧留在显存），
    //    而能力不足时两条会一起回退。只说所选会误导（实测踩过）。
    {
        let 实 = engine::hw::解析方案(cfg.冻结解码, cfg.冻结计算, &ff, 视频);
        let 标 = |改过: bool, 实际: &str| {
            if 改过 {
                format!("（实际 {实际}）")
            } else {
                String::new()
            }
        };
        println!(
            "分析硬件 = 解码 {}{} · 计算 {}{} · CPU 线程 = {}（上限 {}）",
            cfg.冻结解码.取短名(),
            标(实.实际解码 != cfg.冻结解码, 实.实际解码.取短名()),
            cfg.冻结计算.取短名(),
            标(实.实际计算 != cfg.冻结计算, 实.实际计算.取短名()),
            cfg.cpu线程,
            engine::hw::线程上限()
        );
        if let Some(r) = &实.备注 {
            println!("  └ {r}");
        }
    }
    let 共享状态 = Arc::new(Mutex::new(engine::Shared::default()));
    engine::安装日志显示端(&共享状态);
    engine::spawn_real(共享状态.clone(), 视频.to_string(), ff.clone(), fps, cfg.clone());
    // 与导出那段一样：**带进度打印，且只在内容变化时才打**。
    // 旧的写法每 400 ms 无条件打一次同样的 stage 行，日志里全是重复；
    // 而且不带百分比 —— 外部采集脚本就只能拿到"阶段"，画不出进度曲线。
    let mut 上次 = String::new();
    loop {
        std::thread::sleep(std::time::Duration::from_millis(400));
        let (running, stage, progress, done) = {
            let g = 共享状态.lock().unwrap_or_else(|e| e.into_inner());
            (g.running, g.stage.clone(), g.progress, g.result.is_some())
        };
        let 行 = format!("  [分析] {stage} · {:.1}%", progress * 100.0);
        if 行 != 上次 {
            println!("{行}");
            上次 = 行.clone();
        }
        if !running && done {
            break;
        }
    }
    let (区间, 统计, 分析毫秒, 真fps) = {
        let g = 共享状态.lock().unwrap_or_else(|e| e.into_inner());
        let r = g.result.as_ref().expect("无分析结果");
        let iv = engine::export::保留区间(&r.states, r.frames);
        let st = engine::classify::stats(&r.diffs, &r.hud, &r.states, &r.segments, &r.签名, &cfg);
        (iv, st, r.elapsed_ms, r.fps)
    };
    // ★ 真帧率覆盖（2026-10-19 实锤）：CLI 入口的 `fps` 只是占位，
    //   引擎分析时会 probe 素材真帧率写进 `Analysis::fps`。60fps 素材若按 30fps
    //   去切时间轴，导出只留下**一半帧**（实测 s2：292 帧源只出 101 帧）。
    let fps = if 真fps > 0.0 { 真fps } else { fps };
    // ── 分析结果 ──
    // 这组数字**必须打出来**：报告要拿它跟 Python 版比「判定结果一不一致 / 到底删了多少帧」，
    // 只比墙钟只能比快慢，比不出「剪得对不对」。以前这里只打一行「帧数 N / 保留 M 段」，
    // 于是「暂停段数」「拟删除帧数」在 Rust 侧整列是空的。
    println!("\n[分析结果]");
    println!("  帧数      : {}", 统计.frames);
    println!(
        "  耗时      : {:.0} ms（{:.2} ms/帧）",
        分析毫秒,
        分析毫秒 / 统计.frames.max(1) as f64
    );
    println!(
        "  吞吐      : {:.0} 帧/秒",
        统计.frames as f64 / (分析毫秒 / 1000.0).max(1e-6)
    );
    println!(
        "  帧差冻结  : {} 帧 ({:.1}%)",
        统计.frozen,
        统计.frozen as f32 / 统计.frames.max(1) as f32 * 100.0
    );
    println!(
        "  大按钮=▶  : {} 帧 ({:.1}%)   其中倍速在 {} / 操作中 {}",
        统计.paused,
        统计.paused as f32 / 统计.frames.max(1) as f32 * 100.0,
        统计.paused_free,
        统计.paused_busy
    );
    println!("  暂停段    : {} 段", 统计.segments);
    println!(
        "  拟删除    : {} 帧 / {:.1}s ({:.2}%)",
        统计.deleted,
        统计.deleted as f32 / fps,
        统计.deleted_ratio * 100.0
    );
    println!("  保留区段  : {} 段", 区间.len());

    // `ZT_DUMP_RANGES=1`：把保留区间和「被删掉的空档」逐条打出来。
    // 诊断用 —— 「切点吸附」能不能生效，取决于每个空档里有没有关键帧。
    if std::env::var("ZT_DUMP_RANGES").is_ok() {
        println!("  ── 保留区间与空档（帧号）──");
        for (i, &(s, e)) in 区间.iter().enumerate() {
            let 上一终点 = if i == 0 { 0 } else { 区间[i - 1].1 };
            println!(
                "  #{i:02} 保留 [{s}, {e}) 长 {} 帧；空档 [{上一终点}, {s}) 删 {} 帧（{:.1}s）",
                e - s,
                s - 上一终点,
                (s - 上一终点) as f32 / fps
            );
        }
    }
    println!(
        "  确定误删  : {} 帧 ({:.3}%)  ← 目标 0",
        统计.misdelete,
        统计.misdelete_ratio * 100.0
    );

    // 诊断模式到此为止（只看区间，不导出）
    if std::env::var("ZT_DUMP_RANGES").is_ok() {
        println!("（ZT_DUMP_RANGES 已开：只诊断区间，不导出）");
        return Ok(());
    }

    // ── 再导出 ──
    let 参 = engine::export::选项 {
        视频: 视频.to_string(),
        输出: std::path::Path::new(视频)
            .parent()
            .unwrap_or(std::path::Path::new("."))
            .join(&输出名),
        fps,
        区间,
        导出硬件: codec,
        编码格式: format,
        容器: container,
        要音频,
        音频完整导出,
        音频导出格式,
        编码效率: engine::export::编码效率表
            .get(编码效率)
            .copied()
            .unwrap_or_default(),
        超分倍数,
        插帧帧率,
        cpu分段: cpu分段.clamp(1, 4),
    };
    if 参.硬件() == engine::export::导出硬件::DLSS {
        println!(
            "DLSS：超分 {} · 插帧 {}（超分/插帧改动画面的场景不直通——自动使用视觉无损重编码）",
            参.超分().取名称(),
            参.插帧().取名称()
        );
    }
    println!(
        "导出 → {}（导出硬件 {} · 格式 {} · 编码效率 {} · 容器 {} · 音频 {}）",
        参.输出.display(),
        参.硬件().取显示名(),
        参.格式档().取名称(),
        参.编码效率.取名称(),
        参.容器().扩展名,
        if !要音频 {
            "不保留"
        } else if 音频完整导出 {
            engine::export::音频格式表
                .get(音频导出格式)
                .map(|f| f.名称)
                .unwrap_or("完整导出")
        } else {
            "跟随剪切"
        },
    );

    // 导出比分析还长（重编码一趟常见 4~5 分钟），**不能全程静默** ——
    // 放在后台线程里跑，主线程每 400 ms 把 `stage / progress` 的变化打出来。
    // 这样外部采集脚本才能拿到「阶段 + 进度」的时序，而不是只有一个总墙钟。
    //
    // ⚠️ 这里**不能拿 `running` 当闸门**：那条路只在 GUI 的 `export::spawn` 里被置真，
    //    而 CLI 是直接调 `导出实跑`，全程 `running == false` —— 加了闸门的结果是
    //    导出一行进度都打不出来（本轮采集就是这么翻的车：115 行分析进度、0 行导出进度）。
    //    循环出口是 `句柄.is_finished()`，本来就不需要 running。
    let 导出参 = 参.clone();
    let 导出共享状态 = 共享状态.clone();
    let 导出ff = ff.clone();
    let 导始 = std::time::Instant::now();
    let 句柄 = std::thread::spawn(move || engine::export::实际运行导出(&导出共享状态, &导出ff, &导出参));
    let mut 上次 = String::new();
    loop {
        std::thread::sleep(std::time::Duration::from_millis(400));
        let (stage, progress) = {
            let g = 共享状态.lock().unwrap_or_else(|e| e.into_inner());
            (g.stage.clone(), g.progress)
        };
        let 行 = format!("  [导出] {stage} · {:.1}%", progress * 100.0);
        if 行 != 上次 {
            println!("{行}");
            上次 = 行;
        }
        if 句柄.is_finished() {
            break;
        }
    }
    let r = 句柄.join().unwrap_or_else(|_| engine::export::结果 {
        成功: false,
        消息: "导出线程崩溃".into(),
        用时秒: 0.0,
        实际编码器: "—".into(),
        直通: false,
        总帧: 0,
        完成文案: String::new(),
    });
    println!("\n[导出结果]");
    println!("  成功    : {}", r.成功);
    println!("  直通    : {}", r.直通);
    println!("  实际编码: {}", r.实际编码器);
    println!("  用时    : {:.1} 秒", r.用时秒);
    println!("  消息    : {}", r.消息);
    // ★ 导出完成：与 GUI 同一条「完成上报」文案（CLI 只写日志，不弹系统通知）。
    //    CLI 以前没有这一步（完成行只挂在 GUI 的 spawn 里）——顺手补上。
    if r.成功 {
        let 完成文案 = engine::export::完成上报(&参, &r, 导始.elapsed().as_secs_f32());
        码::记日志(码::导出完成, 完成文案);
    }
    // 引擎日志（关键帧判定 / 编码器回退 / 源无音频…）都进这里
    let g = 共享状态.lock().unwrap_or_else(|e| e.into_inner());
    if !g.日志行.is_empty() {
        println!("\n[日志]");
        for l in &g.日志行 {
            println!("  {l}");
        }
    }
    drop(g);
    // CLI 退出码：导出失败 → 1（无头验收脚本依赖它判定成败；GUI 路径不走这里）。
    if !r.成功 {
        std::process::exit(1);
    }
    Ok(())
}

/// 无头核查 ffmpeg：把每个候选的结论打出来（含"为什么不可用"）
fn run_ffcheck() -> eframe::Result<()> {
    use engine::ffmpeg_setup as F;
    println!("候选顺序：");
    for c in F::收集候选("") {
        let 存在 = c == "ffmpeg" || std::path::Path::new(&c).exists();
        match F::核查缓存(&c) {
            Some(a) => println!(
                "  {} [{}]  {}\n      {}",
                if a.判断是否可用() { "✓ 可用" } else { "✗ 不可用" },
                if 存在 { "在" } else { "缺" },
                c,
                a.摘要()
            ),
            None => println!("  - 跳过 {}（跑不起来）", c),
        }
    }
    match F::找一个能用的("") {
        Some(p) => {
            println!("\n最终采用：{p}");
            // 顺手验一下取帧链路真的通
            let dir = crate::paths::exe旁();
            println!("程序目录：{}", dir.display());
            println!("目标路径：{}", F::目标路径().display());
        }
        None => {
            println!("\n没有可用 ffmpeg —— 按当前配置会从远端下载到 {}", F::目标路径().display());
        }
    }
    Ok(())
}

/// 无头下载定制 ffmpeg（落盘到「喵干活的依赖」，做一次能力核查）
fn run_ffget() -> eframe::Result<()> {
    use engine::ffmpeg_setup as F;
    let 目标 = F::目标路径();
    println!("下载目标：{}", 目标.display());
    println!("（分片并行 + 断点续传；不写 %TEMP%，不写 C 盘）");
    let mut 上次 = 0u64;
    let mut 报 = |已: u64, 总: u64| {
        // 每 1 MB 打一次，别把控制台刷爆
        if 已 / 1048576 != 上次 / 1048576 || 已 == 总 {
            println!("  {} / {}", 已 / 1048576, if 总 > 0 { (总 / 1048576).to_string() } else { "?".into() } );
            上次 = 已;
        }
    };
    match F::下载文件(&目标, &mut 报) {
        Ok((源, 路径)) => {
            println!("\n✓ 来源：{源}");
            println!("✓ 落盘：{}", 路径.display());
            match F::核查缓存(&路径.to_string_lossy()) {
                Some(a) => println!("✓ 核查：{}", a.摘要()),
                None => println!("✗ 核查失败：文件跑不起来"),
            }
        }
        Err(e) => {
            println!("\n✗ 失败：{e}");
            std::process::exit(1);
        }
    }
    Ok(())
}

/// 无头下载 ffmpeg_mui —— GPU 混合专用，约 22MB 单文件
fn run_ffget_mui() -> eframe::Result<()> {
    use engine::ffmpeg_setup as F;
    let 目标 = F::mui目标路径();
    println!("ffmpeg_mui 下载目标：{}", 目标.display());
    println!(
        "（约 {} MB；分片主通道 + 断点续传，直链兜底；SHA256 强校验，失败自动丢弃）",
        F::MUI大小 / 1048576
    );
    let mut 上次 = 0u64;
    let mut 报 = |已: u64, 总: u64| {
        if 已 / 1048576 != 上次 / 1048576 || 已 == 总 {
            println!("  {} / {} MB", 已 / 1048576, 总 / 1048576);
            上次 = 已;
        }
    };
    match F::下载mui(&mut 报) {
        Ok(路径) => {
            println!("\n✓ 落盘：{}", 路径.display());
            match std::process::Command::new(&路径).arg("-version").output() {
                Ok(o) if o.status.success() => println!("✓ 可执行"),
                _ => {
                    println!("✗ 文件跑不起来（可能被安全软件拦截）");
                    std::process::exit(1);
                }
            }
        }
        Err(e) => {
            println!("\n✗ 失败：{e}");
            std::process::exit(1);
        }
    }
    Ok(())
}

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

