//! 无头导出（从 main.rs 拆出，2026-10-21）。

use crate::engine;
use super::bench::应用分析参数;
use super::退出错误;
use std::sync::{Arc, Mutex};
use crate::log_codes as 码;

/// 无头导出：跑判据 → `engine::export::导出实跑` → 打印结果。
///
/// 为什么需要它：导出是**最容易悄悄出错**的一段（滤镜图拼接、音频分支、
/// `-c copy` 直通判定），而 GUI 的导出按钮没法自动点。没有这条通路就只能
/// 靠肉眼验证 —— 那等于没有验证。
#[allow(clippy::too_many_arguments)]
pub(crate) fn run_export(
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
        let Some(r) = g.result.as_ref() else {
            退出错误("--export 需要先完成分析（当前无分析结果）");
        };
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
