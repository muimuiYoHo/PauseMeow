//! 音频喵 设备播放和 WAV 解析

use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, TryRecvError};
use std::sync::Arc;
use std::time::{Duration, Instant};

const 采样率: u32 = 48000;
const 声道: u16 = 2;

pub struct 播音 {
    子: Child,
    首到: Arc<AtomicBool>,
    完毕: Arc<AtomicBool>,
    源: Option<流源>,
    流: Option<rodio::MixerDeviceSink>,
    播放器: Option<rodio::Player>,

    起刻: Instant,

    pub 起帧: usize,
}

impl 播音 {

    pub fn 起(ffmpeg: &str, video: &str, fps: f32, 起帧: usize) -> Result<Self, String> {
        let fps = if fps > 0.0 { fps } else { 30.0 };
        let 起秒 = 起帧 as f64 / fps as f64;
        let mut 子 = Command::new(ffmpeg)
            .args(["-hide_banner", "-loglevel", "error", "-nostdin"])
            .arg("-ss")
            .arg(format!("{:.3}", 起秒))
            .args(["-i", video, "-vn"])
            .args(["-ac", &声道.to_string(), "-ar", &采样率.to_string()])

            .args(["-c:a", "pcm_s16le", "-f", "wav", "pipe:1"])
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| format!("起 ffmpeg 失败: {e}"))?;
        let out = 子
            .stdout
            .take()
            .ok_or_else(|| "拿不到音频管道".to_string())?;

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
                                break;
                            }
                        }
                    }
                }
                let Some(起) = data起 else {

                    完毕.store(true, Ordering::SeqCst);
                    return;
                };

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

    pub fn 已起播(&self) -> bool {
        self.播放器.is_some()
    }

    pub fn 位置秒(&self) -> f64 {
        self.播放器
            .as_ref()
            .map(|p| p.get_pos().as_secs_f64())
            .unwrap_or(0.0)
    }

    pub fn 播完(&self) -> bool {
        self.播放器.as_ref().map(|p| p.empty()).unwrap_or(false)
    }
}

impl Drop for 播音 {
    fn drop(&mut self) {

        if let Some(p) = &self.播放器 {
            p.stop();
        }
        let _ = self.子.kill();
        let _ = self.子.wait();
    }
}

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
            return None;
        }
        i += 跳;
    }
    None
}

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

        std::num::NonZeroU16::new(声道).unwrap_or(std::num::NonZeroU16::MIN)
    }
    fn sample_rate(&self) -> rodio::SampleRate {

        std::num::NonZeroU32::new(采样率).unwrap_or(std::num::NonZeroU32::MIN)
    }
    fn total_duration(&self) -> Option<Duration> {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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

        assert_eq!(find_data(b"not a wav at all"), None);
        assert_eq!(find_data(b"RIFF\xFF\xFF\xFF\xFFWAVE"), None);
    }

    #[test]
    fn s16转f32_值域() {
        let v = s16转f32(&[0x00, 0x00, 0x00, 0x80, 0xFF, 0x7F]);
        assert_eq!(v.len(), 3);
        assert!(v[0].abs() < 1e-9);
        assert!((v[1] + 1.0).abs() < 1e-6);
        assert!((v[2] - 32767.0 / 32768.0).abs() < 1e-6);
    }
}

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

        assert_eq!(s16转f32(&[0, 0, 9]).len(), 1);
    }
}
