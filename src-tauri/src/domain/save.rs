//! 存档模型喵 MuiSave 的结构与纯编解码（原 save.rs 的模型部分）
//!
//! 文件读写服务在 application/save.rs；这里不放文件系统。

use std::path::Path;

use crate::domain::analysis::{Analysis, Segment};
use crate::domain::classify::段类型;

pub const 扩展名: &str = "MuiSave";

pub const 索引文件名: &str = "索引.muiidx";

pub(crate) const 版本: &str = "MuiSave 1";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum 存档错误 {

    名称非法 { 原因: String },
    建目录 { 路径: String, 原因: String },
    读写 { 路径: String, 原因: String },

    格式 { 路径: String, 原因: String },
}

impl 存档错误 {
    pub(crate) fn 名称非法(原因: impl std::fmt::Display) -> Self {
        Self::名称非法 { 原因: 原因.to_string() }
    }

    pub(crate) fn 建目录(路径: &Path, 原因: impl std::fmt::Display) -> Self {
        Self::建目录 { 路径: 路径.display().to_string(), 原因: 原因.to_string() }
    }

    pub(crate) fn 读写(路径: &Path, 原因: impl std::fmt::Display) -> Self {
        Self::读写 { 路径: 路径.display().to_string(), 原因: 原因.to_string() }
    }

    pub(crate) fn 格式(路径: &Path, 原因: impl std::fmt::Display) -> Self {
        Self::格式 { 路径: 路径.display().to_string(), 原因: 原因.to_string() }
    }
}

impl std::fmt::Display for 存档错误 {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::名称非法 { 原因 } => write!(f, "项目名不合法：{原因}"),
            Self::建目录 { 路径, 原因 } => write!(f, "建存档目录失败（{路径}）：{原因}"),
            Self::读写 { 路径, 原因 } => write!(f, "读写存档失败（{路径}）：{原因}"),
            Self::格式 { 路径, 原因 } => write!(f, "存档格式不对（{路径}）：{原因}"),
        }
    }
}

impl std::error::Error for 存档错误 {}

pub fn 生成时间戳() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

#[derive(Clone, Debug, Default)]
pub struct 索引条 {
    pub 名: String,

    pub 源: String,

    pub 最后操作: u64,

    pub 工作区: String,
    pub 帧数: usize,
    pub 删除: usize,
}

#[derive(Clone, Default)]
pub struct 存档 {
    pub 名: String,
    pub 源: String,
    pub 最后操作: u64,
    pub 工作区: String,
    pub 帧率: f32,
    pub 帧数: usize,
    pub 状态: Vec<u8>,
    pub 段: Vec<Segment>,
    pub 差: Vec<f32>,
    pub hud: Vec<crate::domain::hud::HudState>,
}

pub(crate) fn 解析(名: &str, 文本: &str, 路径: &Path) -> Result<存档, 存档错误> {
    let mut 行们 = 文本.lines();
    if 行们.next() != Some(版本) {
        return Err(存档错误::格式(路径, format!("版本头不是「{版本}」")));
    }
    let mut 出 = 存档 {
        名: 名.to_string(),
        ..Default::default()
    };
    for 行 in 行们 {
        let Some((k, v)) = 行.split_once('=') else {
            continue;
        };
        match k {
            "名" => 出.名 = v.to_string(),
            "源" => 出.源 = v.to_string(),
            "最后操作" => 出.最后操作 = v.parse().unwrap_or(0),
            "工作区" => 出.工作区 = v.to_string(),
            "帧率" => 出.帧率 = v.parse().unwrap_or(30.0),
            "帧数" => 出.帧数 = v.parse().unwrap_or(0),
            "状态" => 出.状态 = 状态解码(v),
            "段" => 出.段 = 段解码(v),
            "差" => 出.差 = 反量差(&b64解码(v)),
            "hud" => 出.hud = 反量hud(&b64解码(v)),
            _ => {}
        }
    }
    if 出.帧数 == 0 {
        出.帧数 = 出.状态.len();
    }
    Ok(出)
}

pub fn 转分析(s: &存档) -> Analysis {
    let scores: Vec<f32> = s.hud.iter().map(|h| h.btn_pause).collect();
    Analysis {
        frames: s.帧数,
        fps: if s.帧率 > 0.0 { s.帧率 } else { 30.0 },
        scores,
        diffs: s.差.clone(),
        hud: s.hud.clone(),
        states: s.状态.clone(),
        segments: s.段.clone(),
        签名: Vec::new(),
        source: s.源.clone(),
        elapsed_ms: 0.0,
        used_hud: !s.hud.is_empty(),
        实算: s.帧数,
        响度: Vec::new(),
    }
}

pub fn 是存档路径(p: &str) -> bool {
    Path::new(p)
        .extension()
        .map(|e| e.eq_ignore_ascii_case(扩展名))
        .unwrap_or(false)
}

pub(crate) fn 状态编码(v: &[u8]) -> String {
    let mut s = String::new();
    let mut i = 0;
    while i < v.len() {
        let k = v[i];
        let mut j = i + 1;
        while j < v.len() && v[j] == k {
            j += 1;
        }
        if !s.is_empty() {
            s.push(',');
        }
        s.push_str(&format!("{k}:{}", j - i));
        i = j;
    }
    s
}

fn 状态解码(s: &str) -> Vec<u8> {
    let mut v = Vec::new();
    for 段 in s.split(',') {
        let Some((k, n)) = 段.split_once(':') else {
            continue;
        };
        let (Ok(k), Ok(n)) = (k.parse::<u8>(), n.parse::<usize>()) else {
            continue;
        };

        if n > 100_000_000 {
            continue;
        }
        v.extend(std::iter::repeat(k).take(n));
    }
    v
}

fn 类型码(t: 段类型) -> u8 {
    match t {
        段类型::无效 => 0,
        段类型::跳跃 => 1,
        段类型::行为 => 2,
        段类型::杂鱼 => 3,
        段类型::无效外壳 => 4,
        段类型::行为核心 => 5,
        段类型::跳跃核心 => 6,
    }
}

fn 反类型码(c: u8) -> 段类型 {
    match c {
        0 => 段类型::无效,
        1 => 段类型::跳跃,
        2 => 段类型::行为,
        3 => 段类型::杂鱼,
        4 => 段类型::无效外壳,
        5 => 段类型::行为核心,
        _ => 段类型::跳跃核心,
    }
}

pub(crate) fn 段编码(v: &[Segment]) -> String {
    v.iter()
        .enumerate()
        .map(|(i, s)| {
            format!(
                "{}{}|{}|{}|{}|{}|{}",
                if i == 0 { "" } else { ";" },
                s.start,
                s.end,
                类型码(s.类型),
                s.keep_head,
                s.keep_tail,
                s.boundary_diff.round() as i32
            )
        })
        .collect()
}

fn 段解码(s: &str) -> Vec<Segment> {
    let mut v = Vec::new();
    for 片 in s.split(';') {
        let f: Vec<&str> = 片.split('|').collect();
        if f.len() < 6 {
            continue;
        }
        let (Ok(start), Ok(end)) = (f[0].parse(), f[1].parse()) else {
            continue;
        };
        v.push(Segment {
            index: v.len(),
            start,
            end,
            boundary_diff: f[5].parse::<f32>().unwrap_or(0.0),
            gradient: false,
            keep_head: f[3].parse().unwrap_or(0),
            keep_tail: f[4].parse().unwrap_or(0),
            类型: 反类型码(f[2].parse().unwrap_or(0)),
        });
    }
    v
}

pub(crate) fn 量差(v: &[f32]) -> Vec<u8> {
    v.iter().map(|d| (d * 4.0).clamp(0.0, 255.0) as u8).collect()
}
fn 反量差(v: &[u8]) -> Vec<f32> {
    v.iter().map(|b| *b as f32 / 4.0).collect()
}
pub(crate) fn 量hud(v: &[crate::domain::hud::HudState]) -> Vec<u8> {
    let mut o = Vec::with_capacity(v.len() * 4);
    for h in v {
        for f in [h.btn_pause, h.btn_run, h.spd1, h.spd2] {
            o.push((f.clamp(0.0, 1.0) * 255.0) as u8);
        }
    }
    o
}
fn 反量hud(v: &[u8]) -> Vec<crate::domain::hud::HudState> {
    v.chunks_exact(4)
        .map(|c| crate::domain::hud::HudState {
            btn_pause: c[0] as f32 / 255.0,
            btn_run: c[1] as f32 / 255.0,
            spd1: c[2] as f32 / 255.0,
            spd2: c[3] as f32 / 255.0,
        })
        .collect()
}

const B64: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

pub(crate) fn b64编码(v: &[u8]) -> String {
    let mut s = String::with_capacity(v.len().div_ceil(3) * 4);
    for c in v.chunks(3) {
        let b = [c[0], *c.get(1).unwrap_or(&0), *c.get(2).unwrap_or(&0)];
        let n = ((b[0] as u32) << 16) | ((b[1] as u32) << 8) | b[2] as u32;
        s.push(B64[(n >> 18) as usize & 63] as char);
        s.push(B64[(n >> 12) as usize & 63] as char);
        s.push(if c.len() > 1 {
            B64[(n >> 6) as usize & 63] as char
        } else {
            '='
        });
        s.push(if c.len() > 2 {
            B64[n as usize & 63] as char
        } else {
            '='
        });
    }
    s
}

fn b64解码(s: &str) -> Vec<u8> {
    let mut 表 = [255u8; 256];
    for (i, c) in B64.iter().enumerate() {
        表[*c as usize] = i as u8;
    }
    let mut 出 = Vec::with_capacity(s.len() / 4 * 3);
    let mut 缓 = 0u32;
    let mut 位 = 0u32;
    for c in s.bytes() {
        let v = 表[c as usize];
        if v == 255 {
            continue;
        }
        缓 = (缓 << 6) | v as u32;
        位 += 6;
        if 位 >= 8 {
            位 -= 8;
            出.push((缓 >> 位) as u8);
        }
    }
    出
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rle_往返() {
        let v = vec![0u8, 0, 0, 1, 1, 2, 0];
        assert_eq!(状态解码(&状态编码(&v)), v);
    }

    #[test]
    fn base64_往返() {
        for n in 0..10usize {
            let v: Vec<u8> = (0..n as u8).map(|x| x.wrapping_mul(37)).collect();
            assert_eq!(b64解码(&b64编码(&v)), v, "长度 {n}");
        }
    }

    #[test]
    fn 段编码往返() {
        let v = vec![
            Segment {
                index: 0,
                start: 10,
                end: 22,
                类型: 段类型::无效,
                keep_head: 0,
                keep_tail: 0,
                boundary_diff: 33.4,
                gradient: false,
            },
            Segment {
                index: 1,
                start: 100,
                end: 160,
                类型: 段类型::杂鱼,
                keep_head: 4,
                keep_tail: 4,
                boundary_diff: 12.0,
                gradient: false,
            },
        ];
        let r = 段解码(&段编码(&v));
        assert_eq!(r.len(), 2);
        assert_eq!((r[0].start, r[0].end), (10, 22));
        assert!(matches!(r[0].类型, 段类型::无效));
        assert!(matches!(r[1].类型, 段类型::杂鱼));
        assert_eq!((r[1].keep_head, r[1].keep_tail), (4, 4));
    }

    #[test]
    fn 量化往返误差可接受() {
        let d = vec![0.0f32, 0.25, 1.5, 12.75];
        let r = 反量差(&量差(&d));
        for (a, b) in d.iter().zip(r.iter()) {
            assert!((a - b).abs() < 0.2, "{a} vs {b}");
        }
    }
    #[test]
    fn 解析_版本头不对_返回格式错误() {
        let e = match 解析("x", "这不是存档\n名=a\n", Path::new("C:/tmp/x.MuiSave")) {
            Err(e) => e,
            Ok(_) => panic!("应格式错误"),
        };
        assert!(matches!(e, 存档错误::格式 { .. }), "{e:?}");
        assert!(e.to_string().contains("版本头"), "{e}");
    }

    #[test]
    fn 解析_缺帧数_用状态条数回填() {
        let 文本 = format!("{版本}\n名=a\n状态=0:3\n");
        let s = 解析("a", &文本, Path::new("x")).expect("解析");
        assert_eq!(s.帧数, 3, "状态 RLE 0:3 应回填 3 帧");
    }

    #[test]
    fn 是存档路径_扩展名大小写不敏感() {
        assert!(是存档路径("a.MuiSave"));
        assert!(是存档路径("a.MUISAVE"));
        assert!(!是存档路径("a.mp4"));
        assert!(!是存档路径("没有扩展名"));
    }

    #[test]
    fn 转分析_帧率0回落30() {
        let mut s = 存档::default();
        s.帧率 = 0.0;
        let a = 转分析(&s);
        assert_eq!(a.fps, 30.0);
    }
}
