//! HUD 状态识别 —— 判据的第 ② ③ 层。
//!
//! ## 为什么用「定点 NCC」而不是全图模板匹配
//!
//! 游戏 HUD 的位置是**绝对固定**的（实测 57326 帧命中位置 100% 不变），所以只要在
//! 已知锚点附近做 ±4px 微搜索即可 —— 比全图搜索快三个数量级，且天然免疫背景误匹配。
//!
//! ## 为什么要分区域（关键！）
//!
//! 右上角有**两个形状完全相同**的 ▶ 三角：
//!   · 倍速按钮里的小箭头（1× 时显示）  —— 在 (1626, 81)
//!   · 暂停大按钮（暂停时显示）          —— 在 (1761, 37)，尺寸是它的 1.9 倍
//! 只看形状无法区分，**必须靠位置**。用户提供的 `暂停.png` 实际裁自前者，
//! 所以要 ×1.9 才是后者 —— 这是实测标定值，不是猜的。
//!
//! ## 判定语义（来自用户提供的领域规则，已在全片实证）
//!
//! 暂停状态下玩家仍然可以操作，所以：
//!   · 倍速图标**在** → 没有在操作 → 纯暂停 → 可剪
//!   · 倍速图标**不在** → 正在操作中 → 不可剪

use std::cell::RefCell;

/// HUD 裁剪窗口（1080p 原生坐标）：一次解码覆盖两个功能区
pub const HUD_CROP: [usize; 4] = [1560, 0, 360, 150];

/// 逐帧 HUD 状态：四路匹配分（0..1）
#[derive(Clone, Copy, Default, Debug)]
pub struct HudState {
    /// 大按钮 = ▶（暂停态）
    pub btn_pause: f32,
    /// 大按钮 = ‖（运行态）
    pub btn_run: f32,
    /// 倍速按钮 = 1×
    pub spd1: f32,
    /// 倍速按钮 = 2×
    pub spd2: f32,
}

impl HudState {
    pub fn paused(&self, t: f32) -> bool {
        self.btn_pause >= t
    }
    pub fn running(&self, t: f32) -> bool {
        self.btn_run >= t
    }
    /// 倍速图标是否存在（1× 或 2× 任一命中）
    pub fn has_speed(&self, t: f32) -> bool {
        self.spd1.max(self.spd2) >= t
    }
    pub fn speed_name(&self, t: f32) -> &'static str {
        use crate::ui_text as T;
        if self.spd1 >= t && self.spd1 >= self.spd2 {
            T::HUD_倍速1
        } else if self.spd2 >= t {
            T::HUD_倍速2
        } else {
            T::HUD_倍速无
        }
    }
    /// 一句话状态描述（给 UI / 悬停提示用）
    pub fn describe(&self, t: f32) -> &'static str {
        use crate::ui_text as T;
        if self.paused(t) && self.has_speed(t) {
            T::HUD_暂停未操作
        } else if self.paused(t) {
            T::HUD_暂停操作中
        } else if self.running(t) {
            T::HUD_运行中
        } else {
            T::HUD_非战斗
        }
    }
}

// ── 模板 ──────────────────────────────────────────────────
struct Tpl {
    w: usize,
    h: usize,
    d: Vec<f32>,
    mean: f32,
    norm: f32,
}

impl Tpl {
    fn new(gray: Vec<f32>, w: usize, h: usize) -> Self {
        let n = (w * h) as f32;
        let mean = gray.iter().sum::<f32>() / n;
        let norm = gray
            .iter()
            .map(|v| (v - mean) * (v - mean))
            .sum::<f32>()
            .sqrt()
            .max(1e-6);
        Self { w, h, d: gray, mean, norm }
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Slot {
    BtnPause,
    BtnRun,
    Spd1,
    Spd2,
}

struct Probe {
    tpl: Tpl,
    /// 锚点（HUD 裁剪窗口内的局部坐标）
    ax: usize,
    ay: usize,
    /// 微搜索半径
    r: i32,
    slot: Slot,
}

pub struct Detector {
    probes: Vec<Probe>,
    /// 复用缓冲，避免每帧重新分配
    buf: RefCell<Vec<f32>>,
}

// ── 模板素材（内嵌，免外置文件）────────────────────────────
const PNG_PAUSE: &[u8] = include_bytes!("../../assets/暂停.png");
const PNG_RESUME: &[u8] = include_bytes!("../../assets/继续.png");
const PNG_SPD2: &[u8] = include_bytes!("../../assets/2倍.png");
const PNG_SPD1: &[u8] = include_bytes!("../../assets/1倍.png");

/// 锚点与尺度 —— 全部来自全片实测标定，改动前先看 `docs/P0-判据验证报告.md`
const A_BTN_PAUSE: (usize, usize) = (201, 37); // 1761-1560, 37
const A_BTN_RUN: (usize, usize) = (220, 54); // 1780-1560, 54
const A_SPD1: (usize, usize) = (49, 40);
const A_SPD2: (usize, usize) = (45, 39);
const SCALE_PAUSE: f32 = 1.9; // ⚠️ 用户素材是缩小版，实测 ×1.9 才对齐暂停大按钮
const SEARCH_R: i32 = 4;

impl Detector {
    pub fn load() -> Result<Self, String> {
        let (pw, ph, pg) = decode_png_gray(PNG_PAUSE)?;
        let (rw, rh, rg) = decode_png_gray(PNG_RESUME)?;
        let (s1w, s1h, s1g) = decode_png_gray(PNG_SPD1)?;
        let (s2w, s2h, s2g) = decode_png_gray(PNG_SPD2)?;

        let pause = Tpl::new(resize_bilinear(&pg, pw, ph, SCALE_PAUSE), 
                             (pw as f32 * SCALE_PAUSE).round() as usize,
                             (ph as f32 * SCALE_PAUSE).round() as usize);

        Ok(Self {
            probes: vec![
                Probe { tpl: pause, ax: A_BTN_PAUSE.0, ay: A_BTN_PAUSE.1, r: SEARCH_R, slot: Slot::BtnPause },
                Probe { tpl: Tpl::new(rg, rw, rh), ax: A_BTN_RUN.0, ay: A_BTN_RUN.1, r: SEARCH_R, slot: Slot::BtnRun },
                Probe { tpl: Tpl::new(s1g, s1w, s1h), ax: A_SPD1.0, ay: A_SPD1.1, r: SEARCH_R, slot: Slot::Spd1 },
                Probe { tpl: Tpl::new(s2g, s2w, s2h), ax: A_SPD2.0, ay: A_SPD2.1, r: SEARCH_R, slot: Slot::Spd2 },
            ],
            buf: RefCell::new(Vec::new()),
        })
    }

    /// 模板尺寸摘要（启动日志用）
    pub fn describe_templates(&self) -> String {
        self.probes
            .iter()
            .map(|p| {
                let n = match p.slot {
                    Slot::BtnPause => crate::ui_text::模板名_暂停,
                    Slot::BtnRun => crate::ui_text::模板名_继续,
                    Slot::Spd1 => crate::ui_text::模板名_1倍,
                    Slot::Spd2 => crate::ui_text::模板名_2倍,
                };
                format!("{} {}×{}@({},{})", n, p.tpl.w, p.tpl.h, p.ax, p.ay)
            })
            .collect::<Vec<_>>()
            .join(" | ")
    }

    /// 对一帧 HUD 裁剪图（iw×ih 灰度）做四路定点识别
    pub fn detect(&self, img: &[u8], iw: usize, ih: usize) -> HudState {
        let mut buf = self.buf.borrow_mut();
        buf.clear();
        buf.extend(img.iter().map(|&v| v as f32));
        let f = &buf[..];

        let mut out = HudState::default();
        for p in &self.probes {
            let v = best_ncc(f, iw, ih, p);
            match p.slot {
                Slot::BtnPause => out.btn_pause = v,
                Slot::BtnRun => out.btn_run = v,
                Slot::Spd1 => out.spd1 = v,
                Slot::Spd2 => out.spd2 = v,
            }
        }
        out
    }
}

/// 在锚点 ±r 范围内取最大 NCC
fn best_ncc(img: &[f32], iw: usize, ih: usize, p: &Probe) -> f32 {
    let mut best = -1.0f32;
    for dy in -p.r..=p.r {
        for dx in -p.r..=p.r {
            let v = ncc(img, iw, ih, &p.tpl, p.ax as i32 + dx, p.ay as i32 + dy);
            if v > best {
                best = v;
            }
        }
    }
    best.max(0.0)
}

/// 单点归一化互相关
#[inline]
fn ncc(img: &[f32], iw: usize, ih: usize, t: &Tpl, x: i32, y: i32) -> f32 {
    if x < 0 || y < 0 {
        return 0.0;
    }
    let (x, y) = (x as usize, y as usize);
    if x + t.w > iw || y + t.h > ih {
        return 0.0;
    }
    let mut s = 0f32; // Σ I
    let mut s2 = 0f32; // Σ I²
    let mut cross = 0f32; // Σ I·T
    for yy in 0..t.h {
        let row = (y + yy) * iw + x;
        let trow = yy * t.w;
        for xx in 0..t.w {
            let v = img[row + xx];
            s += v;
            s2 += v * v;
            cross += v * t.d[trow + xx];
        }
    }
    // NCC = [ΣIT − ΣI·T̄] / [ sqrt(ΣI² − ΣI·Ī) · ‖T−T̄‖ ]
    //       分子 = cross − s1·T̄  ← 注意不是 Σ(v−T̄)·T（那会变成 cross − n·T̄²，是错的）
    let n = (t.w * t.h) as f32;
    let num = cross - s * t.mean;
    let mi = s / n;
    let var = (s2 - s * mi).max(0.0);
    let den = t.norm * var.sqrt();
    if den > 1e-6 {
        (num / den).clamp(-1.0, 1.0)
    } else {
        0.0
    }
}

// ── PNG 解码 ──────────────────────────────────────────────
fn decode_png_gray(bytes: &[u8]) -> Result<(usize, usize, Vec<f32>), String> {
    let mut dec = png::Decoder::new(std::io::Cursor::new(bytes));
    dec.set_transformations(png::Transformations::normalize_to_color8());
    let mut rdr = dec.read_info().map_err(|e| e.to_string())?;
    // palette 挂在 Reader 的 info 上（OutputInfo 没有这个字段），先摘出来再读帧
    let pal: Option<Vec<u8>> = rdr.info().palette.as_ref().map(|p| p.to_vec());
    let mut raw = vec![0u8; rdr.output_buffer_size()];
    let info = rdr.next_frame(&mut raw).map_err(|e| e.to_string())?;
    let (w, h) = (info.width as usize, info.height as usize);
    let n = w * h;
    let g: Vec<f32> = match info.color_type {
        png::ColorType::Grayscale => raw[..n].iter().map(|&v| v as f32).collect(),
        png::ColorType::GrayscaleAlpha => (0..n).map(|i| raw[i * 2] as f32).collect(),
        png::ColorType::Rgb => (0..n)
            .map(|i| {
                0.299 * raw[i * 3] as f32 + 0.587 * raw[i * 3 + 1] as f32 + 0.114 * raw[i * 3 + 2] as f32
            })
            .collect(),
        png::ColorType::Rgba => (0..n)
            .map(|i| {
                0.299 * raw[i * 4] as f32 + 0.587 * raw[i * 4 + 1] as f32 + 0.114 * raw[i * 4 + 2] as f32
            })
            .collect(),
        png::ColorType::Indexed => {
            let pal = pal.ok_or("索引色但无调色板")?;
            (0..n)
                .map(|i| {
                    let idx = raw[i] as usize * 3;
                    if idx + 2 < pal.len() {
                        0.299 * pal[idx] as f32 + 0.587 * pal[idx + 1] as f32 + 0.114 * pal[idx + 2] as f32
                    } else {
                        0.0
                    }
                })
                .collect()
        }
    };
    Ok((w, h, g))
}

// ── 双线性缩放（模板 ×1.9 用）──────────────────────────────
fn resize_bilinear(src: &[f32], w: usize, h: usize, scale: f32) -> Vec<f32> {
    let nw = ((w as f32) * scale).round().max(2.0) as usize;
    let nh = ((h as f32) * scale).round().max(2.0) as usize;
    let mut out = vec![0f32; nw * nh];
    for y in 0..nh {
        let sy = ((y as f32 + 0.5) / scale - 0.5).max(0.0);
        let y0 = sy.floor() as usize;
        let y1 = (y0 + 1).min(h - 1);
        let fy = sy - y0 as f32;
        for x in 0..nw {
            let sx = ((x as f32 + 0.5) / scale - 0.5).max(0.0);
            let x0 = sx.floor() as usize;
            let x1 = (x0 + 1).min(w - 1);
            let fx = sx - x0 as f32;
            let p00 = src[y0 * w + x0];
            let p10 = src[y0 * w + x1];
            let p01 = src[y1 * w + x0];
            let p11 = src[y1 * w + x1];
            out[y * nw + x] = p00 * (1.0 - fx) * (1.0 - fy)
                + p10 * fx * (1.0 - fy)
                + p01 * (1.0 - fx) * fy
                + p11 * fx * fy;
        }
    }
    out
}
