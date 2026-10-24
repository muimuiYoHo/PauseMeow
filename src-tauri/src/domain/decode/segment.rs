//! 分段和锚点喵 段版扫描很挑素材

use super::*;

#[derive(Clone, Copy, Debug, Default)]
pub struct 段落点 {

    pub 首帧: i64,

    pub 起点: usize,

    pub 相位: usize,
}

#[derive(Default)]
pub struct 段扫描产物 {
    pub 差: Vec<f32>,
    pub 掩码: Vec<bool>,

    pub hud: Vec<HudState>,

    pub 签名: Vec<u8>,
    pub 对齐: 段落点,
    pub 读计数: usize,

    pub 读帧秒: f64,

    pub 本地秒: f64,

    pub 收尾秒: f64,
}

pub struct 锚通道 {
    pub(super) 槽: Mutex<Option<Result<(Vec<u8>, Vec<u8>), String>>>,
    pub(super) 变: Condvar,
}

pub(super) fn 取缩略图(p1: &[u8]) -> Vec<f32> {
    let mut out = vec![0f32; 22 * 40];
    for br in 0..22usize {
        for bc in 0..40usize {
            let mut acc = 0u32;
            for r in 0..10usize {
                let 行 = br * 10 + r;
                let 起 = 行 * 400 + bc * 10;
                for c in 0..10usize {
                    acc += p1[起 + c] as u32;
                }
            }
            out[br * 40 + bc] = acc as f32 / 100.0;
        }
    }
    out
}

#[cfg_attr(not(test), allow(dead_code))]
pub(super) fn 寻找锚点(锚缩: &[f32], 缓冲缩: &[Vec<f32>]) -> (usize, f32) {
    let mut 最佳 = (0usize, f32::MAX);
    for (j, fr) in 缓冲缩.iter().enumerate() {
        let mut acc = 0f32;
        for k in 0..锚缩.len() {
            acc += (锚缩[k] - fr[k]).abs();
        }
        let v = acc / 锚缩.len() as f32;
        if v < 最佳.1 {
            最佳 = (j, v);
        }
    }
    最佳
}

pub(super) fn 寻找锚点对(锚1缩: &[f32], 锚2缩: &[f32], 缓冲缩: &[Vec<f32>]) -> Option<(usize, f32, f32)> {
    if 缓冲缩.len() < 2 {
        return None;
    }
    let 单mad = |a: &[f32], b: &[f32]| -> f32 {
        let mut acc = 0f32;
        for k in 0..a.len() {
            acc += (a[k] - b[k]).abs();
        }
        acc / a.len().max(1) as f32
    };
    let mut 最佳: Option<(usize, f32, f32)> = None;
    for j in 1..缓冲缩.len() {
        let m1 = 单mad(锚1缩, &缓冲缩[j]);
        let m2 = 单mad(锚2缩, &缓冲缩[j - 1]);
        if 最佳.map_or(true, |(_, b1, b2)| m1 + m2 < b1 + b2) {
            最佳 = Some((j, m1, m2));
        }
    }
    最佳
}

pub fn 重放状态机(
    局部帧数: usize,
    相位: usize,
    相邻差: &[f32],
    周期差: &[f32],
    跳: 跳帧参,
) -> (Vec<f32>, Vec<bool>) {
    let skip = 跳.窗口;
    let 步长 = 跳.子步长.max(1);
    let 冻结阈值 = 跳.冻结阈值;
    let mut 差: Vec<f32> = vec![未知帧差; 局部帧数];
    let mut 掩码: Vec<bool> = vec![false; 局部帧数];
    let mut 跳过剩余 = 0usize;
    let mut 待补: Vec<usize> = Vec::new();
    let mut 上一状态: Option<bool> = None;
    let mut 基准差: f32 = 0.0;
    for i in 0..局部帧数 {
        let p = 相位 + i;

        let 采样 = if i == 0 {
            true
        } else if 跳过剩余 > 0 {
            跳过剩余 -= 1;
            待补.push(i);
            false
        } else {
            跳过剩余 = skip;
            true
        };
        if 采样 {

            let cur = if i == 0 {
                0.0
            } else if i == 1 {
                相邻差[p]
            } else {
                周期差[p]
            };
            差[i] = cur;
            掩码[i] = true;
            let 本状态 = cur < 冻结阈值;
            let 中间 = std::mem::take(&mut 待补);
            let 上一差 = 基准差;
            let 要查 = 要回补(跳.判据, 上一状态, 本状态);
            上一状态 = Some(本状态);
            if 要查 {
                for (位置, j) in 中间.iter().enumerate() {
                    let j = *j;
                    if 位置 % 步长 == 0 {

                        差[j] = 相邻差[相位 + j];
                        掩码[j] = true;
                    } else if 跳.继承未分析() {
                        差[j] = 上一差;
                    }
                }
            } else if 跳.继承未分析() {
                for j in &中间 {
                    差[*j] = 上一差;
                }
            }
            基准差 = cur;
        }
    }
    (差, 掩码)
}

#[allow(clippy::too_many_arguments)]
pub fn scan_合并_段(
    共享状态: &Arc<Mutex<Shared>>,
    ffmpeg: &str,
    video: &str,
    vf: &str,
    段起点: usize,
    段长: usize,
    下一段起点: Option<usize>,
    段序: usize,
    总帧: usize,
    跳: 跳帧参,
    要hud: bool,
    ncc档: crate::domain::hud::计算硬件,
    池线程: usize,
    解码参数前: &[String],
    取帧数: usize,
    继承: bool,
    锚入: Option<&锚通道>,
    锚出: Option<&锚通道>,
    out: &mut 段扫描产物,
) -> Result<(), String> {
    let skip = 跳.窗口;
    let 周期 = skip + 1;
    let 开头缓冲帧数 = 96usize;
    let 末尾保留帧数 = 32usize;

    use std::sync::mpsc::{channel, sync_channel, Receiver, Sender, SyncSender};
    let 池化 = 要hud && 池线程 >= 2;

    let 计时线 = std::env::var_os("ZT_TIMELINE").is_some();
    let t派出 = Instant::now();
    let mut 首读秒: Option<f64> = None;

    let mut child = spawn_段(ffmpeg, video, vf, 解码参数前, 取帧数)?;
    let Some(stdout) = child.stdout.take() else {
        return Err("ffmpeg 没有给出标准输出".into());
    };

    let mut 诊断线程 = None;
    if 计时线 {
        if let Some(mut err) = child.stderr.take() {
            诊断线程 = Some(std::thread::spawn(move || {
                let mut s = String::new();
                let _ = err.read_to_string(&mut s);
                s
            }));
        }
    }
    let mut r = BufReader::with_capacity(1 << 20, stdout);
    let mut buf = vec![0u8; 合并帧字节];
    let mut 开头缩略: Vec<Vec<f32>> = Vec::with_capacity(开头缓冲帧数);
    let mut 末尾环: VecDeque<(usize, Vec<u8>)> = VecDeque::new();
    let mut 小环: VecDeque<(usize, Vec<u8>)> = VecDeque::new();
    let mut 相邻差: Vec<f32> = Vec::with_capacity(取帧数);
    let mut 周期差: Vec<f32> = Vec::with_capacity(取帧数);

    let mut 签名v: Vec<u8> = Vec::with_capacity(取帧数 * 签名字节);
    let mut 读计数 = 0usize;
    let mut 槽: Vec<Option<HudState>> = Vec::new();

    let mut tx任务: Option<SyncSender<(usize, Vec<u8>)>> = None;
    let mut tx果: Option<Sender<(usize, HudState)>> = None;
    let mut rx任务: Option<Arc<Mutex<Receiver<(usize, Vec<u8>)>>>> = None;
    let mut rx果: Option<Receiver<(usize, HudState)>> = None;
    if 池化 {
        let (t, r2) = sync_channel::<(usize, Vec<u8>)>(256);
        let (t2, r3) = channel::<(usize, HudState)>();
        tx任务 = Some(t);
        rx任务 = Some(Arc::new(Mutex::new(r2)));
        tx果 = Some(t2);
        rx果 = Some(r3);
    }

    let mut 读帧累计 = 0.0f64;
    let mut 本地累计 = 0.0f64;
    std::thread::scope(|s| {
        if 池化 {
            for _ in 0..池线程 {
                let (Some(rx池), Some(tx果池)) = (rx任务.as_ref(), tx果.as_ref()) else {

                    continue;
                };
                let rx任务 = Arc::clone(rx池);
                let tx果 = tx果池.clone();
                s.spawn(move || {
                    let det = match Detector::载入检测器(ncc档) {
                        Ok(d) => d,
                        Err(e) => {
                            日志::记("Warn-Data-010", format!("段内 NCC 池载入失败（该 worker 退出）：{e}"));
                            return;
                        }
                    };
                    loop {
                        let 活 = rx任务.lock().unwrap_or_else(|e| e.into_inner()).recv();
                        let Ok((p, p2d)) = 活 else { break };
                        let h = det.detect(&p2d, 360, 150);
                        if tx果.send((p, h)).is_err() {
                            break;
                        }
                    }
                });
            }
        }
        drop(tx果.take());

        loop {
            let 轮起 = Instant::now();
            if r.read_exact(&mut buf).is_err() {
                break;
            }
            let 读到 = 轮起.elapsed().as_secs_f64();
            读帧累计 += 读到;
            let p = 读计数;
            读计数 += 1;
            if p == 0 {
                首读秒 = Some(t派出.elapsed().as_secs_f64());
            }

            if 段起点 > 20000 && p < 4 && std::env::var_os("ZT_SEGDIAG").is_some() {
                let h: u64 = buf.iter().fold(0u64, |a, &b| a.wrapping_mul(31).wrapping_add(b as u64));
                eprintln!("[FRAMEHASH] 段S={} idx={} hash={:016x} 首16B={:02x?}", 段起点, p, h, &buf[..16]);
            }
            let p1 = &buf[..PX];
            采样签名(p1, &mut 签名v);

            let 邻 = 小环
                .back()
                .filter(|(q, _)| *q + 1 == p)
                .map(|(_, v)| 计算帧差(p1, v))
                .unwrap_or(0.0);
            let 周 = if p >= 周期 {
                小环
                    .iter()
                    .find(|(q, _)| *q + 周期 == p)
                    .map(|(_, v)| 计算帧差(p1, v))
                    .unwrap_or(0.0)
            } else {
                0.0
            };
            相邻差.push(邻);
            周期差.push(周);
            小环.push_back((p, p1.to_vec()));
            while 小环.len() > 周期 + 1 {
                小环.pop_front();
            }

            if p < 开头缓冲帧数 {
                开头缩略.push(取缩略图(p1));
            }
            末尾环.push_back((p, p1.to_vec()));
            while 末尾环.len() > 末尾保留帧数 {
                末尾环.pop_front();
            }

            if 要hud {
                let mut p2 = vec![0u8; HUD_BYTES];
                拆_hud(&buf, &mut p2);
                if let Some(tx) = &tx任务 {
                    let _ = tx.send((p, p2));
                }
            }

            if let Ok(mut g) = 共享状态.lock() {
                g.tick += 1;

                g.段进度[段序.min(7)] = p as f32;
                if g.段数 > 0 {
                    let n = g.段数.min(8);
                    let mut s = 0.0f32;
                    for k in 0..n {
                        s += g.段进度[k];
                    }
                    g.progress = (s / 总帧.max(1) as f32).clamp(0.0, 0.98);
                }
            }
            本地累计 += 轮起.elapsed().as_secs_f64() - 读到;
        }
        drop(tx任务.take());
    });
    let 读毕秒 = t派出.elapsed().as_secs_f64();

    let t收尾 = Instant::now();

    if 读计数 < 取帧数 && 读计数 >= 2 {
        let 末帧 = 末尾环
            .iter()
            .find(|(q, _)| *q == 读计数 - 1)
            .map(|(_, v)| v.clone());
        let 前帧 = 末尾环
            .iter()
            .find(|(q, _)| *q == 读计数 - 2)
            .map(|(_, v)| v.clone());
        if let (Some(a), Some(b)) = (末帧, 前帧) {
            if a == b {
                读计数 -= 1;
                相邻差.pop();
                周期差.pop();
            }
        }
    }

    let t_eof = t收尾.elapsed();

    if 要hud {
        if let Some(rx) = rx果.take() {
            for (p, h) in rx {
                填充进度槽(&mut 槽, p, h);
            }
        }
        let 缺 = (0..读计数)
            .filter(|p| 槽.get(*p).map_or(true, |o| o.is_none()))
            .count();
        if 缺 > 0 {
            let _ = child.wait();
            return Err(format!("段内 NCC 结果缺失 {缺} 帧"));
        }
    }
    let t_ncc = t收尾.elapsed();
    let _ = child.wait();
    let t_wait = t收尾.elapsed();

    let 对齐 = if 段起点 == 0 {

        段落点 { 首帧: 0, 起点: 0, 相位: 0 }
    } else {
        let 锚 = 锚入
            .ok_or_else(|| "段需要锚但未提供".to_string())?
            .等待完成(std::time::Duration::from_secs(300))?;
        let 锚1缩 = 取缩略图(&锚.0);
        let 锚2缩 = 取缩略图(&锚.1);

        let Some((pos, mad, mad2)) = 寻找锚点对(&锚1缩, &锚2缩, &开头缩略) else {
            return Err("锚搜索失败：开头缓冲不足 2 帧".to_string());
        };
        if mad > 3.0 || mad2 > 3.0 {
            return Err(format!("锚匹配质量过低：MAD {mad:.2}/{mad2:.2}"));
        }
        let 起点 = pos + 1;
        if !(8..=64).contains(&起点) {
            return Err(format!("对齐位置 {起点} 超出合理范围 [8,64]"));
        }
        let 首帧 = 段起点 as i64 - 起点 as i64;

        let 相位 = ((3 - 首帧.rem_euclid(3)) % 3) as usize;
        段落点 { 首帧, 起点, 相位 }
    };
    let t_align = t收尾.elapsed();

    if std::env::var_os("ZT_SEGDIAG").is_some() {
        eprintln!(
            "[SEGDIAG] S={} 读计数={} 起点={} 相位={} 首帧={}",
            段起点, 读计数, 对齐.起点, 对齐.相位, 对齐.首帧
        );
        let 片: Vec<String> = (0..48usize)
            .filter(|i| *i < 相邻差.len())
            .map(|i| format!("{}:{:.6}/{:.6}", i, 相邻差[i], 周期差[i]))
            .collect();
        eprintln!("[SEGDIAG] S={} 邻/周[0..48]: {}", 段起点, 片.join(" "));
    }

    let (差v, 掩码v) = 重放状态机(
        读计数.saturating_sub(对齐.相位),
        对齐.相位,
        &相邻差,
        &周期差,
        跳,
    );
    let 起点局部 = 对齐.起点 as i64 - 对齐.相位 as i64;
    if 起点局部 < 0 {
        return Err(format!(
            "产出起点为负（起点={} 相位={}）",
            对齐.起点, 对齐.相位
        ));
    }
    let 起点局部 = 起点局部 as usize;
    if 起点局部 >= 差v.len() {
        return Err(format!(
            "产出起点越界（{起点局部} ≥ {}，读 {读计数} 帧）",
            差v.len()
        ));
    }
    let 实产 = 段长.min(差v.len() - 起点局部);
    if 实产 < 段长 && 下一段起点.is_some() {
        return Err(format!("段产出不足：{实产}/{段长}（非末段不允许截断）"));
    }

    let mut hud: Vec<HudState> = Vec::new();
    if 要hud {
        let mut h: Vec<HudState> = Vec::with_capacity(差v.len());
        let mut 上次 = HudState::default();
        for (i, m) in 掩码v.iter().enumerate() {
            let p = 对齐.相位 + i;
            if *m {
                let v = 槽[p].ok_or_else(|| format!("NCC 结果缺失 @{p}"))?;
                上次 = v;
                h.push(v);
            } else if 继承 {
                h.push(上次);
            } else {
                h.push(HudState::default());
            }
        }
        hud = h[起点局部..起点局部 + 实产].to_vec();
    }

    if let Some(通道) = 锚出 {
        let 下一起点 = 下一段起点.ok_or_else(|| "要求发锚但没有下一段".to_string())?;
        let i1 = (下一起点 as i64 - 1) - 对齐.首帧;
        let i2 = i1 - 1;
        let 取 = |下标: i64| -> Option<Vec<u8>> {
            末尾环
                .iter()
                .find(|(q, _)| *q as i64 == 下标)
                .map(|(_, v)| v.clone())
        };
        match (取(i1), 取(i2)) {
            (Some(a), Some(b)) => 通道.发布消息((a, b)),
            _ => {
                let 起 = 末尾环.front().map(|(q, _)| *q).unwrap_or(0);
                通道.发布失败(format!("锚帧不在保留区：需要 {i1}，保留自 {起}"));
                return Err(format!("锚帧 {i1} 不在末尾保留区"));
            }
        }
    }

    out.差 = 差v[起点局部..起点局部 + 实产].to_vec();
    out.掩码 = 掩码v[起点局部..起点局部 + 实产].to_vec();
    out.hud = hud;

    let 签起 = 对齐.起点 * 签名字节;
    let 签终 = 签起 + 实产 * 签名字节;
    if 签终 > 签名v.len() {
        return Err(format!("签名切片越界（{签终} > {}）", 签名v.len()));
    }
    out.签名 = 签名v[签起..签终].to_vec();
    out.对齐 = 对齐;
    out.读计数 = 读计数;
    out.读帧秒 = 读帧累计;
    out.本地秒 = 本地累计;
    out.收尾秒 = t收尾.elapsed().as_secs_f64();
    if 计时线 {
        let 首 = 首读秒.unwrap_or(0.0);
        let 读循环 = (读毕秒 - 首).max(0.0);

        let bench = 诊断线程
            .map(|t| t.join().unwrap_or_default())
            .unwrap_or_default()
            .lines()
            .find(|l| l.contains("bench:"))
            .map(|l| l.trim().to_string())
            .unwrap_or_else(|| "（无 bench 行）".to_string());
        eprintln!(
            "[时间线] 段S={} 启动(spawn→首帧) {:.3}s · 读循环 {:.2}s（{:.0} fps；读 {:.2}s / 本地 {:.2}s）· 收尾 {:.2}s · 共 {:.2}s · {} 帧\n           {}",
            段起点,
            首,
            读循环,
            读计数 as f64 / 读循环.max(1e-9),
            out.读帧秒,
            out.本地秒,
            out.收尾秒,
            t派出.elapsed().as_secs_f64(),
            读计数,
            bench
        );
        eprintln!(
            "[时间线] 收尾细分 S={} EOF回退 {:.3}s · NCC排空 {:.3}s · ffmpeg退出 {:.3}s · 对齐 {:.3}s · 重放切片 {:.3}s",
            段起点,
            t_eof.as_secs_f64(),
            (t_ncc - t_eof).as_secs_f64(),
            (t_wait - t_ncc).as_secs_f64(),
            (t_align - t_wait).as_secs_f64(),
            (out.收尾秒 - t_align.as_secs_f64()).max(0.0),
        );
    }
    Ok(())
}
