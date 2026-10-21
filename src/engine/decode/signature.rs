//! 签名与响度：采样哈希/签名/相邻差、响度区间与音频响度（从 decode.rs 拆出）。

/// **v2 采样哈希（2026-10-17）**：对 400×375 的合并帧做「17 行均匀采样
/// （行 0, 23, 46, …, 368，每行 400B）」的 adler32。
///
/// 用途：把「导出侧的 `-ss` 快进流」与「分析口径的帧号」对齐（见
/// `export::快进锚定`）。**分析链与导出探测两侧使用同一函数**——哈希口径
/// 完全一致。
///
/// 为什么采样而不是全帧哈希：全帧 md5/adler32 对全片 ~88GB 帧数据太贵
/// （秒~十秒级）；17 行采样 = 6.8KB/帧、全片 ~193MB（~0.1s 量级），而
/// 导出侧的对位判据是「**连续 20 帧指纹全等**」——单帧采样到非采样区的
/// 差异会被其余帧兜住，判别强度足够。
///
/// （历史：2026-10-17 首版曾用「管道挂 showinfo 收集」——实锤 ffmpeg_mui
/// （min 构建）**没有 showinfo 滤镜**，而 mui 是分析链首选引擎——方案整体
/// 改为本函数，零滤镜依赖、全引擎通用。）
pub fn 采样哈希(帧: &[u8]) -> u32 {
    const MOD: u32 = 65521;
    let mut a: u32 = 1;
    let mut b: u32 = 0;
    let mut n: u32 = 0; // zlib 风格延迟取模计数（每 5552 字节取一次）
    let mut 行 = 0usize;
    while 行 < 375 {
        let 起 = 行 * 400;
        let 终 = 起 + 400;
        if 终 > 帧.len() {
            break;
        }
        for &x in &帧[起..终] {
            a += x as u32;
            b += a;
            n += 1;
            if n == 5552 {
                a %= MOD;
                b %= MOD;
                n = 0;
            }
        }
        行 += 23; // 0, 23, …, 368 → 共 17 行
    }
    ((b % MOD) << 16) | (a % MOD)
}

/// **微型签名（2026-10-19，暂停类型学）**：把 400×225 帧差图缩成 **16×9 灰度
/// 块均值**（每块 25×25 采 5×5=25 个点）——**144 字节/帧**，全片 28432 帧 ≈ 4MB。
///
/// 用途：分析结束后对「暂停段」做**跨帧对拍**（段前帧 vs 恢复帧），支撑
/// 「无效 = 前后冻结 / 跳跃 = 前后大变」判定（漏删率优化核心信号）。
/// 与 [`采样哈希`] 同哲学：读帧循环里顺带算（≈3600 次读/帧），不重解一遍。
///
/// ⚠️ 尺度提醒：签名域 MAD 与 160×90 灰度域**不同源**——阈值（冻结 ≤5 等）
///    需按实跑输出校准（三样本金标：2.31 / 8.20 / 2.89 / 3.36 @160×90）。
pub const 签名字节: usize = 16 * 9;

/// 把一帧（400×225 灰度，帧差图）的微型签名追加到 `out`。
pub fn 采样签名(帧: &[u8], out: &mut Vec<u8>) {
    for by in 0..9usize {
        for bx in 0..16usize {
            let mut s = 0u32;
            for yy in 0..5usize {
                let y = by * 25 + yy * 5;
                let 行 = y * 400 + bx * 25;
                s += 帧[行] as u32
                    + 帧[行 + 5] as u32
                    + 帧[行 + 10] as u32
                    + 帧[行 + 15] as u32
                    + 帧[行 + 20] as u32;
            }
            out.push((s / 25) as u8);
        }
    }
}

/// **相邻帧差（签名域）**：第 `i` 帧与其前一帧的签名 MAD（144 字节平均绝对差）。
///
/// 为什么单开一个：**跳帧分析时 `diffs` 里非采样帧是「继承值」**（省 64% 的代价），
/// 用它数「头尾冻长 / 段内活动」会被继承值污染 —— 实测 GUI 默认 skip=2 时
/// 通用-1 的分类分布整个跑偏（杂鱼 83 vs 逐帧的 21）。签名是**逐帧真值**，
/// 且已在读帧循环里免费采好，用它数才不受跳帧影响。
pub fn 签名相邻差(签名: &[u8], i: usize) -> Option<f32> {
    let bs = 签名字节;
    if i == 0 || 签名.len() < (i + 1) * bs {
        return None;
    }
    let a = &签名[(i - 1) * bs..i * bs];
    let b = &签名[i * bs..(i + 1) * bs];
    let mut acc = 0u32;
    for k in 0..bs {
        acc += (a[k] as i32 - b[k] as i32).unsigned_abs();
    }
    Some(acc as f32 / bs as f32)
}

/// 响度可视化的 dB 区间：**底 → 0（不画），顶 → 1（满格）**。
///
/// ⚠️ 2026-10-17 底从 −50 放宽到 **−65**——用户反馈「一些地方有声音但太小
/// 导致没有响度信息」；−65 dB 已属"安静但可闻"，再往下基本就是数字静音。
#[allow(non_upper_case_globals)]
pub const 响度底dB: f32 = -65.0;

#[allow(non_upper_case_globals)]
pub const 响度顶dB: f32 = -8.0;

/// **音频响度序列**（时间轴音频轨渲染用，2026-10-17）。
///
/// 用户报「音频序列没有响度，推测音频被丢弃」——此前只是预留空表，现在真算：
/// 把音频解成**单声道 8kHz s16**（`-vn -ac 1 -ar 8000` → WAV，数据量 ≈ 16KB/s，
/// 15 分钟片 ≈ 14MB，全片解码 1 秒级），再按**逐帧时间窗**算 RMS → 归一化 0..1：
/// `响度底dB → 0，响度顶dB → 1`（区间常量见上）。
///
/// 无音频流 / 解码失败 / 引擎不支持 → 空表（轨道只画底色，不报错）。
pub fn 音频响度(ffmpeg: &str, video: &str, fps: f32, 帧数: usize) -> Vec<f32> {
    use std::process::{Command, Stdio};
    if 帧数 == 0 {
        return Vec::new();
    }
    let mut child = match Command::new(ffmpeg)
        .args(["-hide_banner", "-loglevel", "error", "-nostdin"])
        .args(["-i", video, "-vn", "-ac", "1", "-ar", "8000"])
        .args(["-c:a", "pcm_s16le", "-f", "wav", "pipe:1"])
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
    {
        Ok(c) => c,
        Err(_) => return Vec::new(),
    };
    let mut 数据: Vec<u8> = Vec::new();
    if let Some(mut o) = child.stdout.take() {
        use std::io::Read;
        let _ = o.read_to_end(&mut 数据);
    }
    let _ = child.wait();
    if 数据.len() < 44 {
        return Vec::new();
    }
    // 解析 WAV：从 offset 12 起走 chunk（8 字节头 + 载荷，奇数长补 1），找 "data"
    let mut 起 = None;
    let mut i = 12usize;
    while i + 8 <= 数据.len() {
        let id = &数据[i..i + 4];
        let sz = u32::from_le_bytes([数据[i + 4], 数据[i + 5], 数据[i + 6], 数据[i + 7]])
            as usize;
        if id == b"data" {
            起 = Some(i + 8);
            break;
        }
        i += 8 + sz + (sz & 1);
    }
    let Some(起) = 起 else { return Vec::new() };
    let 样本: Vec<i16> = 数据[起..]
        .chunks_exact(2)
        .map(|c| i16::from_le_bytes([c[0], c[1]]))
        .collect();
    if 样本.is_empty() {
        return Vec::new();
    }
    let fps = if fps > 0.0 { fps } else { 30.0 };
    let 每帧样本 = 8000.0f64 / fps as f64;
    let mut 出 = Vec::with_capacity(帧数);
    for f in 0..帧数 {
        let a = (f as f64 * 每帧样本) as usize;
        let b = (((f + 1) as f64 * 每帧样本) as usize).min(样本.len());
        if a >= b {
            出.push(0.0);
            continue;
        }
        let mut 和 = 0.0f64;
        for s in &样本[a..b] {
            let v = *s as f64 / 32768.0;
            和 += v * v;
        }
        let rms = (和 / (b - a) as f64).sqrt();
        let db = 20.0 * (rms.max(1e-6)).log10();
        let 区间 = (响度顶dB - 响度底dB) as f64;
        let v = ((db - 响度底dB as f64) / 区间).clamp(0.0, 1.0) as f32;
        出.push(v);
    }
    出
}

/// 签名域纯函数测试（不跑 ffmpeg）。
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 签名相邻差_差分与边界() {
        assert_eq!(签名相邻差(&[], 0), None);
        // 两帧签名：全 0 / 全 10 → MAD = 10
        let mut 签 = vec![0u8; 签名字节 * 2];
        for b in &mut 签[签名字节..] {
            *b = 10;
        }
        assert_eq!(签名相邻差(&签, 1), Some(10.0));
        assert_eq!(签名相邻差(&签, 0), None, "第 0 帧没有前一帧");
        assert_eq!(签名相邻差(&签, 2), None, "越界返回 None");
    }

    #[test]
    fn 采样签名_全零帧输出固定长度全零() {
        let 帧 = vec![0u8; 400 * 225];
        let mut out = Vec::new();
        采样签名(&帧, &mut out);
        assert_eq!(out.len(), 签名字节);
        assert_eq!(out.len(), 16 * 9, "16×9 采样");
        assert!(out.iter().all(|&b| b == 0));
    }
}

