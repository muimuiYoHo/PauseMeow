//! 无头导出喵 给自检用

use crate::bench::应用分析参数;
use crate::退出错误;
use gui_shell::application::engine;
use gui_shell::application::export;
use gui_shell::domain::analysis;
use gui_shell::domain::log_codes as 日志;
use gui_shell::domain::{classify, decode};
use gui_shell::infrastructure::hw;
use std::sync::{Arc, Mutex};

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
) -> () {
    let ff = match decode::resolve_ffmpeg("") {
        Some(p) => p,
        None => {
            日志::记("Error-Core-001", "");
            std::process::exit(1);
        }
    };
    println!("ffmpeg = {ff}");
    println!("video  = {视频}");

    let mut cfg = analysis::Cfg::default();

    应用分析参数(&mut cfg);
    cfg.冻结解码 = hw::解码硬件表
        .get(冻结解码)
        .copied()
        .unwrap_or(hw::解码硬件::CPU);
    cfg.冻结计算 = hw::计算硬件表
        .get(冻结计算)
        .copied()
        .unwrap_or(hw::计算硬件::CPU);

    cfg.cpu线程 = cpu线程.min(hw::线程上限());

    {
        let 实 = hw::解析方案(cfg.冻结解码, cfg.冻结计算, &ff, 视频);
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
            hw::线程上限()
        );
        if let Some(r) = &实.备注 {
            println!("  └ {r}");
        }
    }
    let 共享状态 = Arc::new(Mutex::new(analysis::Shared::default()));
    engine::安装日志显示端(&共享状态);
    engine::spawn_real(共享状态.clone(), 视频.to_string(), ff.clone(), fps, cfg.clone());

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
        let iv = export::保留区间(&r.states, r.frames);
        let st = classify::stats(&r.diffs, &r.hud, &r.states, &r.segments, &r.签名, &cfg);
        (iv, st, r.elapsed_ms, r.fps)
    };

    let fps = if 真fps > 0.0 { 真fps } else { fps };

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

    if std::env::var("ZT_DUMP_RANGES").is_ok() {
        println!("（ZT_DUMP_RANGES 已开：只诊断区间，不导出）");
        return;
    }

    let 参 = export::选项 {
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
        编码效率: export::编码效率表
            .get(编码效率)
            .copied()
            .unwrap_or_default(),
        超分倍数,
        插帧帧率,
        cpu分段: cpu分段.clamp(1, 4),
    };
    if 参.硬件() == export::导出硬件::DLSS {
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
            export::音频格式表
                .get(音频导出格式)
                .map(|f| f.名称)
                .unwrap_or("完整导出")
        } else {
            "跟随剪切"
        },
    );

    let 导出参 = 参.clone();
    let 导出共享状态 = 共享状态.clone();
    let 导出ff = ff.clone();
    let 导始 = std::time::Instant::now();
    let 句柄 = std::thread::spawn(move || export::实际运行导出(&导出共享状态, &导出ff, &导出参));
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
    let r = 句柄.join().unwrap_or_else(|_| export::结果 {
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

    if r.成功 {
        let 完成文案 = export::完成上报(&参, &r, 导始.elapsed().as_secs_f32());
        日志::记("Info-Export-001", 完成文案);
    }

    let g = 共享状态.lock().unwrap_or_else(|e| e.into_inner());
    if !g.日志行.is_empty() {
        println!("\n[日志]");
        for l in &g.日志行 {
            println!("  {l}");
        }
    }
    drop(g);

    if !r.成功 {
        std::process::exit(1);
    }
}
