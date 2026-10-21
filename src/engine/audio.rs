//! 预览播放的音频输出 —— 「预览时也播放声音」（2026-10-17 用户要求）。
//!
//! 链路：`ffmpeg -ss <起> -i <视频> -vn -f f32le pipe:1` → 后台线程读管道 →
//! 有界通道（≈2.7s 预读）→ `rodio` 播放器。混音器会自动把我们的 48k/2ch
//! 对齐到设备实际采样率/声道，不用我们管设备差异。
//!
//! ## 为什么两段式（先备数据、后开设备）
//!
//! 播放器一旦 `append` 就立刻开始「消费」——如果这时 ffmpeg 还没吐出第一块
//! 数据，播放位置会先空转几百毫秒的**静音**，画面跟着音频时钟走就会整体偏后。
//! 所以：先拉 ffmpeg + 读管道线程，**等首块数据到了再开设备/append**
//! （[`播音::步进`] 每帧推一把）。播放位置从第一个真实采样算起 ——
//! 音画天然对齐，不需要任何补偿常数。
//!
//! ## 播放时钟
//!
//! 上层用 [`播音::位置秒`]（rodio 的播放位置）当主时钟推进播放头 ——
//! 音频卡了画面等它、音频播完画面也到头，不累积漂移。
//! 起播失败 / 视频没音轨 → 上层回退墙钟，绝不让预览卡死。

use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, TryRecvError};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// ffmpeg 音频出口口径（混音器自动再对齐到设备）
const 采样率: u32 = 48000;
const 声道: u16 = 2;

/// 一次「从某帧起播」的音频会话。
pub struct 播音 {
    子: Child,
    首到: Arc<AtomicBool>,
    完毕: Arc<AtomicBool>,
    源: Option<流源>,
    流: Option<rodio::MixerDeviceSink>,
    播放器: Option<rodio::Player>,
    /// 会话建立时刻 —— 首块迟迟不来时的兜底超时用
    起刻: Instant,
    /// 起播帧（回算播放头：`帧 = 起帧 + 位置秒 × fps`）
    pub 起帧: usize,
}

impl 播音 {
    /// 起一个从 `起帧`（= `起帧 / fps` 秒）开始的音频会话。
    ///
    /// **不阻塞**：只拉 ffmpeg + 读管道的线程；设备在首块数据到达后由
    /// [`Self::步进`] 打开（这样不会先播一段"假静音"把时钟带偏）。
    pub fn 起(ffmpeg: &str, video: &str, fps: f32, 起帧: usize) -> Result<Self, String> {
        let fps = if fps > 0.0 { fps } else { 30.0 };
        let 起秒 = 起帧 as f64 / fps as f64;
        let mut 子 = Command::new(ffmpeg)
            .args(["-hide_banner", "-loglevel", "error", "-nostdin"])
            .arg("-ss")
            .arg(format!("{:.3}", 起秒))
            .args(["-i", video, "-vn"])
            .args(["-ac", &声道.to_string(), "-ar", &采样率.to_string()])
            // ⚠️ 走 wav + pcm_s16le：ffmpeg_mui 是精简构建，**没有** `f32le`
            //    输出格式（实测 "Requested output format 'f32le' is not known"）；
            //    wav 头在喂料线程里跳过（见 `找 WAV data 区`）。
            .args(["-c:a", "pcm_s16le", "-f", "wav", "pipe:1"])
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| format!("起 ffmpeg 失败: {e}"))?;
        let out = 子
            .stdout
            .take()
            .ok_or_else(|| "拿不到音频管道".to_string())?;

        // 有界通道：兜住 ≈2.7s 音频（64KB/块 = 8192 采样；32 块 ≈ 8192×32/48000 ≈ 5.5s）。
        // 播放慢于解码时 send 阻塞 → 管道反压 → ffmpeg 也跟着等，内存不涨。
        let (tx, rx) = std::sync::mpsc::sync_channel::<Vec<f32>>(32);
        let 首到 = Arc::new(AtomicBool::new(false));
        let 完毕 = Arc::new(AtomicBool::new(false));
        {
            let 首到 = 首到.clone();
            let 完毕 = 完毕.clone();
            std::thread::spawn(move || {
                use std::io::Read;
                let mut r = std::io::BufReader::with_capacity(64 * 1024, out);
                let mut 缓 = vec![0u8; 16384];
                // ⚠️ WAV 头要跳过：流式输出的 wav 头是 44 字节（chunk 大小字段
                //    填 0xFFFFFFFF），但别硬编码 44 —— 按 chunk 走一遍，找到
                //    `data` 为止（一路读到 EOF 也找不到 = 不是 wav，整个丢弃）。
                let mut 头扫描: Vec<u8> = Vec::new();
                let mut data起: Option<usize> = None;
                while data起.is_none() {
                    match r.read(&mut 缓) {
                        Ok(0) | Err(_) => break,
                        Ok(n) => {
                            头扫描.extend_from_slice(&缓[..n]);
                            if let Some(p) = find_data(&头扫描) {
                                data起 = Some(p);
                            } else if 头扫描.len() > 4096 {
                                break; // 头都超过 4KB 了还不像 wav —— 放弃
                            }
                        }
                    }
                }
                let Some(起) = data起 else {
                    // 拿不到数据区：整个会话按"无数据"收场（上层会回退墙钟）
                    完毕.store(true, Ordering::SeqCst);
                    return;
                };
                // 头里可能已经夹带了一截音频数据 → 先出这部分，再继续流
                let 尾 = &头扫描[起..];
                if !尾.is_empty() {
                    let 块 = s16转f32(尾);
                    if !块.is_empty() {
                        首到.store(true, Ordering::SeqCst);
                        if tx.send(块).is_err() {
                            完毕.store(true, Ordering::SeqCst);
                            return;
                        }
                    }
                }
                // 字节尾数（不足 2 字节）跨块拼：s16 = 2 字节一采样
                let mut 残留: Vec<u8> = Vec::new();
                loop {
                    match r.read(&mut 缓) {
                        Ok(0) | Err(_) => break,
                        Ok(n) => {
                            let mut 窗: Vec<u8>;
                            let 数: &[u8] = if 残留.is_empty() {
                                &缓[..n]
                            } else {
                                窗 = std::mem::take(&mut 残留);
                                窗.extend_from_slice(&缓[..n]);
                                &窗
                            };
                            let m = 数.len() - (数.len() % 2);
                            if m > 0 {
                                let 块 = s16转f32(&数[..m]);
                                首到.store(true, Ordering::SeqCst);
                                if tx.send(块).is_err() {
                                    break;
                                }
                            }
                            if 数.len() % 2 == 1 {
                                残留 = vec![数[数.len() - 1]];
                            }
                        }
                    }
                }
                完毕.store(true, Ordering::SeqCst);
            });
        }
        Ok(Self {
            子,
            首到,
            完毕,
            源: Some(流源 { rx, 块: Vec::new(), 位: 0 }),
            流: None,
            播放器: None,
            起刻: Instant::now(),
            起帧,
        })
    }

    /// 每帧推一把：首块数据到了 → 开设备、append、开播；
    /// 明确失败（没数据 / 超时）→ `Err`（上层改墙钟）。
    pub fn 步进(&mut self) -> Result<(), String> {
        if self.播放器.is_some() {
            return Ok(());
        }
        if self.首到.load(Ordering::SeqCst) {
            let 流 = rodio::DeviceSinkBuilder::open_default_sink()
                .map_err(|e| format!("打开音频设备失败: {e}"))?;
            let 播 = rodio::Player::connect_new(流.mixer());
            播.append(self.源.take().ok_or_else(|| "音频源缺失".to_string())?);
            self.流 = Some(流);
            self.播放器 = Some(播);
            return Ok(());
        }
        if self.完毕.load(Ordering::SeqCst) {
            return Err("音频管道没有数据（无音轨或解码失败）".into());
        }
        if self.起刻.elapsed() > Duration::from_millis(2500) {
            return Err("音频缓冲超时".into());
        }
        Ok(())
    }

    /// 设备/播放器是否已经起来（`false` = 还在等首块数据，界面可显示"缓冲中"）
    pub fn 已起播(&self) -> bool {
        self.播放器.is_some()
    }

    /// 本会话已播了多少秒（rodio 播放位置；未起播 = 0）
    pub fn 位置秒(&self) -> f64 {
        self.播放器
            .as_ref()
            .map(|p| p.get_pos().as_secs_f64())
            .unwrap_or(0.0)
    }

    /// 这一路的音频播完了吗（源结束、队列清空）
    pub fn 播完(&self) -> bool {
        self.播放器.as_ref().map(|p| p.empty()).unwrap_or(false)
    }
}

impl Drop for 播音 {
    fn drop(&mut self) {
        // 顺序：停播放器 → 杀 ffmpeg（喂料线程随之退出）→ 设备流随字段 Drop
        if let Some(p) = &self.播放器 {
            p.stop();
        }
        let _ = self.子.kill();
        let _ = self.子.wait();
    }
}

/// 从通道拉 f32 采样、喂给 rodio 的流式源。
///
/// · 通道空（但喂料线程还活着）→ 喂 **0.0 静音**：绝不阻塞音频回调线程；
/// · 喂料线程退出且数据耗尽 → `None`：源正常结束（上层据此循环/收尾）。
/// 在字节流里按 chunk 走，找 WAV `data` 区的**数据起点**。
///
/// 结构：`RIFF(4) size(4) WAVE(4)` 之后是一串 `id(4) size(4) payload`；
/// 流式输出时 size 可能填 0xFFFFFFFF，但这不影响定位 —— 我们只需要
/// 走到 `data` 那个 chunk，数据就从它的 `size` 字段之后开始。
fn find_data(b: &[u8]) -> Option<usize> {
    if b.len() < 12 || &b[0..4] != b"RIFF" || &b[8..12] != b"WAVE" {
        return None;
    }
    let mut i = 12usize;
    while i + 8 <= b.len() {
        let id = &b[i..i + 4];
        let sz = u32::from_le_bytes([b[i + 4], b[i + 5], b[i + 6], b[i + 7]]) as usize;
        if id == b"data" {
            return Some(i + 8);
        }
        let 跳 = 8 + sz + (sz & 1);
        if 跳 == 8 || i + 跳 <= i {
            return None; // 尺寸字段是 0xFFFFFFFF（流式）且不是 data —— 没法走
        }
        i += 跳;
    }
    None
}

/// pcm_s16le 字节 → f32（÷32768）
fn s16转f32(b: &[u8]) -> Vec<f32> {
    b.chunks_exact(2)
        .map(|c| i16::from_le_bytes([c[0], c[1]]) as f32 / 32768.0)
        .collect()
}

struct 流源 {
    rx: Receiver<Vec<f32>>,
    块: Vec<f32>,
    位: usize,
}

impl Iterator for 流源 {
    type Item = f32;

    fn next(&mut self) -> Option<f32> {
        if self.位 >= self.块.len() {
            match self.rx.try_recv() {
                Ok(v) => {
                    self.块 = v;
                    self.位 = 0;
                }
                Err(TryRecvError::Empty) => return Some(0.0),
                Err(TryRecvError::Disconnected) => return None,
            }
        }
        let v = self.块[self.位];
        self.位 += 1;
        Some(v)
    }
}

impl rodio::Source for 流源 {
    fn current_span_len(&self) -> Option<usize> {
        None
    }
    fn channels(&self) -> rodio::ChannelCount {
        // 声道数理论上由解码器保证 ≥1；万一上游给 0，退回 1 而不是 panic。
        std::num::NonZeroU16::new(声道).unwrap_or(std::num::NonZeroU16::MIN)
    }
    fn sample_rate(&self) -> rodio::SampleRate {
        // 同上：0 采样率属上游异常，退回最小非零值，避免在音频回调里 panic。
        std::num::NonZeroU32::new(采样率).unwrap_or(std::num::NonZeroU32::MIN)
    }
    fn total_duration(&self) -> Option<Duration> {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 用 ffmpeg_mui **实测**的 wav 头字节：`RIFF(FF)  WAVE  fmt 16  LIST(ISFT…)
    /// data(FF)` —— data 从 **78** 字节开始（不是常识里的 44：中间多了个
    /// LIST/ISFT chunk，"按 chunk 走"就是为了这个）。
    #[test]
    fn wav头定位_实测字节() {
        let mut b: Vec<u8> = Vec::new();
        b.extend_from_slice(b"RIFF");
        b.extend_from_slice(&0xFFFF_FFFFu32.to_le_bytes());
        b.extend_from_slice(b"WAVE");
        b.extend_from_slice(b"fmt ");
        b.extend_from_slice(&16u32.to_le_bytes());
        b.extend_from_slice(&[0u8; 16]);
        b.extend_from_slice(b"LIST");
        b.extend_from_slice(&26u32.to_le_bytes());
        b.extend_from_slice(&[0u8; 26]);
        b.extend_from_slice(b"data");
        b.extend_from_slice(&0xFFFF_FFFFu32.to_le_bytes());
        b.extend_from_slice(&[0u8; 8]);
        assert_eq!(find_data(&b), Some(78));
        // 非 wav / 头不完整 → 认栽
        assert_eq!(find_data(b"not a wav at all"), None);
        assert_eq!(find_data(b"RIFF\xFF\xFF\xFF\xFFWAVE"), None);
    }

    #[test]
    fn s16转f32_值域() {
        let v = s16转f32(&[0x00, 0x00, 0x00, 0x80, 0xFF, 0x7F]);
        assert_eq!(v.len(), 3);
        assert!(v[0].abs() < 1e-9);
        assert!((v[1] + 1.0).abs() < 1e-6); // -32768 → -1.0
        assert!((v[2] - 32767.0 / 32768.0).abs() < 1e-6);
    }
}

/// WAV 解析与采样转换纯函数测试（不碰音频设备）。
#[cfg(test)]
mod 纯工具测试 {
    use super::*;

    #[test]
    fn find_data_找到data块偏移() {
        let mut w = Vec::new();
        w.extend_from_slice(b"RIFF");
        w.extend_from_slice(&0u32.to_le_bytes());
        w.extend_from_slice(b"WAVE");
        w.extend_from_slice(b"data");
        w.extend_from_slice(&0u32.to_le_bytes());
        assert_eq!(find_data(&w), Some(20));
    }

    #[test]
    fn find_data_非WAV与过短返回None() {
        assert_eq!(find_data(b"RIFX0000WAVEdata"), None);
        assert_eq!(find_data(b"RIFF"), None, "长度不足 12");
        // 只有 fmt 块、没有 data
        let mut w = Vec::new();
        w.extend_from_slice(b"RIFF");
        w.extend_from_slice(&0u32.to_le_bytes());
        w.extend_from_slice(b"WAVE");
        w.extend_from_slice(b"fmt ");
        w.extend_from_slice(&2u32.to_le_bytes());
        w.extend_from_slice(&[0u8, 0u8]);
        assert_eq!(find_data(&w), None);
    }

    #[test]
    fn s16转f32_映射范围() {
        let 样 = s16转f32(&[0, 0, 0xFF, 0x7F, 0x00, 0x80]);
        assert_eq!(样.len(), 3);
        assert!((样[0]).abs() < 1e-6);
        assert!((样[1] - 32767.0 / 32768.0).abs() < 1e-6);
        assert!((样[2] + 1.0).abs() < 1e-6);
        // 奇数长度：chunks_exact 忽略最后 1 字节
        assert_eq!(s16转f32(&[0, 0, 9]).len(), 1);
    }
}

