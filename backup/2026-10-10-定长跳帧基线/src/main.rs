//! 暂停喵 —— 自动剪掉游戏录屏里的暂停段。
//!
//! ```text
//!   cargo run --release                        正常启动（无素材也能跑模拟数据）
//!   cargo run --release -- --open <视频>         启动即分析指定视频
//!   cargo run --release -- --bench <视频>        无头跑完整判据，打印统计 + 导 CSV
//!   cargo run --release -- --dump               egui 能力自检，打印报告后退出
//!   cargo run --release -- --ffcheck           只核查 ffmpeg（逐条候选结论）
//!   cargo run --release -- --ffget             下载定制 ffmpeg 到 exe 旁边
//! ```

mod app;
mod engine;
mod selftest;
mod theme;
mod timeline;
mod ui_text;

use eframe::egui;
use std::io::Write;
use std::sync::{Arc, Mutex};
fn main() -> eframe::Result<()> {
    安装崩溃钩子();
    let args: Vec<String> = std::env::args().collect();

    if let Some(i) = args.iter().position(|a| a == "--bench" || a == "--analyze") {
        if let Some(p) = args.get(i + 1) {
            return run_bench(p);
        }
        eprintln!("用法: zanting-miao --bench <视频路径>");
        std::process::exit(2);
    }

    // 无头取帧：验证「时间轴指针 → 预览」这条链路（不受 GUI 影响）
    if let Some(i) = args.iter().position(|a| a == "--grab") {
        let p = args.get(i + 1);
        let f: usize = args.get(i + 2).and_then(|s| s.parse().ok()).unwrap_or(0);
        if let Some(p) = p {
            return run_grab(p, f);
        }
        eprintln!("用法: zanting-miao --grab <视频路径> <帧号>");
        std::process::exit(2);
    }

    // 无头核查 ffmpeg（含候选逐条结论）—— 验证「能力核查」这条链路
    if args.iter().any(|a| a == "--ffcheck") {
        return run_ffcheck();
    }

    // 无头打印本机硬件（CPU/GPU 型号）—— 验证注册表读取这条链路。
    // 不起图形界面，所以可以在没有显示器/远程桌面里跑。
    if args.iter().any(|a| a == "--hw") {
        engine::hw::打印();
        return Ok(());
    }

    // 无头导出：跑完整判据 → 直接调engine::export → 打印结果。
    // GUI 里的导出按钮不好自动点，而导出是**最容易出错的一段**
    // （滤镜图拼接 / 音频分支 / 参数拼装），所以必须有一条无头通路。
    //
    //   --export <视频> [--out名] [--codec N] [--format N] [--ahw N] [--cthreads N]
    //          [--container N] [--no-audio] [--no-copy] [--fps N]
    //
    // ⚠️ 原来的 `--preset` / `--quality` 两个开关**已删除**：
    //    视频参数照抄源视频（同族编码器 + 源码率），没有可调档位了。
    //    这两个参数现在传了也无效（不再解析），保留删除痕迹是为了让人知道
    //    「不是忘了实现」，而是产品决策上砍掉了。
    if let Some(i) = args.iter().position(|a| a == "--export") {
        let Some(p) = args.get(i + 1) else {
            eprintln!("用法: zanting-miao --export <视频> [选项]");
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
            数值("--ahw", 0),
            数值("--cthreads", engine::hw::默认线程()),
            数值("--container", 0),
            !后.iter().any(|a| a == "--no-audio"),
            !后.iter().any(|a| a == "--no-copy"),
            后.iter()
                .position(|a| a == "--fps")
                .and_then(|j| 后.get(j + 1))
                .and_then(|s| s.parse::<f32>().ok())
                .unwrap_or(30.0),
        );
        return r;
    }

    // 无头下载定制 ffmpeg 到 exe 旁边 —— 验证「下载 + 校验 + 解压」这条链路
    if args.iter().any(|a| a == "--ffget") {
        return run_ffget();
    }

    let dump = args.iter().any(|a| a == "--dump");
    let open_path = args
        .iter()
        .position(|a| a == "--open")
        .and_then(|i| args.get(i + 1))
        .cloned();

    let opts = eframe::NativeOptions {
        viewport: {
            // 调试入口：ZT_WIN=900x600 指定初始窗口尺寸（用来复现"面板挤到极窄"的边界情况）
            let 尺寸 = std::env::var("ZT_WIN")
                .ok()
                .and_then(|s| {
                    let mut it = s.split(['x', 'X', ',']);
                    Some([
                        it.next()?.trim().parse().ok()?,
                        it.next()?.trim().parse().ok()?,
                    ])
                })
                // 默认：屏幕工作区的 80% 宽 / 80% 高（拿不到显示器信息时退回 1380×920）
                .unwrap_or_else(屏幕八成);
            let mut v = egui::ViewportBuilder::default()
                .with_inner_size(尺寸)
                .with_min_inner_size([960.0, 640.0])
                .with_title(ui_text::应用标题);
            if let Some(icon) = load_icon() {
                v = v.with_icon(std::sync::Arc::new(icon));
            }
            v
        },
        ..Default::default()
    };

    eframe::run_native(
        "zanting-miao",
        opts,
        Box::new(move |cc| {
            // 字体：系统字体优先，内嵌子集兜底（见 theme.rs）
            theme::安装字体(&cc.egui_ctx);
            // 默认深色（Premiere Pro 配色）；`ZT_THEME=light` 起浅色
            let 深色 = std::env::var("ZT_THEME").map(|v| v != "light").unwrap_or(true);
            theme::应用(&cc.egui_ctx, 深色);
            Ok(Box::new(app::App::new(cc, dump, open_path)))
        }),
    )
}

/// 默认窗口尺寸 = 屏幕的 60% 宽 / 60% 高。
///
/// ⚠️ **不能用 winit 查**：winit 0.30 的 `EVENT_LOOP_CREATED` 是**进程级 one-shot**，
/// 自己建一个 EventLoop 去问显示器，之后 eframe 再建就会拿到
/// `WinitEventLoop(RecreationAttempt)` 直接起不来（实测踩过）。
/// 所以这里直接问操作系统：Windows 走 `GetSystemMetrics`，其余平台退回固定尺寸。
fn 屏幕八成() -> [f32; 2] {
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
            return [w as f32 * 0.8, h as f32 * 0.8];
        }
    }
    兜底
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
        eprintln!("{msg}");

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
    enc.set_color(png::ColorType::Grayscale);
    enc.set_depth(png::BitDepth::Eight);
    let mut w = enc.write_header().expect("写 PNG 头失败");
    w.write_image_data(&pf.gray).expect("写 PNG 数据失败");

    println!("帧 {} → {}  ({}×{}, 耗时 {:.0} ms)", frame, out, pf.w, pf.h, ms);
    Ok(())
}

/// 无头跑完整判据，打印统计并导出逐帧 CSV（便于与 Python 探针逐帧对照）
fn run_bench(path: &str) -> eframe::Result<()> {
    use std::time::Instant;

    let ff = match engine::decode::resolve_ffmpeg("") {
        Some(p) => p,
        None => {
            eprintln!("[错误] 未找到 ffmpeg");
            std::process::exit(1);
        }
    };
    println!("ffmpeg  = {}", ff);
    println!("video   = {}", path);

    let mut cfg = engine::Cfg::default();
    // `--bench <视频> --skip N` —— 量跳帧到底省了多少，同时验证判定结果一致
    let args: Vec<String> = std::env::args().collect();
    if let Some(i) = args.iter().position(|a| a == "--skip") {
        if let Some(v) = args.get(i + 1).and_then(|s| s.parse::<usize>().ok()) {
            cfg.skip = v.min(3);
        }
    }
    let sh = Arc::new(Mutex::new(engine::Shared::default()));
    match engine::hud::Detector::load() {
        Ok(d) => println!("模板    = {}", d.describe_templates()),
        Err(e) => println!("模板加载失败: {e}"),
    }
    println!(
        "判据    = 帧差<{} AND 大按钮=▶ AND 倍速图标在（阈值 {}，逐帧={}，跳帧=x{}）\n",
        cfg.freeze_diff, cfg.hud_thresh, cfg.per_frame, cfg.skip
    );

    let t0 = Instant::now();
    engine::spawn_real(sh.clone(), path.to_string(), ff, 30.0, cfg);

    loop {
        std::thread::sleep(std::time::Duration::from_millis(400));
        let (running, stage, done) = {
            let g = sh.lock().unwrap_or_else(|e| e.into_inner());
            (g.running, g.stage.clone(), g.result.is_some())
        };
        println!("  {}", stage);
        if !running && done {
            break;
        }
        if t0.elapsed().as_secs() > 1800 {
            eprintln!("[超时]");
            break;
        }
    }

    let g = sh.lock().unwrap_or_else(|e| e.into_inner());
    let Some(r) = &g.result else { return Ok(()) };
    let st = engine::classify::stats(&r.diffs, &r.hud, &r.states, &r.segments, &cfg);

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
        st.deleted as f32 / 30.0,
        st.deleted_ratio * 100.0
    );
    println!(
        "  确定误删  : {} 帧 ({:.3}%)  ← 目标 0",
        st.misdelete,
        st.misdelete_ratio * 100.0
    );

    // 逐帧导出：Python 探针的 frame 是 1-based，Rust 下标 i 对应 frame = i+1
    let out = "rust_bench.csv";
    if let Ok(mut f) = std::fs::File::create(out) {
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
        println!("\n  已导出: {}（{} 行）", out, st.frames);
    }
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
    分析硬件: usize,
    cpu线程: usize,
    container: usize,
    要音频: bool,
    保留原关键帧: bool,
    fps: f32,
) -> eframe::Result<()> {
    let ff = match engine::decode::resolve_ffmpeg("") {
        Some(p) => p,
        None => {
            eprintln!("[错误] 未找到 ffmpeg");
            std::process::exit(1);
        }
    };
    println!("ffmpeg = {ff}");
    println!("video  = {视频}");

    // ── 先跑判据 ──
    // 分析硬件：0=CPU 1=GPU 2=CUDA（与 `engine::hw::分析硬件表` 同序）
    // 走这条路是为了能**无头**验证 `hw::解析` 的实测/回退逻辑。
    let mut cfg = engine::Cfg::default();
    cfg.分析硬件 = engine::hw::分析硬件表
        .get(分析硬件)
        .copied()
        .unwrap_or(engine::hw::分析硬件::CPU);
    // CPU 线程预算（默认 = 逻辑线程 − 4，与 GUI 一致）；0 = 不写 -threads
    cfg.cpu线程 = cpu线程.min(engine::hw::线程上限());
    println!(
        "分析硬件 = {} · CPU 线程 = {}（上限 {}）",
        cfg.分析硬件.短名(),
        cfg.cpu线程,
        engine::hw::线程上限()
    );
    let sh = Arc::new(Mutex::new(engine::Shared::default()));
    engine::spawn_real(sh.clone(), 视频.to_string(), ff.clone(), fps, cfg);
    loop {
        std::thread::sleep(std::time::Duration::from_millis(400));
        let (running, stage, done) = {
            let g = sh.lock().unwrap_or_else(|e| e.into_inner());
            (g.running, g.stage.clone(), g.result.is_some())
        };
        println!("  {stage}");
        if !running && done {
            break;
        }
    }
    let 区间 = {
        let g = sh.lock().unwrap_or_else(|e| e.into_inner());
        let r = g.result.as_ref().expect("无分析结果");
        let iv = engine::export::保留区间(&r.states, r.frames);
        println!(
            "  帧数 {} / 保留 {} 段",
            r.frames,
            iv.len()
        );
        iv
    };

    // ── 再导出 ──
    let 参 = engine::export::选项 {
        视频: 视频.to_string(),
        输出: std::path::Path::new(视频)
            .parent()
            .unwrap_or(std::path::Path::new("."))
            .join(&输出名),
        fps,
        区间,
        编码硬件: codec,
        编码格式: format,
        容器: container,
        要音频,
        保留原关键帧,
        硬解: true,
    };
    println!(
        "导出 → {}（编码器 {} · 格式 {} · 码率照抄源视频 · 容器 {} · 音频 {} · 直通 {}）",
        参.输出.display(),
        参.硬件().显示名(),
        参.格式档().名称(),
        参.容器().扩展名,
        if 要音频 { "开" } else { "关" },
        if 保留原关键帧 { "开" } else { "关" },
    );

    let r = engine::export::导出实跑(&sh, &ff, &参);
    println!("\n[导出结果]");
    println!("  成功    : {}", r.成功);
    println!("  直通    : {}", r.直通);
    println!("  实际编码: {}", r.实际编码器);
    println!("  用时    : {:.1} 秒", r.用时秒);
    println!("  消息    : {}", r.消息);
    // 引擎日志（关键帧判定 / 编码器回退 / 源无音频…）都进这里
    let g = sh.lock().unwrap_or_else(|e| e.into_inner());
    if !g.log.is_empty() {
        println!("\n[日志]");
        for l in &g.log {
            println!("  {l}");
        }
    }
    Ok(())
}

/// 无头核查 ffmpeg：把每个候选的结论打出来（含"为什么不可用"）
fn run_ffcheck() -> eframe::Result<()> {
    use engine::ffmpeg_setup as F;
    println!("候选顺序：");
    for c in F::候选("") {
        let 存在 = c == "ffmpeg" || std::path::Path::new(&c).exists();
        match F::核查缓存(&c) {
            Some(a) => println!(
                "  {} [{}]  {}\n      {}",
                if a.可用() { "✓ 可用" } else { "✗ 不可用" },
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
            let dir = F::exe旁();
            println!("exe 旁：{}", dir.display());
            println!("目标路径：{}", F::目标路径().display());
        }
        None => {
            println!("\n没有可用 ffmpeg —— 按当前配置会从远端下载到 {}", F::目标路径().display());
        }
    }
    Ok(())
}

/// 无头下载定制 ffmpeg（落盘到 exe 旁边，做一次能力核查）
fn run_ffget() -> eframe::Result<()> {
    use engine::ffmpeg_setup as F;
    let 目标 = F::目标路径();
    println!("下载目标：{}", 目标.display());
    println!("（流式解压，不写 %TEMP%，不写 C 盘）");
    let mut 上次 = 0u64;
    let mut 报 = |已: u64, 总: u64| {
        // 每 1 MB 打一次，别把控制台刷爆
        if 已 / 1048576 != 上次 / 1048576 || 已 == 总 {
            println!("  {} / {}", 已 / 1048576, if 总 > 0 { (总 / 1048576).to_string() } else { "?".into() } );
            上次 = 已;
        }
    };
    match F::下载(&目标, &mut 报) {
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

/// 载入应用图标（借自 `D:/work/MeowNovels`，512×512 PNG）
///
/// 这里是**窗口/任务栏图标**（运行时生效）。`.exe` 文件本身的图标要等 P3 打包时
/// 用 `assets/icon.ico`（6 个尺寸）走资源编译。
fn load_icon() -> Option<egui::IconData> {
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

