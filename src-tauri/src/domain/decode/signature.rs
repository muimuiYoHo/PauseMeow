//! 帧签名和响度喵

pub fn 采样哈希(帧: &[u8]) -> u32 {
    const MOD: u32 = 65521;
    let mut a: u32 = 1;
    let mut b: u32 = 0;
    let mut n: u32 = 0;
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
        行 += 23;
    }
    ((b % MOD) << 16) | (a % MOD)
}

pub const 签名字节: usize = 16 * 9;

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

#[allow(non_upper_case_globals)]
pub const 响度底dB: f32 = -65.0;

#[allow(non_upper_case_globals)]
pub const 响度顶dB: f32 = -8.0;

/// 只做 I/O：把整条音轨解成 8k 单声道 s16 样本。
///
/// 这步是响度链里的 0.28s 大头（实测），且与视频分析完全独立 —— 调用方应当
/// 在分析开始前丢进线程，等帧数确定后再用 `按帧响度` 算。
pub fn 音频样本(ffmpeg: &str, video: &str) -> Vec<i16> {
    use std::process::{Command, Stdio};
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
    数据[起..]
        .chunks_exact(2)
        .map(|c| i16::from_le_bytes([c[0], c[1]]))
        .collect()
}

/// 纯计算：样本按帧切窗算 RMS→dB→0..1（约 50ms，不值得并行）
pub fn 按帧响度(样本: &[i16], fps: f32, 帧数: usize) -> Vec<f32> {
    if 样本.is_empty() || 帧数 == 0 {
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

/// 串行版：解音频 + 算响度（现有调用点保持行为不变）
pub fn 音频响度(ffmpeg: &str, video: &str, fps: f32, 帧数: usize) -> Vec<f32> {
    if 帧数 == 0 {
        return Vec::new();
    }
    let 样本 = 音频样本(ffmpeg, video);
    if 样本.is_empty() {
        return Vec::new();
    }
    按帧响度(&样本, fps, 帧数)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 签名相邻差_差分与边界() {
        assert_eq!(签名相邻差(&[], 0), None);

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
