//! 无头分析与判据矩阵（从 main.rs 拆出，2026-10-21）。

use crate::engine;
use crate::{命令行参数, 计算启动以来秒数};
use super::退出错误;
use std::io::Write;
use std::sync::{Arc, Mutex};
use crate::log_codes as 码;

pub(crate) fn run_bench(path: &str) -> eframe::Result<()> {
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

/// `--bench <视频> --matrix`：把「跳帧判据 × 窗口 × 抽样步长」整张表跑一遍。
///
/// 基准 = **逐帧全算**（`窗口 = 0`）：它的判定结果是"标准答案"，
/// 后面每一行的「漏删 / 误删」都是拿它逐帧比出来的 ——
/// 这才是"跳帧省的时间值不值"真正该看的数字（光看耗时会被"跳得越狠越快"骗）。
pub(crate) fn run_matrix(path: &str) -> eframe::Result<()> {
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

/// 跑一次完整分析（阻塞到出结果），把结论压成一行；顺便把 `Analysis` 交回给出题人。
pub(crate) fn 跑一次分析(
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

/// 把 CLI 通用分析参数应用到 `cfg`（`--bench` 与 `--export` 共用）。
///
/// 识别：`--skip` `--rule` `--k` `--dhw` `--chw` `--nopipe` `--nohebing`
/// `--skiplf` `--noskip` `--seg` `--gpu-seg` `--gpu-seg-idx` `--pool` `--cthreads`
///
/// （2026-10-16 从 `run_bench` 抽出——用户指出「导出里没有 3k 分析效率」：
///  根因即 `--export` 以前不解析这些参数、只能纯 CPU 分析。抽出后导出同样
///  可 `--gpu-seg 1 --seg 4 --cthreads 32` 吃上 GPU 混合（实测全片 15.2s→8.9s）。）
pub(crate) fn 应用分析参数(cfg: &mut engine::Cfg) {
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

/// 造一个矩阵配置（界面里判据/k 已定稿隐藏，这里靠 CLI 复现做 A/B）。
pub(crate) fn 构建配置(名: &str, skip: usize, 判据: engine::跳帧判据, k: usize) -> (String, engine::Cfg) {
    let mut c = engine::Cfg::default();
    c.skip = skip;
    c.跳帧判据 = 判据;
    c.跳帧子步长 = k;
    (名.to_owned(), c)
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
pub(crate) fn run_hudbench(path: &str) -> eframe::Result<()> {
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
            if engine::hud::Detector::load().is_err() {
        退出错误("HUD 模板加载失败");
    }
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
                    let det = match engine::hud::Detector::load() {
        Ok(d) => d,
        Err(e) => 退出错误(format!("HUD 模板加载失败：{e}")),
    };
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

pub(crate) struct 跑次 {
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
