//! 段级扫描与锚点：缩略图锚点、重放状态机、scan_合并_段（从 decode.rs 拆出）。

use super::*;

/// 段的对齐结果（见各字段文档）。
#[derive(Clone, Copy, Debug, Default)]
pub struct 段落点 {
    /// 管道第 0 帧的全局帧号
    pub 首帧: i64,
    /// 段起点 S 在管道中的位置
    pub 起点: usize,
    /// 时钟相位（喂时钟的起始管道帧号）
    pub 相位: usize,
}

/// 段扫描的产出（产出区 = 全局 `[S, S+实产)`）。
#[derive(Default)]
pub struct 段扫描产物 {
    pub 差: Vec<f32>,
    pub 掩码: Vec<bool>,
    /// 产出区 HUD（`要hud=false` 时为空）
    pub hud: Vec<HudState>,
    /// 产出区微型签名（[`签名字节`] B/帧；与产出帧一一对应；10-19）
    pub 签名: Vec<u8>,
    pub 对齐: 段落点,
    pub 读计数: usize,
    /// 诊断：读帧累计秒（`read_exact` 阻塞 = 等解码 + 管道传输）
    pub 读帧秒: f64,
    /// 诊断：本地计算累计秒（拆帧 + 差分 + NCC 送池）
    pub 本地秒: f64,
    /// 诊断：段尾收尾秒（EOF 回退 + 收 NCC + 对齐 + 重放 + 切片 + 锚）
    pub 收尾秒: f64,
}

/// 段间锚通道：上游发布「全局 S−1 / S−2 的画面」，下游等待取用。
pub struct 锚通道 {
    pub(super) 槽: Mutex<Option<Result<(Vec<u8>, Vec<u8>), String>>>,
    pub(super) 变: Condvar,
}

/// 缩略图：400×225 裁到 220 行后按 10×10 块平均 → 22×40 = 880 维。
///
/// 为什么要缩略：`-ss` 的像素与顺序解码有 ±4 灰阶噪声（11 万像素级），
/// 精确哈希找不到唯一匹配；缩略图 + MAD 最近邻是稳健的（β 离线验证过）。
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

/// 在缓冲缩略图里为锚缩略图找最近邻（MAD）。返回 `(位置, MAD)`。
#[cfg_attr(not(test), allow(dead_code))] // 生产路径用 寻找锚点对；单测直接验它的单锚实现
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

/// **锚对联合搜索**（2026-10-17 修「锚双校验失败 → 段版回退」）。
///
/// 旧版：两个锚**各自** argmin，再检查「锚2 位置 = 锚1 位置 − 1」。静帧场景下
/// 相邻多帧内容几乎全同（MAD 全 0.00 并列），两个 argmin 会各自挑到**不同
/// 偏移**，双校验就误杀——动漫片段4 实测：锚1@21（对，seek 落点精确）、锚2 在
/// 18/19/20 三个 0.00 并列里「先到先得」挑了 18 → 白白回退单管道（+35s）。
///
/// 这里把「成对约束」放进搜索本身：给「锚1@j 且 锚2@j−1」**整对**打分取最小，
/// 并列时自动落到一致的偏移（实测该案例 j=21 得分 0.000 精确命中真位）。
/// 返回 `(j, 锚1 的 MAD, 锚2 的 MAD)`；`j` = 锚1（全局 S′−1）在缓冲里的位置；
/// 缓冲不足 2 帧返回 None。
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

/// **状态机重放**（数组版）——把在线帧差状态机的像素操作翻译成查表操作。
///
/// 输入按**管道下标**索引：
/// * `相邻差[p]` = `|帧[p] − 帧[p−1]|`（回补帧 + 首两帧特例用）
/// * `周期差[p]` = `|帧[p] − 帧[p−周期]|`（采样帧用；周期 = skip+1）
///
/// 重放从管道帧 `d` 起（时钟局部下标 0），与 [`scan_小`]/`scan_合并` 的
/// 在线逻辑**逐位一致**（见 `mod tests` 的等价性单测 + 端到端 cmp 验收）。
///
/// ⚠️ 任何逻辑改动必须**同时**同步在线版（两处是镜像）。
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
        // ── 采样判决（镜像 跳帧器::喂）──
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
            // 采样帧差：局部 0 = 首帧特例（基准 None → 0.0）；
            // 局部 1 = 与上一帧差（d1）；其余 = 与 P 帧前（上一个采样帧）差（dP）。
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
                        // 回补 = 帧[j] 与帧[j−1] 的相邻差。
                        // 在线版「环里找 j / j−1」在环容 = skip+2 内恒成功
                        // （待补最深 j−1 ≥ i−skip−1，环恰覆盖），故此处直接查表。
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

/// 段版合并链扫描：一段一个 ffmpeg，产出全局 `[S, S+实产)` 的帧差/掩码/HUD。
///
/// 见模块头「段版（多段合并链）」的设计。要点：
/// * 全程流式，只存 `d1/dP`（4B/帧）+ 开头 96 帧缩略 + 末尾 32 帧 p1；
/// * `锚入` 到手后缩略图 MAD 对齐（双校验），失败即 `Err`（调用方回退单管道）；
/// * 对齐后重放 + 切片；`锚出` 把「全局 S′−1 / S′−2」画面发布给下一段。
///
/// `解码参数前` = 放在 `-i` 之前的参数（`-threads`、非首段的 `-ss`）；
/// `取帧数` = `-frames:v`（放 `-i` 之后，见 [`spawn_段`]）。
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
    ncc档: crate::engine::hud::计算硬件,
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

    // ── 段内时间线（ZT_TIMELINE=1 时打印到 stderr；性能分析用）──
    // 段的一生 = 启动（spawn→首帧读完，含进程装载/seek/首批解码）
    //          + 读循环（读阻塞 ‖ 本地预计算）
    //          + 收尾（EOF 回退 + 收 NCC + 对齐 + 重放 + 切片 + 锚）
    let 计时线 = std::env::var_os("ZT_TIMELINE").is_some();
    let t派出 = Instant::now();
    let mut 首读秒: Option<f64> = None;

    let mut child = spawn_段(ffmpeg, video, vf, 解码参数前, 取帧数)?;
    let Some(stdout) = child.stdout.take() else {
        return Err("ffmpeg 没有给出标准输出".into());
    };
    // 诊断档：并发收段进程 stderr（info 日志 + bench 行），结束一起打出来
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
    // 微型签名（10-19）：逐读帧顺带收集；收尾按「起点 + k」切片（见收尾注释）
    let mut 签名v: Vec<u8> = Vec::with_capacity(取帧数 * 签名字节);
    let mut 读计数 = 0usize;
    let mut 槽: Vec<Option<HudState>> = Vec::new();

    // NCC 池（任务有界 = 背压；结果无界 = 防死锁；同 `scan_合并`）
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

    // ── 流式循环（scope 内：NCC workers 与读取并发）──
    let mut 读帧累计 = 0.0f64;
    let mut 本地累计 = 0.0f64;
    std::thread::scope(|s| {
        if 池化 {
            for _ in 0..池线程 {
                let (Some(rx池), Some(tx果池)) = (rx任务.as_ref(), tx果.as_ref()) else {
                    // 池化 = true 时上面一定建好了；真出现 None 就少一个 worker，不 panic。
                    continue;
                };
                let rx任务 = Arc::clone(rx池);
                let tx果 = tx果池.clone();
                s.spawn(move || {
                    let det = match Detector::载入检测器(ncc档) {
                        Ok(d) => d,
                        Err(e) => {
                            码::记日志(码::NCC工作池失败, format!("段内 NCC 池载入失败（该 worker 退出）：{e}"));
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
            // 诊断（ZT_SEGDIAG=1）：段 4 附近逐帧 hash（定位「Rust 读到的帧」与 CLI 的差异）
            if 段起点 > 20000 && p < 4 && std::env::var_os("ZT_SEGDIAG").is_some() {
                let h: u64 = buf.iter().fold(0u64, |a, &b| a.wrapping_mul(31).wrapping_add(b as u64));
                eprintln!("[FRAMEHASH] 段S={} idx={} hash={:016x} 首16B={:02x?}", 段起点, p, h, &buf[..16]);
            }
            let p1 = &buf[..PX];
            采样签名(p1, &mut 签名v); // 微型签名（10-19）：逐读帧收集

            // 相邻差[p] = |帧[p] − 帧[p−1]|；周期差[p] = |帧[p] − 帧[p−周期]|
            // （相位无关的预计算——重放阶段按对齐结果选用）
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
                // 段版进度（2026-10-17「前后抽搐」→ 同日二次修正「一半就走完 /
                // 帧率只显示 700+」）：本段只写**自己的槽**——值是「**本段已读
                // 帧数**」（局部计数）。总进度 = 各段之和 ÷ 总帧 = **真实总进度**；
                // 单段单调 ⇒ 求和单调（不抽搐、也不假性到顶）。
                // ⚠️ 此前用「各段取 min」：min 实际等于**段1 的绝对位置**——段1
                //    读满也只到总帧的 1/段数，进度条走到 ~1/4~1/2 就悬停、随后
                //    直接跳到完成；而状态栏「帧/s」= 进度增量×总帧 ⇒ 只显示单段
                //    速率（4 段时约真实总量的 1/4——用户实测显示 700+，真实 ~2.8k）。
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

    // ── 收尾计时：EOF 回退 + 收 NCC + 对齐 + 重放 + 切片 + 锚 ──
    let t收尾 = Instant::now();

    // ── EOF 残帧回退 ──
    //
    // seek 路径到 EOF 会多吐一个**与末帧完全相同的重复残帧**（failed/seg 时代
    // 的实证现象；单片无 seek 无此现象）。不丢它：① 末段产出会多 1 帧；
    // ② 残帧（相邻差 0）若落在采样点上，会把末尾本应悬空的窗错误结算成
    // 「冻结」——与单片不一致（实测末尾 3 行差异 + 冻结 2708 vs 2705）。
    //
    // 只在「EOF 截断」（实际读到的 < 请求的 `-frames:v`）时检查，且**只丢最后
    // 1 帧**：真视频的连续相同帧只可能被误丢最后一帧，方向是「漏分析」= 安全侧。
    // 丢帧后重放范围自动缩短，末尾悬空窗自然回到 255/false，与单片一致。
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

    // ── 收 NCC 结果（乱序 → 按帧号落槽）──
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

    // ── 对齐 ──
    let 对齐 = if 段起点 == 0 {
        // 首段从全局帧 0 起（无 -ss）——首帧=0、起点=0、相位=0 天然已知
        段落点 { 首帧: 0, 起点: 0, 相位: 0 }
    } else {
        let 锚 = 锚入
            .ok_or_else(|| "段需要锚但未提供".to_string())?
            .等待完成(std::time::Duration::from_secs(300))?;
        let 锚1缩 = 取缩略图(&锚.0);
        let 锚2缩 = 取缩略图(&锚.1);
        // 成对联合搜索（2026-10-17）——见 `找锚对` 文档：静帧并列时两个独立
        // argmin 会挑到不同偏移，旧「双校验」要相邻就误杀（动漫片段4 实测）。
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
        // 相位：让「管道第 相位 帧」扮演全局帧 0 的角色（≡0 mod 周期）——
        // 即 (首帧 + 相位) ≡ 0 (mod 3)，也即 相位 = (−首帧) mod 3。
        let 相位 = ((3 - 首帧.rem_euclid(3)) % 3) as usize;
        段落点 { 首帧, 起点, 相位 }
    };
    let t_align = t收尾.elapsed();

    // ── 诊断（ZT_SEGDIAG=1）：对齐参数 + 相邻/周期差关键区（stderr，绕过日志队列）──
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

    // ── 重放 + 切片 ──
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

    // ── HUD：全算槽 + 重放掩码 → 继承语义（与在线版逐位同构）──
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

    // ── 锚发布：把「全局 S′−1 / S′−2」的画面交给下一段 ──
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
    // 微型签名切片（10-19）：产出第 k 帧 ↔ 读帧「对齐.起点 + k」。
    // ⚠️ 别改成 `起点局部`（= 起点 − 相位）——实测会错位：s3 第二块的 cross 从
    //    2.08（与离线 160×90 真值 3.36 同量级）跳到 30.8，分类从「无效」变「杂鱼」。
    //    `差` 用 `起点局部` 是对的（读帧序列 → 产出帧序列），但签名按**绝对帧号**排，
    //    两者起点语义不同，不要「顺手统一」。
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
        // 段进程的 ffmpeg 自账（-benchmark；rtime 是 main 内的墙钟，不含进程装载）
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
