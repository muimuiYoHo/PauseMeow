//! 无头分析和判据矩阵喵 跑完就退

use crate::{命令行参数, 计算启动以来秒数, 退出错误};
use gui_shell::application::engine;
use gui_shell::domain::analysis;
use gui_shell::domain::log_codes as 日志;
use gui_shell::domain::{classify, decode, hud};
use gui_shell::infrastructure::hw;
use std::io::Write;
use std::sync::{Arc, Mutex};

pub(crate) fn run_bench(path: &str) -> () {
    use std::time::Instant;

    let ff = match decode::resolve_ffmpeg("") {
        Some(p) => p,
        None => {
            日志::记("Error-Core-001", "");
            std::process::exit(1);
        }
    };
    日志::记("Info-Core-002", format!("启动→ffmpeg定位: {:.3}s", 计算启动以来秒数()));
    println!("ffmpeg  = {}", ff);
    println!("video   = {}", path);

    let mut cfg = analysis::Cfg::default();

    应用分析参数(&mut cfg);
    let 共享状态 = Arc::new(Mutex::new(analysis::Shared::default()));
    engine::安装日志显示端(&共享状态);
    match hud::Detector::load() {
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

            format!("自动({})", hw::自动池线程(cfg.cpu线程))
        } else {
            "关".to_owned()
        }
    );
    {
        let 实 = hw::解析方案(cfg.冻结解码, cfg.冻结计算, &ff, path);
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
    日志::记("Info-Core-002", format!("启动→引擎线程派出: {:.3}s", 计算启动以来秒数()));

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
            日志::记("Warn-Core-001", "超时");
            break;
        }
    }
    日志::记("Info-Core-002", format!("启动→轮询发现完成: {:.3}s", 计算启动以来秒数()));

    let g = 共享状态.lock().unwrap_or_else(|e| e.into_inner());
    let Some(r) = &g.result else { return; };
    let st = classify::stats(&r.diffs, &r.hud, &r.states, &r.segments, &r.签名, &cfg);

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

        st.deleted as f32 / r.fps.max(1.0),
        st.deleted_ratio * 100.0
    );
    println!(
        "  确定误删  : {} 帧 ({:.3}%)  ← 目标 0",
        st.misdelete,
        st.misdelete_ratio * 100.0
    );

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

    drop(g);
    日志::记("Info-Core-002", format!("启动→CSV落盘: {:.3}s", 计算启动以来秒数()));
}

pub(crate) fn run_matrix(path: &str) -> () {
    use analysis::跳帧判据::{定长, 状态窗口};
    let ff = match decode::resolve_ffmpeg("") {
        Some(p) => p,
        None => {
            日志::记("Error-Core-001", "");
            std::process::exit(1);
        }
    };
    println!("[算法验证] 跳帧判据矩阵");
    println!("  视频   = {path}");
    println!("  ffmpeg = {ff}");
    println!("  判据   = 帧差<{} AND 大按钮=▶ AND 倍速图标在（阈值 {}）", analysis::Cfg::default().freeze_diff, analysis::Cfg::default().hud_thresh);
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

    let 过滤: Vec<String> = std::env::args()
        .collect::<Vec<_>>()
        .iter()
        .position(|a| a == "--cfg")
        .and_then(|i| std::env::args().nth(i + 1))
        .map(|v| v.split(',').map(|s| s.trim().to_owned()).collect())
        .unwrap_or_default();
    let 表: Vec<(String, analysis::Cfg)> = if 过滤.is_empty() {
        表
    } else {
        表.into_iter()
            .filter(|(名, _)| 过滤.iter().any(|k| 名.contains(k.as_str())))
            .collect()
    };
    println!("  本次配置 = {}", 表.iter().map(|(n, _)| n.as_str()).collect::<Vec<_>>().join(" / "));
    println!();

    let mut 参照: Option<analysis::Analysis> = None;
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
}

pub(crate) fn 跑一次分析(
    path: &str,
    ff: &str,
    cfg: analysis::Cfg,
    名: &str,
    基准: Option<&analysis::Analysis>,
) -> (跑次, Option<analysis::Analysis>) {
    let 共享状态 = Arc::new(Mutex::new(analysis::Shared::default()));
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
            日志::记("Warn-Core-001", format!("超时: {名}"));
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
    let 是删 = |s: u8| s == analysis::FRAME_AUTO_DEL || s == analysis::FRAME_MANUAL_DEL;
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

pub(crate) fn 应用分析参数(cfg: &mut analysis::Cfg) {
    let args: Vec<String> = 命令行参数();
    if let Some(i) = args.iter().position(|a| a == "--skip") {
        if let Some(v) = args.get(i + 1).and_then(|s| s.parse::<usize>().ok()) {
            cfg.skip = v.min(3);
        }
    }

    if let Some(i) = args.iter().position(|a| a == "--rule") {
        if let Some(v) = args.get(i + 1).and_then(|s| s.parse::<usize>().ok()) {
            cfg.跳帧判据 = if v == 0 {
                analysis::跳帧判据::状态窗口
            } else {
                analysis::跳帧判据::定长
            };
        }
    }

    if let Some(i) = args.iter().position(|a| a == "--k") {
        if let Some(v) = args.get(i + 1).and_then(|s| s.parse::<usize>().ok()) {
            cfg.跳帧子步长 = v.clamp(1, 3);
        }
    }

    if let Some(i) = args.iter().position(|a| a == "--dhw") {
        if let Some(v) = args.get(i + 1).and_then(|s| s.parse::<usize>().ok()) {
            cfg.冻结解码 = hw::解码硬件表
                .get(v)
                .copied()
                .unwrap_or(hw::解码硬件::CPU);
        }
    }
    if let Some(i) = args.iter().position(|a| a == "--chw") {
        if let Some(v) = args.get(i + 1).and_then(|s| s.parse::<usize>().ok()) {
            cfg.冻结计算 = hw::计算硬件表
                .get(v)
                .copied()
                .unwrap_or(hw::计算硬件::CPU);
        }
    }

    if args.iter().any(|a| a == "--nopipe") {
        cfg.流水线 = false;
    }

    if args.iter().any(|a| a == "--nohebing") {
        cfg.合并链 = false;
    }

    if args.iter().any(|a| a == "--skiplf") {
        cfg.跳过去块滤波 = true;
    }

    if args.iter().any(|a| a == "--noskip") {
        cfg.跳过去块滤波 = false;
    }

    // --seg N   = 固定段数
    // --seg auto = 按 CPU 线程数自动（每 8 线程一段，钳 2..=8）
    if let Some(i) = args.iter().position(|a| a == "--seg") {
        match args.get(i + 1).map(|s| s.as_str()) {
            Some("auto") | Some("自动") => cfg.段数自动 = true,
            Some(v) => {
                if let Ok(n) = v.parse::<usize>() {
                    cfg.分片段数 = n;
                    cfg.段数自动 = false;
                }
            }
            None => {}
        }
    }

    if let Some(i) = args.iter().position(|a| a == "--gpu-seg") {
        if let Some(v) = args.get(i + 1).and_then(|s| s.parse::<usize>().ok()) {
            cfg.gpu段数 = v;
        }
    }

    // --cuda-seg 是 --gpu-seg 的显式别名（都指 NVDEC 段数）
    if let Some(i) = args.iter().position(|a| a == "--cuda-seg") {
        if let Some(v) = args.get(i + 1).and_then(|s| s.parse::<usize>().ok()) {
            cfg.gpu段数 = v;
        }
    }

    // --oversub：线程超订系数 1.0~2.0（0.1 步进），每段线程 = CPU线程 × 超订 / CPU段数
    // auto / 自动 = 2.0（总线程 = 线程数 × 2，实测甜点）；也可以写 1.0~2.0 的任意值（0.1 步进）
    if let Some(i) = args.iter().position(|a| a == "--oversub") {
        match args.get(i + 1).map(|s| s.as_str()) {
            Some("auto") | Some("自动") => cfg.超订 = 2.0,
            Some(v) => {
                if let Ok(x) = v.parse::<f64>() {
                    cfg.超订 = ((x * 10.0).round() / 10.0).clamp(1.0, 2.0);
                }
            }
            None => {}
        }
    }

    // --cpu-seg：显式指定 CPU 解码段数，硬解段数自动 = 总段数 − cpu段数
    if let Some(i) = args.iter().position(|a| a == "--cpu-seg") {
        if let Some(v) = args.get(i + 1).and_then(|s| s.parse::<usize>().ok()) {
            cfg.cpu段数 = Some(v);
        }
    }

    if let Some(i) = args.iter().position(|a| a == "--gpu-seg-idx") {
        if let Some(v) = args.get(i + 1).and_then(|s| s.parse::<usize>().ok()) {
            std::env::set_var("ZT_GPUSEG_IDX", v.to_string());
        }
    }

    if let Some(i) = args.iter().position(|a| a == "--pool") {
        if let Some(v) = args.get(i + 1).and_then(|s| s.parse::<usize>().ok()) {
            cfg.工作池 = v;
        }
    }

    if let Some(i) = args.iter().position(|a| a == "--cthreads") {
        if let Some(v) = args.get(i + 1).and_then(|s| s.parse::<usize>().ok()) {
            cfg.cpu线程 = v;
        }
    }
}

pub(crate) fn 构建配置(名: &str, skip: usize, 判据: analysis::跳帧判据, k: usize) -> (String, analysis::Cfg) {
    let mut c = analysis::Cfg::default();
    c.skip = skip;
    c.跳帧判据 = 判据;
    c.跳帧子步长 = k;
    (名.to_owned(), c)
}

pub(crate) fn run_hudbench(path: &str) -> () {
    use std::time::Instant;
    let ff = match decode::resolve_ffmpeg("") {
        Some(p) => p,
        None => {
            日志::记("Error-Core-001", "");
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

    let t0 = Instant::now();
    let 帧 = decode::取hud帧(&ff, path, n, &[]);
    let 解码秒 = t0.elapsed().as_secs_f64();
    if 帧.is_empty() {
        日志::记("Error-Core-002", "");
        return;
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
            if hud::Detector::load().is_err() {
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

                    let det = match hud::Detector::load() {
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
}

pub(crate) struct 跑次 {
    名: String,
    毫秒: f64,
    实算: usize,
    段: usize,
    删: usize,

    漏删: usize,

    误删: usize,
}
