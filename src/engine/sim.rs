//! 模拟分析引擎：不依赖素材 / ffmpeg，生成结构真实的数据来驱动整套 UI。
//!
//! 生成的信号严格符合实测语义：
//!   · 暂停段   → 帧差≈0、大按钮=▶、倍速图标在    → 会被判为"可剪"
//!   · 暂停+操作 → 帧差≈0、大按钮=▶、倍速图标消失  → 不会判为"可剪"
//!   · 正常运行  → 帧差大、大按钮=‖

use crate::engine::{
    classify, push_log, Analysis, HudState, PreviewFrame, Shared, PROC_H, PROC_W,
};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

pub fn spawn(sh: Arc<Mutex<Shared>>, frames: usize, fps: f32, cfg: crate::engine::Cfg) {
    thread::spawn(move || {
        {
            let mut g = sh.lock().unwrap_or_else(|e| e.into_inner());
            g.running = true;
            g.progress = 0.0;
            g.stage = crate::ui_text::阶段_生成模拟数据.into();
            g.result = None;
        }
        push_log(&sh, crate::ui_text::日志_模拟开始(frames, fps));

        let t0 = Instant::now();
        let mut seed = 12345u32;
        let mut rnd = move || {
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            ((seed >> 8) & 0xFFFF) as f32 / 65535.0
        };

        let mut diffs = vec![0f32; frames];
        let mut hud = vec![HudState::default(); frames];
        let mut kinds: Vec<u8> = vec![0; frames]; // 1=纯暂停 2=暂停+操作 0=正常

        // 造 18 个暂停片段
        let mut pos = 90usize;
        let mut made = 0usize;
        while pos + 60 < frames && made < 18 {
            let len = 40 + (rnd() * 200.0) as usize;
            let end = (pos + len).min(frames);
            let busy = rnd() > 0.55; // 一部分片段里玩家开始操作
            let split = if busy { pos + (len as f32 * 0.45) as usize } else { end };
            for i in pos..end {
                kinds[i] = if i < split { 1 } else { 2 };
            }
            made += 1;
            pos = end + 30 + (rnd() * 120.0) as usize;
        }

        for i in 0..frames {
            let noise = (rnd() - 0.5) * 0.02;
            match kinds[i] {
                1 => {
                    diffs[i] = 0.004 + noise.abs();
                    hud[i] = HudState { btn_pause: 0.985, btn_run: 0.4, spd1: 0.995, spd2: 0.28 };
                }
                2 => {
                    diffs[i] = 0.004 + noise.abs();
                    hud[i] = HudState { btn_pause: 0.985, btn_run: 0.4, spd1: 0.31, spd2: 0.30 };
                }
                _ => {
                    diffs[i] = 2.0 + rnd() * 6.0;
                    hud[i] = HudState { btn_pause: 0.61, btn_run: 0.97, spd1: 0.37, spd2: 0.99 };
                }
            }
        }

        // 分批推进进度，并周期产出合成预览帧
        let chunk = (frames / 60).max(1);
        let mut i = 0;
        let mut batch = 0usize;
        while i < frames {
            thread::sleep(Duration::from_millis(10));
            i = (i + chunk).min(frames);
            batch += 1;
            let mut g = sh.lock().unwrap_or_else(|e| e.into_inner());
            g.progress = i as f32 / frames as f32;
            g.stage = crate::ui_text::阶段_模拟进度(i, frames);
            g.tick += 1;
            if batch % 3 == 0 {
                g.preview = Some(PreviewFrame {
                    w: PROC_W,
                    h: PROC_H,
                    gray: synth_frame(frames, i, batch),
                    seq: g.tick,
                    frame: i,
                });
            }
        }

        let mut states = classify::classify(&diffs, &hud, &cfg);
        let segments = classify::build_segments(&mut states, &diffs, &cfg);
        let scores: Vec<f32> = hud.iter().map(|h| h.btn_pause).collect();
        let elapsed_ms = t0.elapsed().as_secs_f64() * 1000.0;

        let mut g = sh.lock().unwrap_or_else(|e| e.into_inner());
        g.result = Some(Analysis {
            frames,
            fps,
            scores,
            diffs,
            hud,
            states,
            segments,
            source: crate::ui_text::来源_模拟数据.into(),
            elapsed_ms,
            used_hud: cfg.use_hud,
            // 模拟数据不走跳帧，全部帧都算过
            实算: frames,
        });
        g.running = false;
        g.progress = 1.0;
        g.stage = crate::ui_text::阶段_完成.into();
        drop(g);
        push_log(&sh, format!("{} {}", crate::ui_text::日志_模拟完成, crate::ui_text::日志_毫秒耗时(elapsed_ms)));
    });
}

fn synth_frame(total: usize, i: usize, batch: usize) -> Vec<u8> {
    let mut v = vec![0u8; PROC_W * PROC_H];
    let p = i as f32 / total.max(1) as f32;
    for y in 0..PROC_H {
        for x in 0..PROC_W {
            let base = 24.0 + 70.0 * (x as f32 / PROC_W as f32) + 26.0 * (y as f32 / PROC_H as f32);
            v[y * PROC_W + x] = base as u8;
        }
    }
    let cx = (p * (PROC_W - 60) as f32) as usize;
    let cy = 40 + (batch % 7) * 20;
    for y in cy..(cy + 26).min(PROC_H) {
        for x in cx..(cx + 40).min(PROC_W) {
            v[y * PROC_W + x] = 210;
        }
    }
    for y in 12..34 {
        for x in (PROC_W - 54)..(PROC_W - 14) {
            v[y * PROC_W + x] = 245;
        }
    }
    v
}
