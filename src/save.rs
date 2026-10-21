//! 存档系统（2026-10-19 UI 大更新）—— `.MuiSave` 本体 + `索引.muiidx` 索引。
//!
//! # 布局（**平铺 + 索引，不按工作区建子目录** —— 用户 2026-10-19 定）
//!
//! ```text
//! 喵干活的依赖/存档/
//! ├── 索引.muiidx        每行：名|源|最后操作|工作区|帧数|删除
//! ├── 我的项目.MuiSave    本体（分析结果 + 处置）
//! └── 另一个.MuiSave
//! ```
//!
//! **为什么不按工作区建子目录**：文件名 = 项目名（用户定），平铺天然唯一；
//! 按工作区分子目录会让同名项目在不同工作区重名，用户分不清"哪个是我的"。
//! 工作区只是索引里的一个字段，分组显示在 UI 层做。**空工作区 = 主页**
//! （所有没有归属的存档都算主页 —— 用户定）。
//!
//! # 本体格式（UTF-8 文本，`键=值` 一行一条）
//!
//! 文本而不是二进制，是为了坏了能手改、diff 也能看。逐帧数据用紧凑编码：
//! * `状态` —— RLE（`0:120,1:22,…`），暂停段天然是长游程，压缩率极高；
//! * `差` / `hud` —— 量化成 u8 再 base64（体积约为原始 f32 的 1/6）。
//!
//! `签名`（144B/帧）**不存**：它只服务于类型判定，判定结果已经在 `段` 里了。

use std::path::{Path, PathBuf};

use crate::engine::classify::段类型;
use crate::engine::{Analysis, Segment};

/// 存档扩展名（用户定：`***.MuiSave`）
pub const 扩展名: &str = "MuiSave";
/// 索引文件名
pub const 索引文件名: &str = "索引.muiidx";
/// 当前格式版本（写入；读取时只做「能读就升级」的宽松解析）
const 版本: &str = "MuiSave 1";

/// 存档服务的类型化错误（展示层 `to_string()` 进日志；带路径上下文）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum 存档错误 {
    /// 项目名不合法（空、含分隔符等）——不落盘
    名称非法 { 原因: String },
    建目录 { 路径: String, 原因: String },
    读写 { 路径: String, 原因: String },
    /// 文件读到了，但版本头/结构不对（旧格式或损坏）
    格式 { 路径: String, 原因: String },
}

impl 存档错误 {
    fn 名称非法(原因: impl std::fmt::Display) -> Self {
        Self::名称非法 { 原因: 原因.to_string() }
    }

    fn 建目录(路径: &Path, 原因: impl std::fmt::Display) -> Self {
        Self::建目录 { 路径: 路径.display().to_string(), 原因: 原因.to_string() }
    }

    fn 读写(路径: &Path, 原因: impl std::fmt::Display) -> Self {
        Self::读写 { 路径: 路径.display().to_string(), 原因: 原因.to_string() }
    }

    fn 格式(路径: &Path, 原因: impl std::fmt::Display) -> Self {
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

/// 存档目录：`喵干活的依赖/存档/`
pub fn 存档目录() -> PathBuf {
    crate::paths::依赖目录().join("存档")
}

/// 现在（unix 秒）—— 索引里的「最后操作」用它
pub fn 生成时间戳() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

// ═══════════════════════════ 索引 ═══════════════════════════

/// 索引里的一条（开始页「最近使用」只读索引，不读存档本体）。
#[derive(Clone, Debug, Default)]
pub struct 索引条 {
    pub 名: String,
    /// 源视频绝对路径
    pub 源: String,
    /// 最后操作时间（unix 秒）
    pub 最后操作: u64,
    /// 工作区（空 = 主页）
    pub 工作区: String,
    pub 帧数: usize,
    pub 删除: usize,
}

/// 读索引。文件不存在 / 某行坏了都只是跳过 —— 索引是**加速手段**，
/// 丢了还能靠扫目录（目前没做）或重新分析，不该让开始页起不来。
pub fn 读索引() -> Vec<索引条> {
    let p = 存档目录().join(索引文件名);
    let Ok(文本) = std::fs::read_to_string(&p) else {
        return Vec::new();
    };
    let mut v = Vec::new();
    for 行 in 文本.lines() {
        let 行 = 行.trim();
        if 行.is_empty() || 行.starts_with('#') {
            continue;
        }
        计(行, &mut v);
    }
    v
}

fn 计(行: &str, 到: &mut Vec<索引条>) {
    let f: Vec<&str> = 行.split('|').collect();
    if f.len() < 6 {
        return;
    }
    到.push(索引条 {
        名: f[0].to_string(),
        源: f[1].to_string(),
        最后操作: f[2].parse().unwrap_or(0),
        工作区: f[3].to_string(),
        帧数: f[4].parse().unwrap_or(0),
        删除: f[5].parse().unwrap_or(0),
    });
}

/// 写索引（整表覆盖）。名字里带 `|` 会让格式裂开 —— 保存入口已过滤。
pub fn 写索引(v: &[索引条]) -> Result<(), 存档错误> {
    let 目录 = 存档目录();
    std::fs::create_dir_all(&目录).map_err(|e| 存档错误::建目录(&目录, e))?;
    let mut s = String::from("# 暂停喵 存档索引（名|源|最后操作|工作区|帧数|删除）\n");
    for e in v {
        s.push_str(&format!(
            "{}|{}|{}|{}|{}|{}\n",
            e.名, e.源, e.最后操作, e.工作区, e.帧数, e.删除
        ));
    }
    let 路径 = 目录.join(索引文件名);
    std::fs::write(&路径, s).map_err(|e| 存档错误::读写(&路径, e))
}

/// 登记（同名覆盖，其余保留）—— 存盘/翻处置后调用。
pub fn 登记(e: 索引条) -> Result<(), 存档错误> {
    let mut v = 读索引();
    match v.iter_mut().find(|x| x.名 == e.名) {
        Some(x) => *x = e,
        None => v.push(e),
    }
    v.sort_by(|a, b| b.最后操作.cmp(&a.最后操作));
    写索引(&v)
}

// ═══════════════════════════ 本体 ═══════════════════════════

/// 从存档读回来的东西（够重建 [`Analysis`] 让时间轴/导出正常工作）。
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
    pub hud: Vec<crate::engine::hud::HudState>,
}

/// 保存一次分析结果。返回落盘路径。
pub fn 存(名: &str, 工作区: &str, a: &Analysis) -> Result<PathBuf, 存档错误> {
    let 名 = 名.trim();
    if 名.is_empty() {
        return Err(存档错误::名称非法("项目名为空"));
    }
    if 名.contains(['|', '\\', '/', ':', '*', '?', '"', '<', '>', '\n', '\r']) {
        return Err(存档错误::名称非法(format!("含非法字符：{名}")));
    }
    let 目录 = 存档目录();
    std::fs::create_dir_all(&目录).map_err(|e| 存档错误::建目录(&目录, e))?;

    let mut s = String::new();
    s.push_str(版本);
    s.push('\n');
    s.push_str(&format!("名={名}\n"));
    s.push_str(&format!("源={}\n", a.source));
    s.push_str(&format!("最后操作={}\n", 生成时间戳()));
    s.push_str(&format!("工作区={工作区}\n"));
    s.push_str(&format!("帧率={:.4}\n", a.fps));
    s.push_str(&format!("帧数={}\n", a.frames));
    s.push_str(&format!("状态={}\n", 状态编码(&a.states)));
    s.push_str(&format!("段={}\n", 段编码(&a.segments)));
    s.push_str(&format!("差={}\n", b64编码(&量差(&a.diffs))));
    s.push_str(&format!("hud={}\n", b64编码(&量hud(&a.hud))));

    let 路径 = 目录.join(format!("{名}.{扩展名}"));
    std::fs::write(&路径, s).map_err(|e| 存档错误::读写(&路径, e))?;
    // 存档写成功才登记索引 —— 免得索引里出现读不到的条目
    let _ = 登记(索引条 {
        名: 名.to_string(),
        源: a.source.clone(),
        最后操作: 生成时间戳(),
        工作区: 工作区.to_string(),
        帧数: a.frames,
        删除: a.deleted_frames(),
    });
    Ok(路径)
}

/// 读存档本体。
pub fn 读(名: &str) -> Result<存档, 存档错误> {
    let p = 存档目录().join(format!("{名}.{扩展名}"));
    let 文本 = std::fs::read_to_string(&p).map_err(|e| 存档错误::读写(&p, e))?;
    解析(名, &文本, &p)
}

/// 把存档文本解析成结构（纯函数：不碰文件系统，便于单测）。
fn 解析(名: &str, 文本: &str, 路径: &Path) -> Result<存档, 存档错误> {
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

/// 存档 → [`Analysis`]（开始页点开项目时用）。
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
/// exe 里直接双击 `xxx.MuiSave` 也能用：`--open <存档>` 时转回源视频路径。
pub fn 是存档路径(p: &str) -> bool {
    Path::new(p)
        .extension()
        .map(|e| e.eq_ignore_ascii_case(扩展名))
        .unwrap_or(false)
}

// ── 状态 RLE：`0:120,1:22`（状态值只有 0..3，长游程极多）──

fn 状态编码(v: &[u8]) -> String {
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
        // 防御：坏档里一个离谱的数字能把内存吃光
        if n > 100_000_000 {
            continue;
        }
        v.extend(std::iter::repeat(k).take(n));
    }
    v
}

// ── 段：`start|end|类型码|头|尾|边界差;…` ──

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

fn 段编码(v: &[Segment]) -> String {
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

// ── 逐帧浮点 → u8（差：×4；hud：0..1 → 0..255）──

fn 量差(v: &[f32]) -> Vec<u8> {
    v.iter().map(|d| (d * 4.0).clamp(0.0, 255.0) as u8).collect()
}
fn 反量差(v: &[u8]) -> Vec<f32> {
    v.iter().map(|b| *b as f32 / 4.0).collect()
}
fn 量hud(v: &[crate::engine::hud::HudState]) -> Vec<u8> {
    let mut o = Vec::with_capacity(v.len() * 4);
    for h in v {
        for f in [h.btn_pause, h.btn_run, h.spd1, h.spd2] {
            o.push((f.clamp(0.0, 1.0) * 255.0) as u8);
        }
    }
    o
}
fn 反量hud(v: &[u8]) -> Vec<crate::engine::hud::HudState> {
    v.chunks_exact(4)
        .map(|c| crate::engine::hud::HudState {
            btn_pause: c[0] as f32 / 255.0,
            btn_run: c[1] as f32 / 255.0,
            spd1: c[2] as f32 / 255.0,
            spd2: c[3] as f32 / 255.0,
        })
        .collect()
}

// ── base64（手写：为这 200KB 拉一个 crate 不值得）──

const B64: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

fn b64编码(v: &[u8]) -> String {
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
    fn 读取不存在的存档_返回读写错误带路径() {
        let e = match 读("绝对不存在的存档名_单元测试") {
            Err(e) => e,
            Ok(_) => panic!("应失败"),
        };
        assert!(matches!(e, 存档错误::读写 { .. }), "{e:?}");
        assert!(e.to_string().contains(".MuiSave"), "{e}");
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
