//! HUD 模板喵 生成和识别

use std::cell::RefCell;

#[derive(Clone, Copy, Default, Debug)]
pub struct HudState {

    pub btn_pause: f32,

    pub btn_run: f32,

    pub spd1: f32,

    pub spd2: f32,
}

impl HudState {
    pub fn paused(&self, t: f32) -> bool {
        self.btn_pause >= t
    }
    pub fn running(&self, t: f32) -> bool {
        self.btn_run >= t
    }

    pub fn has_speed(&self, t: f32) -> bool {
        self.spd1.max(self.spd2) >= t
    }

    pub fn speed_name(&self, t: f32) -> Option<&'static str> {
        if self.spd1 >= t && self.spd1 >= self.spd2 {
            Some(HUD_倍速1)
        } else if self.spd2 >= t {
            Some(HUD_倍速2)
        } else {
            None
        }
    }

    pub fn describe(&self, t: f32) -> &'static str {
                if self.paused(t) && self.has_speed(t) {
            HUD_暂停未操作
        } else if self.paused(t) {
            HUD_暂停操作中
        } else if self.running(t) {
            HUD_运行中
        } else {
            HUD_非战斗
        }
    }
}

pub(crate) struct Tpl {
    w: usize,
    h: usize,
    pub(crate) d: Vec<f32>,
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

    ax: usize,
    ay: usize,

    r: i32,
    slot: Slot,
}

pub struct Detector {
    probes: Vec<Probe>,

    buf: RefCell<Vec<f32>>,

    硬件: 计算硬件,

    /// C++ 内核句柄（编译期可选 + 运行时可关；None 就走 Rust 实现）
    #[cfg(has_cpp_ncc)]
    cpp: Option<cpp_ncc::句柄>,
}

/// C++ NCC 模块的 FFI 包装。
///
/// 边界契约（与 `cpp/ncc.h` 一致）：
/// - 探针顺序必须是 `Detector::load` 里的 [暂停, 继续, 1×, 2×]；
/// - `img` 必须是 `iw * ih` 字节的灰度帧，调用方（拆帧缓冲）保证长度；
/// - 返回 n × 探针数 的 f32，frame-major。
#[cfg(has_cpp_ncc)]
mod cpp_ncc {
    #[repr(C)]
    pub struct HmNcc {
        _私有: [u8; 0],
    }

    extern "C" {
        pub fn hm_ncc_new(
            探针数: i32,
            ax: *const i32,
            ay: *const i32,
            w: *const i32,
            h: *const i32,
            r: *const i32,
            tpl_flat: *const f32,
        ) -> *mut HmNcc;
        pub fn hm_ncc_free(实例: *mut HmNcc);
        pub fn hm_ncc_detect(
            实例: *mut HmNcc,
            imgs: *const *const u8,
            n: i32,
            iw: i32,
            ih: i32,
            out: *mut f32,
        );
    }

    /// 句柄：负责 free。每个工作线程各持一份（模块内部有缓冲，不能跨线程共享）。
    pub struct 句柄(pub *mut HmNcc);

    impl Drop for 句柄 {
        fn drop(&mut self) {
            if !self.0.is_null() {
                // 安全：句柄由 hm_ncc_new 创建，且只在这里释放一次
                unsafe { hm_ncc_free(self.0) };
            }
        }
    }

    impl 句柄 {
        /// 建实例；`ZT_NO_CPP_NCC` 置位或 CPU 不支持 AVX2/FMA 时返回 None（走 Rust 内核）。
        pub fn 造(probes: &[super::Probe], 可用: bool) -> Option<Self> {
            if !可用 || std::env::var("ZT_NO_CPP_NCC").is_ok() {
                return None;
            }
            let n = probes.len() as i32;
            let ax: Vec<i32> = probes.iter().map(|p| p.ax as i32).collect();
            let ay: Vec<i32> = probes.iter().map(|p| p.ay as i32).collect();
            let w: Vec<i32> = probes.iter().map(|p| p.tpl.w as i32).collect();
            let h: Vec<i32> = probes.iter().map(|p| p.tpl.h as i32).collect();
            let r: Vec<i32> = probes.iter().map(|p| p.r).collect();
            let mut tpl: Vec<f32> = Vec::new();
            for p in probes {
                tpl.extend_from_slice(&p.tpl.d);
            }
            // 安全：数组长度均为 n / Σ像素数，模板是连续的 f32
            let hdl = unsafe {
                hm_ncc_new(n, ax.as_ptr(), ay.as_ptr(), w.as_ptr(), h.as_ptr(), r.as_ptr(), tpl.as_ptr())
            };
            if hdl.is_null() {
                None
            } else {
                Some(句柄(hdl))
            }
        }

        /// 单帧；`img.len() >= iw*ih`
        pub fn 单帧(&self, img: &[u8], iw: usize, ih: usize) -> [f32; 4] {
            let mut out = [0f32; 4];
            let imgs = [img.as_ptr()];
            // 安全：img 长度由调用方保证 ≥ iw*ih，out 长度 4 与探针数一致
            unsafe {
                hm_ncc_detect(
                    self.0,
                    imgs.as_ptr(),
                    1,
                    iw as i32,
                    ih as i32,
                    out.as_mut_ptr(),
                )
            };
            out
        }
    }

    // 池里每个 worker 自己 load() 一份 Detector，句柄不跨线程共享；
    // 这里只是为了让 Detector 能放进需要 Send 的结构里（当前没有，但别留坑）。
    unsafe impl Send for 句柄 {}
}

const PNG_PAUSE: &[u8] = include_bytes!("../../../assets/暂停.png");
const PNG_RESUME: &[u8] = include_bytes!("../../../assets/继续.png");
const PNG_SPD2: &[u8] = include_bytes!("../../../assets/2倍.png");
const PNG_SPD1: &[u8] = include_bytes!("../../../assets/1倍.png");

const A_BTN_PAUSE: (usize, usize) = (201, 37);
const A_BTN_RUN: (usize, usize) = (220, 54);
const A_SPD1: (usize, usize) = (49, 40);
const A_SPD2: (usize, usize) = (45, 39);
const SCALE_PAUSE: f32 = 1.9;
const SEARCH_R: i32 = 4;

impl Detector {

    pub fn 载入检测器(硬件: 计算硬件) -> Result<Self, String> {
        let mut d = Self::load()?;
        d.硬件 = if 硬件.判断是否就绪() { 硬件 } else { 计算硬件::Cpu };
        Ok(d)
    }

    pub fn load() -> Result<Self, String> {
        let (pw, ph, pg) = decode_png_gray(PNG_PAUSE)?;
        let (rw, rh, rg) = decode_png_gray(PNG_RESUME)?;
        let (s1w, s1h, s1g) = decode_png_gray(PNG_SPD1)?;
        let (s2w, s2h, s2g) = decode_png_gray(PNG_SPD2)?;

        let pause = Tpl::new(resize_bilinear(&pg, pw, ph, SCALE_PAUSE),
                             (pw as f32 * SCALE_PAUSE).round() as usize,
                             (ph as f32 * SCALE_PAUSE).round() as usize);

        let probes = vec![
            Probe { tpl: pause, ax: A_BTN_PAUSE.0, ay: A_BTN_PAUSE.1, r: SEARCH_R, slot: Slot::BtnPause },
            Probe { tpl: Tpl::new(rg, rw, rh), ax: A_BTN_RUN.0, ay: A_BTN_RUN.1, r: SEARCH_R, slot: Slot::BtnRun },
            Probe { tpl: Tpl::new(s1g, s1w, s1h), ax: A_SPD1.0, ay: A_SPD1.1, r: SEARCH_R, slot: Slot::Spd1 },
            Probe { tpl: Tpl::new(s2g, s2w, s2h), ax: A_SPD2.0, ay: A_SPD2.1, r: SEARCH_R, slot: Slot::Spd2 },
        ];

        // C++ 内核：编进 exe 且本机有 AVX2/FMA 才用；否则 None（纯 Rust 跑，行为等价）
        #[cfg(has_cpp_ncc)]
        let cpp = cpp_ncc::句柄::造(&probes, fma可用());

        Ok(Self {
            probes,
            buf: RefCell::new(Vec::new()),
            硬件: 计算硬件::Cpu,
            #[cfg(has_cpp_ncc)]
            cpp,
        })
    }

    pub fn describe_templates(&self) -> String {
        self.probes
            .iter()
            .map(|p| {
                let n = match p.slot {
                    Slot::BtnPause => 模板名_暂停,
                    Slot::BtnRun => 模板名_继续,
                    Slot::Spd1 => 模板名_1倍,
                    Slot::Spd2 => 模板名_2倍,
                };
                format!("{} {}×{}@({},{})", n, p.tpl.w, p.tpl.h, p.ax, p.ay)
            })
            .collect::<Vec<_>>()
            .join(" | ")
    }

    pub fn detect(&self, img: &[u8], iw: usize, ih: usize) -> HudState {
        #[cfg(has_cpp_ncc)]
        {
            if let Some(h) = &self.cpp {
                if img.len() >= iw * ih && iw > 0 && ih > 0 {
                    let v = h.单帧(img, iw, ih);
                    return HudState { btn_pause: v[0], btn_run: v[1], spd1: v[2], spd2: v[3] };
                }
            }
        }

        let mut buf = self.buf.borrow_mut();
        buf.clear();
        buf.extend(img.iter().map(|&v| v as f32));
        let f = &buf[..];

        let mut out = HudState::default();
        for p in &self.probes {

            let v = best_ncc(f, iw, ih, p, self.硬件);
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

#[inline]
fn best_ncc(img: &[f32], iw: usize, ih: usize, p: &Probe, 硬件: 计算硬件) -> f32 {
    let mut best = -1.0f32;
    for dy in -p.r..=p.r {
        for dx in -p.r..=p.r {
            let v = 硬件.计算匹配(img, iw, ih, &p.tpl, p.ax as i32 + dx, p.ay as i32 + dy);
            if v > best {
                best = v;
            }
        }
    }
    best.max(0.0)
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct 累加 {

    和: f32,

    平方和: f32,

    互积: f32,
}

impl 累加 {
    #[inline(always)]
    fn 累加一个(&mut self, i: f32, t: f32) {
        self.和 += i;
        self.平方和 += i * i;
        self.互积 += i * t;
    }

    #[inline(always)]
    fn 收尾统计(self, 像素数: f32, t: &Tpl) -> f32 {

        let 分子 = self.互积 - self.和 * t.mean;
        let 均值 = self.和 / 像素数;

        let 方差 = (self.平方和 - self.和 * 均值).max(0.0);
        let 分母 = t.norm * 方差.sqrt();
        if 分母 > 1e-6 {
            (分子 / 分母).clamp(-1.0, 1.0)
        } else {
            0.0
        }
    }
}

#[inline]
fn ncc_标量(img: &[f32], iw: usize, ih: usize, t: &Tpl, x: i32, y: i32) -> f32 {
    if x < 0 || y < 0 {
        return 0.0;
    }
    let (x, y) = (x as usize, y as usize);
    if x + t.w > iw || y + t.h > ih {
        return 0.0;
    }
    let mut a = 累加::default();
    for yy in 0..t.h {
        let row = (y + yy) * iw + x;
        let trow = yy * t.w;
        for xx in 0..t.w {
            a.累加一个(img[row + xx], t.d[trow + xx]);
        }
    }
    a.收尾统计((t.w * t.h) as f32, t)
}

#[inline]
fn ncc_simd(img: &[f32], iw: usize, ih: usize, t: &Tpl, x: i32, y: i32) -> f32 {
    if x < 0 || y < 0 {
        return 0.0;
    }
    let (x, y) = (x as usize, y as usize);
    if x + t.w > iw || y + t.h > ih {
        return 0.0;
    }
    #[cfg(target_arch = "x86_64")]
    {
        // 安全：调用前已做边界检查（x/y 非负且窗口落在图内），fma可用() 保证 AVX2+FMA 就绪。
        if fma可用() {
            return unsafe { ncc_avx2(img, iw, ih, t, x, y) };
        }
    }
    ncc_wide(img, iw, t, x, y)
}

/// AVX2 + FMA 版 NCC 内核：16 像素/轮、6 路累加断开依赖链。
///
/// 安全前提：`x + t.w <= iw`、`y + t.h <= ih`（由 `ncc_simd` 保证），且 `t.d.len() == t.w * t.h`。
#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2,fma")]
unsafe fn ncc_avx2(img: &[f32], iw: usize, _ih: usize, t: &Tpl, x: usize, y: usize) -> f32 {
    use std::arch::x86_64::*;

    let w = t.w;
    let 基 = img.as_ptr().add(y * iw + x);
    let 模基 = t.d.as_ptr();

    let mut 和0 = _mm256_setzero_ps();
    let mut 和1 = _mm256_setzero_ps();
    let mut 方0 = _mm256_setzero_ps();
    let mut 方1 = _mm256_setzero_ps();
    let mut 积0 = _mm256_setzero_ps();
    let mut 积1 = _mm256_setzero_ps();
    let mut 尾和 = 0.0f32;
    let mut 尾方 = 0.0f32;
    let mut 尾积 = 0.0f32;

    let mut 行0 = 基;
    let mut 模0 = 模基;

    for _ in 0..t.h {
        let mut 行 = 行0;
        let mut 模 = 模0;
        let mut xx = 0usize;
        while xx + 16 <= w {
            let a = _mm256_loadu_ps(行);
            let b = _mm256_loadu_ps(行.add(8));
            let ta = _mm256_loadu_ps(模);
            let tb = _mm256_loadu_ps(模.add(8));
            和0 = _mm256_add_ps(和0, a);
            和1 = _mm256_add_ps(和1, b);
            方0 = _mm256_fmadd_ps(a, a, 方0);
            方1 = _mm256_fmadd_ps(b, b, 方1);
            积0 = _mm256_fmadd_ps(a, ta, 积0);
            积1 = _mm256_fmadd_ps(b, tb, 积1);
            行 = 行.add(16);
            模 = 模.add(16);
            xx += 16;
        }
        while xx + 8 <= w {
            let a = _mm256_loadu_ps(行);
            let ta = _mm256_loadu_ps(模);
            和0 = _mm256_add_ps(和0, a);
            方0 = _mm256_fmadd_ps(a, a, 方0);
            积0 = _mm256_fmadd_ps(a, ta, 积0);
            行 = 行.add(8);
            模 = 模.add(8);
            xx += 8;
        }
        while xx < w {
            let v = *行;
            let tv = *模;
            尾和 += v;
            尾方 += v * v;
            尾积 += v * tv;
            行 = 行.add(1);
            模 = 模.add(1);
            xx += 1;
        }
        行0 = 行0.add(iw);
        模0 = 模0.add(w);
    }

    累加 {
        和: 横向和(_mm256_add_ps(和0, 和1)) + 尾和,
        平方和: 横向和(_mm256_add_ps(方0, 方1)) + 尾方,
        互积: 横向和(_mm256_add_ps(积0, 积1)) + 尾积,
    }
    .收尾统计((w * t.h) as f32, t)
}

#[cfg(target_arch = "x86_64")]
#[inline]
#[target_feature(enable = "avx2")]
unsafe fn 横向和(v: std::arch::x86_64::__m256) -> f32 {
    use std::arch::x86_64::*;
    let lo = _mm256_castps256_ps128(v);
    let hi = _mm256_extractf128_ps(v, 1);
    let s = _mm_add_ps(lo, hi);
    let s = _mm_hadd_ps(s, s);
    let s = _mm_hadd_ps(s, s);
    _mm_cvtss_f32(s)
}

#[cfg(target_arch = "x86_64")]
#[inline]
fn fma可用() -> bool {
    use std::sync::atomic::{AtomicU8, Ordering};
    static 缓存: AtomicU8 = AtomicU8::new(0);
    match 缓存.load(Ordering::Relaxed) {
        1 => true,
        2 => false,
        _ => {
            let 有 = std::is_x86_feature_detected!("avx2") && std::is_x86_feature_detected!("fma");
            缓存.store(if 有 { 1 } else { 2 }, Ordering::Relaxed);
            有
        }
    }
}

#[inline]
fn ncc_wide(img: &[f32], iw: usize, t: &Tpl, x: usize, y: usize) -> f32 {
    use wide::f32x8;

    let mut v和 = f32x8::ZERO;
    let mut v平方和 = f32x8::ZERO;
    let mut v互积 = f32x8::ZERO;
    let mut 尾 = 累加::default();
    let w = t.w;
    let 行向量数 = w / 8;

    for yy in 0..t.h {
        let row = (y + yy) * iw + x;
        let trow = yy * w;
        let mut xx = 0usize;
        for _ in 0..行向量数 {
            let mut ib = [0f32; 8];
            let mut tb = [0f32; 8];
            for k in 0..8 {
                ib[k] = img[row + xx + k];
                tb[k] = t.d[trow + xx + k];
            }
            let vi = f32x8::from(ib);
            let vt = f32x8::from(tb);
            v和 += vi;
            v平方和 += vi * vi;
            v互积 += vi * vt;
            xx += 8;
        }
        while xx < w {
            尾.累加一个(img[row + xx], t.d[trow + xx]);
            xx += 1;
        }
    }

    累加 {
        和: v和.reduce_add() + 尾.和,
        平方和: v平方和.reduce_add() + 尾.平方和,
        互积: v互积.reduce_add() + 尾.互积,
    }
    .收尾统计((w * t.h) as f32, t)
}

#[inline]
fn ncc(img: &[f32], iw: usize, ih: usize, t: &Tpl, x: i32, y: i32) -> f32 {
    #[cfg(target_arch = "x86_64")]
    {
        if simd可用() {

            return ncc_simd(img, iw, ih, t, x, y);
        }
    }
    ncc_标量(img, iw, ih, t, x, y)
}

#[cfg(target_arch = "x86_64")]
#[inline]
fn simd可用() -> bool {
    use std::sync::atomic::{AtomicU8, Ordering};
    static 缓存: AtomicU8 = AtomicU8::new(0);
    match 缓存.load(Ordering::Relaxed) {
        1 => true,
        2 => false,
        _ => {
            let 有 = std::is_x86_feature_detected!("avx2");
            缓存.store(if 有 { 1 } else { 2 }, Ordering::Relaxed);
            有
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum 计算硬件 {

    Cpu,

    Cuda,
}

impl Default for 计算硬件 {
    fn default() -> Self {
        Self::Cpu
    }
}

impl 计算硬件 {
    pub const 表: [计算硬件; 2] = [计算硬件::Cpu, 计算硬件::Cuda];

    pub fn 取短名(self) -> &'static str {
        match self {
            Self::Cpu => "CPU",
            Self::Cuda => "CUDA",
        }
    }

    pub fn 取显示名(self) -> String {
        match self {
            Self::Cpu => {
                let 型 = crate::infrastructure::hw::紧凑cpu();
                if 型.is_empty() {
                    "CPU".to_owned()
                } else {
                    format!("CPU · {型}")
                }
            }

            Self::Cuda => "CUDA · 我没做".to_owned(),
        }
    }

    pub fn 判断是否就绪(self) -> bool {
        match self {
            Self::Cpu => true,
            Self::Cuda => false,
        }
    }

    pub(crate) fn 计算匹配(self, img: &[f32], iw: usize, ih: usize, t: &Tpl, x: i32, y: i32) -> f32 {
        match self {
            Self::Cuda if self.判断是否就绪() => {

                ncc_标量(img, iw, ih, t, x, y)
            }

            _ => ncc(img, iw, ih, t, x, y),
        }
    }

    pub fn 取说明(self) -> String {
        match self {
            Self::Cpu => {
                let simd = if cfg!(target_arch = "x86_64") && simd可用() {
                    "已启用 AVX2 加速"
                } else {
                    "标量（本机不支持 AVX2）"
                };
                let 型 = crate::infrastructure::hw::硬件().cpu.clone();
                let 型 = if 型.is_empty() {
                    "（未探到型号）".to_owned()
                } else {
                    型
                };
                format!(
                    "\
NCC（图标定点匹配）在 CPU 上算。
· 本机 CPU：{型}
· {simd}
· 三个累加量（Σ像素 / Σ像素² / Σ像素×模板）互不依赖，可一次算 8 个 f32
· 界面上的「NCC 计算硬件」选的就是这一档"
                )
            }
            Self::Cuda => "\
NCC 走 NVIDIA GPU 计算（预留接口，**我没做**）。

为什么没做 —— 实测下来 GPU 这条路在本机走不通，三条原因：
① **画面根本没进到 GPU**：ffmpeg 的 cuvidCreateDecoder 在本机失败后
   会**静默回退软解**（cuda / nvdec / 软解 输出 md5 完全相同）
② **搬运比计算还贵**：要裁右上角 360×150 就得把整帧搬回内存
   （1080p × 12000 帧 ≈ 37 GB 往返），唯一可用的 d3d11va 实测**慢 3.2 倍**
③ **端到端吃不到**：熵解码占 93%，而加 32 倍线程只快 4.2 倍
   （78% 的帧是 B 帧，帧间预测是硬串行）—— 解码地板 34 s 卡在那儿

要做的话需要三件事同时成立：一个可用的 CUDA 解码管线 +
GPU 计算框架（wgpu/cuda 后端）+ 把 NCC 写成 kernel。
接口已留好，届时只需把这一档的「就绪」打开即可。".to_owned(),
        }
    }
}

fn decode_png_gray(bytes: &[u8]) -> Result<(usize, usize, Vec<f32>), String> {
    let mut dec = png::Decoder::new(std::io::Cursor::new(bytes));
    dec.set_transformations(png::Transformations::normalize_to_color8());
    let mut rdr = dec.read_info().map_err(|e| e.to_string())?;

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

#[cfg(test)]
mod simd_tests {
    use super::*;

    fn 测试数据(w: usize, h: usize) -> (Vec<f32>, usize, usize, Tpl) {

        let iw = 360;
        let ih = 150;
        let mut img = vec![0f32; iw * ih];
        for y in 0..ih {
            for x in 0..iw {
                img[y * iw + x] = ((x * 7 + y * 13) % 61) as f32 * 0.37
                    + ((x * x + y) % 17) as f32
                    + 20.0;
            }
        }

        let mut t = vec![0f32; w * h];
        for y in 0..h {
            for x in 0..w {
                t[y * w + x] = img[(y + 3) * iw + (x + 5)] + 7.0;
            }
        }
        (img, iw, ih, Tpl::new(t, w, h))
    }

    #[test]
    fn simd_与标量结果一致() {

        for w in [7usize, 8, 15, 16, 29, 40, 67, 105] {
            let h = if w > 60 { 87 } else { 53 };
            let (img, iw, _ih, t) = 测试数据(w, h);

            for (x, y) in [
                (0, 0),
                (5, 3),
                (201, 37),
                (220, 54),
                (49, 40),
                (45, 39),
                (360 - w as i32 - 1, 150 - h as i32 - 1),
                (360 - w as i32, 150 - h as i32),
                (-1, 0),
                (0, -1),
            ] {
                let 标 = ncc_标量(&img, iw, 150, &t, x, y);
                let simd = ncc_simd(&img, iw, 150, &t, x, y);

                let 差 = (标 - simd).abs();

                let 裕度 = (标.abs() - 0.85).abs();
                let 容差 = 裕度.max(1e-3) / 1000.0;
                assert!(
                    差 < 容差.max(1e-6),
                    "模板宽 {w} 位置({x},{y})：标量 {标:.6} vs SIMD {simd:.6} \
                     差 {差:.2e}（容差 {容差:.1e}）"
                );
            }
        }
    }

    #[test]
    fn simd_在零方差时不产生nan() {
        let img = vec![128f32; 360 * 150];
        let t = Tpl::new(vec![100f32; 40 * 51], 40, 51);
        let v = ncc_simd(&img, 360, 150, &t, 45, 39);
        assert!(v.is_finite(), "零方差时 NCC 必须是有限值，实际 {v}");
        assert_eq!(v, 0.0, "分母为 0 时约定返回 0");

        let d = ncc(&img, 360, 150, &t, 45, 39);
        assert!(d.is_finite() && d == 0.0);
    }

    #[test]
    fn 分派函数_等于_对应实现() {
        let (img, iw, ih, t) = 测试数据(29, 46);
        let 走分派 = ncc(&img, iw, ih, &t, 49, 40);
        let 期望 = if cfg!(target_arch = "x86_64") && simd可用() {
            ncc_simd(&img, iw, ih, &t, 49, 40)
        } else {
            ncc_标量(&img, iw, ih, &t, 49, 40)
        };
        assert!((走分派 - 期望).abs() < 1e-6, "分派到了错误的实现");
    }

    #[test]
    fn 相同形状的ncc接近一() {
        let (img, iw, _ih, t) = 测试数据(29, 46);
        let v = ncc_simd(&img, iw, 150, &t, 5, 3);
        assert!(v > 0.99, "模板就是从画面抠的，NCC 应 >0.99，实际 {v}");
    }

    #[test]
    fn avx2内核与标量一致() {
        // 内核换实现必须和标量分支同值（求和顺序变，末位允许误差）
        for (w, h) in [(105usize, 87usize), (67, 53), (29, 46), (40, 51)] {
            let (img, iw, ih, t) = 测试数据(w, h);
            let 标 = ncc_标量(&img, iw, ih, &t, 5, 3);
            if !cfg!(target_arch = "x86_64") || !fma可用() {
                continue;
            }
            // 安全：坐标 5,3 与模板尺寸 w/h 均落在 360×150 的测试图内（测试数据保证）
            let 向 = unsafe { ncc_avx2(&img, iw, ih, &t, 5, 3) };
            assert!(
                (标 - 向).abs() < 1e-4,
                "模板 {w}×{h} 标量 {标} vs AVX2 {向}"
            );
        }
    }

    #[test]
    fn 对亮度与对比度不敏感() {
        let (img, iw, _ih, t) = 测试数据(29, 46);
        let 原 = ncc_simd(&img, iw, 150, &t, 49, 40);

        let 亮: Vec<f32> = img.iter().map(|v| v + 60.0).collect();

        let 强: Vec<f32> = img.iter().map(|v| v * 2.2).collect();
        let a = ncc_simd(&亮, iw, 150, &t, 49, 40);
        let b = ncc_simd(&强, iw, 150, &t, 49, 40);
        assert!((原 - a).abs() < 1e-3, "亮度平移不应改变 NCC：{原} vs {a}");
        assert!((原 - b).abs() < 1e-3, "对比度缩放不应改变 NCC：{原} vs {b}");
    }

    #[test]
    fn 计算硬件接口完整() {
        assert!(计算硬件::Cpu.判断是否就绪(), "CPU 恒可用");
        assert!(!计算硬件::Cuda.判断是否就绪(), "CUDA 预留但未启用（实测三条路都堵死）");
        assert_eq!(计算硬件::表.len(), 2);

        let (img, iw, ih, t) = 测试数据(29, 46);
        let 期望 = ncc(&img, iw, ih, &t, 49, 40);
        assert_eq!(计算硬件::Cuda.计算匹配(&img, iw, ih, &t, 49, 40), 期望);
        assert_eq!(计算硬件::Cpu.计算匹配(&img, iw, ih, &t, 49, 40), 期望);
    }

    #[test]
    fn 计算硬件显示名带本机型号() {
        for 档 in 计算硬件::表 {
            let 名 = 档.取显示名();
            assert!(!名.is_empty(), "{档:?} 的显示名不能为空");
            assert!(
                名.starts_with(档.取短名()),
                "显示名必须以档位名开头（UI 靠它对齐）：{名}"
            );
        }
        let cpu = 计算硬件::Cpu.取显示名();
        let 紧凑 = crate::infrastructure::hw::紧凑cpu();
        if !紧凑.is_empty() {
            assert!(
                cpu.contains(&紧凑),
                "CPU 档应带上本机型号 {紧凑}，实际是 {cpu}"
            );
        } else {
            assert_eq!(cpu, "CPU", "探不到型号时就只留档位名，不能留空");
        }

        assert!(计算硬件::Cuda.取显示名().contains("我没做"));
    }

    #[test]
    fn 计算硬件浮层含型号() {
        assert!(计算硬件::Cpu.取说明().contains("本机 CPU"));
    }

    #[test]
    fn simd可用性可查询() {
        #[cfg(target_arch = "x86_64")]
        {
            let _ = simd可用();
        }
    }

    #[test]
    #[ignore]
    fn bench_detect() {
        let det = match Detector::load() {
            Ok(d) => d,
            Err(e) => panic!("模板加载失败: {e}"),
        };
        let img =
            std::fs::read("测试帧.raw").expect("缺 测试帧.raw（见本测试注释里的裁剪命令）");
        assert_eq!(img.len(), 360 * 150, "测试帧必须是 360×150 灰度");
        for _ in 0..200 {
            det.detect(&img, 360, 150);
        }
        let n = 2000u32;
        let t0 = std::time::Instant::now();
        for _ in 0..n {
            det.detect(&img, 360, 150);
        }
        let 单次 = t0.elapsed().as_secs_f64() * 1000.0 / n as f64;
        eprintln!("detect 单次: {单次:.3} ms");
        eprintln!(
            "外推全片 28432 帧：每帧全算 {:.1}s · 按 1/3 采样（9477 帧）{:.1}s",
            单次 * 28432.0 / 1000.0,
            单次 * 9477.0 / 1000.0
        );

        let t0 = std::time::Instant::now();
        std::thread::scope(|s| {
            for _ in 0..8 {
                s.spawn(|| {
                    let d2 = Detector::load().unwrap();
                    for _ in 0..(n / 8) {
                        d2.detect(&img, 360, 150);
                    }
                });
            }
        });
        let 并行 = t0.elapsed().as_secs_f64() * 1000.0 / n as f64;
        eprintln!("8 线程并行单次等效: {并行:.3} ms（加速比 {:.1}×）", 单次 / 并行);
    }
}

pub const HUD_暂停未操作: &str = "暂停（冻结）";

pub const HUD_暂停操作中: &str = "暂停（操作中）";

pub const HUD_运行中: &str = "运行中";

pub const HUD_非战斗: &str = "非暂停界面";

pub const HUD_倍速1: &str = "1×";

pub const HUD_倍速2: &str = "2×";

pub const 模板名_暂停: &str = "暂停▶";

pub const 模板名_继续: &str = "继续‖";

pub const 模板名_1倍: &str = "1×";

pub const 模板名_2倍: &str = "2×";
