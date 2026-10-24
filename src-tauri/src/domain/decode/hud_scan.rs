//! HUD 扫描喵 有池化版本

use super::*;

pub fn 取hud帧(ffmpeg: &str, video: &str, 帧数: usize, 解码参数: &[String]) -> Vec<Vec<u8>> {
    let mut child = match spawn(ffmpeg, video, &vf_hud(), 解码参数) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("{e}");
            return Vec::new();
        }
    };
    let Some(stdout) = child.stdout.take() else {
        return Vec::new();
    };
    let mut r = BufReader::with_capacity(1 << 20, stdout);
    let mut 出: Vec<Vec<u8>> = Vec::with_capacity(帧数);
    let mut buf = vec![0u8; HUD_BYTES];
    while 出.len() < 帧数 && r.read_exact(&mut buf).is_ok() {
        出.push(buf.clone());
    }
    let _ = child.kill();
    let _ = child.wait();
    出
}

pub fn scan_hud(
    共享状态: &Arc<Mutex<Shared>>,
    ffmpeg: &str,
    video: &str,
    expect: usize,
    det: &Detector,
    out: &mut Vec<HudState>,
    掩码: &[bool],
    解码参数: &[String],

    继承: bool,
) {
    let total = if expect > 0 { Some(expect) } else { None };
    let vf = vf_hud();
    let mut child = match spawn(ffmpeg, video, &vf, 解码参数) {
        Ok(c) => c,
        Err(e) => {
            日志::记("Error-Data-002", e);
            return;
        }
    };
    let Some(stdout) = child.stdout.take() else {
        日志::记("Error-Data-001", "");
        return;
    };
    let mut r = BufReader::with_capacity(1 << 20, stdout);
    let mut buf = vec![0u8; HUD_BYTES];
    let mut i = 0usize;

    let mut 上次 = HudState::default();
    while r.read_exact(&mut buf).is_ok() {

        let 要算 = 掩码.is_empty() || 掩码.get(i).copied().unwrap_or(false);
        if 要算 {
            上次 = det.detect(&buf, 360, 150);
            out.push(上次);
        } else if 继承 {

            out.push(上次);
        } else {
            out.push(HudState {
                btn_pause: 0.0,
                btn_run: 0.0,
                spd1: 0.0,
                spd2: 0.0,
            });
        }
        i += 1;
        let n = i;
        if let Ok(mut g) = 共享状态.lock() {
            g.tick += 1;
            写进度(&mut g, n, total, 0.5, 0.99, 1);
            if n % 60 == 0 && !g.并行中 {
                g.stage = crate::domain::log_text::阶段_HUD(n, total);
            }
        }
    }
    let _ = child.wait();
}

pub fn scan_hud_池(
    共享状态: &Arc<Mutex<Shared>>,
    ffmpeg: &str,
    video: &str,
    expect: usize,
    线程数: usize,
    out: &mut Vec<HudState>,
    掩码: &[bool],
    解码参数: &[String],
    继承: bool,
    闸门: Option<&帧号闸门>,

    共享掩码: Option<&Arc<Mutex<Vec<bool>>>>,
) -> usize {
    use std::sync::mpsc::sync_channel;

    let total = if expect > 0 { Some(expect) } else { None };
    let mut child = match spawn(ffmpeg, video, &vf_hud(), 解码参数) {
        Ok(c) => c,
        Err(e) => {
            日志::记("Error-Data-002", e);
            return 0;
        }
    };
    let Some(stdout) = child.stdout.take() else {
        日志::记("Error-Data-001", "");
        return 0;
    };

    let 线程数 = 线程数.max(2);

    let 容量 = if 闸门.is_some() { 2560 } else { (线程数 * 4).clamp(16, 512) };
    let (tx帧, rx帧) = sync_channel::<(usize, Vec<u8>)>(容量);
    let (tx果, rx果) = sync_channel::<(usize, HudState)>(容量);

    let rx帧 = Arc::new(Mutex::new(rx帧));

    let (总帧, 槽) = std::thread::scope(|s| {
        let 进度 = Arc::clone(共享状态);

        let 闸 = 闸门.cloned();
        let 共 = 共享掩码.cloned();
        let 生产 = s.spawn(move || {
            let mut r = BufReader::with_capacity(1 << 20, stdout);
            let mut buf = vec![0u8; HUD_BYTES];
            let mut i = 0usize;
            while r.read_exact(&mut buf).is_ok() {

                let 要算 = if let Some(g) = &闸 {
                    if !g.等第i帧(i) {
                        false
                    } else {

                        match &共 {
                            Some(v) => v
                                .lock()
                                .unwrap_or_else(|e| e.into_inner())
                                .get(i)
                                .copied()
                                .unwrap_or(false),
                            None => 掩码.get(i).copied().unwrap_or(false),
                        }
                    }
                } else {
                    掩码.is_empty() || 掩码.get(i).copied().unwrap_or(false)
                };
                if 要算 && tx帧.send((i, buf.clone())).is_err() {
                    i += 1;
                    break;
                }
                i += 1;
                if let Ok(mut g) = 进度.lock() {
                    g.tick += 1;
                    写进度(&mut g, i, total, 0.5, 0.99, 1);
                    if i % 60 == 0 && !g.并行中 {
                        g.stage = crate::domain::log_text::阶段_HUD(i, total);
                    }
                }
            }
            i
        });

        for _ in 0..线程数 {
            let rx帧 = Arc::clone(&rx帧);
            let tx果 = tx果.clone();
            s.spawn(move || {
                let Ok(det) = Detector::load() else { return };
                loop {
                    let 活 = rx帧.lock().unwrap_or_else(|e| e.into_inner()).recv();
                    match 活 {
                        Ok((idx, buf)) => {
                            if tx果.send((idx, det.detect(&buf, 360, 150))).is_err() {
                                break;
                            }
                        }
                        Err(_) => break,
                    }
                }
            });
        }
        drop(tx果);

        let mut 槽: Vec<Option<HudState>> = Vec::new();
        for (idx, h) in rx果 {
            if 槽.len() <= idx {
                槽.resize(idx + 1, None);
            }
            槽[idx] = Some(h);
        }
        (生产.join().unwrap_or(0), 槽)
    });

    out.clear();
    out.reserve(总帧);
    let mut 上次 = HudState::default();
    for i in 0..总帧 {
        match 槽.get(i).and_then(|o| o.as_ref()) {
            Some(h) => {
                上次 = *h;
                out.push(*h);
            }
            None if 继承 => out.push(上次),
            None => out.push(HudState::default()),
        }
    }
    let _ = child.wait();
    总帧
}
