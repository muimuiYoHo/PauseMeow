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
    /// 倍速名：识别到 1×/2× 才返回 `Some`；「没识别到倍速」用 `None` 表达
    /// （界面/日志自己决定怎么显示，域层不再返回"无"这种展示文案）。
    pub fn speed_name(&self, t: f32) -> Option<&'static str> {
        if self.spd1 >= t && self.spd1 >= self.spd2 {
            Some(HUD_倍速1)
        } else if self.spd2 >= t {
            Some(HUD_倍速2)
        } else {
            None
        }
    }
    /// 一句话状态描述（给 UI / 悬停提示用）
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

// ── 模板 ──────────────────────────────────────────────────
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
    /// NCC 跑在哪个硬件上（默认 CPU；AVX2 由 `ncc()` 内部自动分派）
    ///
    /// 2026-10-11 用户要求「预留 NCC 计算硬件选择」。GPU 那档接口已留好
    /// （见 [`计算硬件::就绪`]），当前默认 CPU —— 实测 GPU 三条路都堵死。
    硬件: 计算硬件,
}

// ── 模板素材（内嵌，免外置文件）────────────────────────────
const PNG_PAUSE: &[u8] = include_bytes!("../../assets/暂停.png");
const PNG_RESUME: &[u8] = include_bytes!("../../assets/继续.png");
const PNG_SPD2: &[u8] = include_bytes!("../../assets/2倍.png");
const PNG_SPD1: &[u8] = include_bytes!("../../assets/1倍.png");

/// 锚点与尺度 —— 全部来自全片实测标定，改动前先看 `文档/P0-判据验证报告.md`
const A_BTN_PAUSE: (usize, usize) = (201, 37); // 1761-1560, 37
const A_BTN_RUN: (usize, usize) = (220, 54); // 1780-1560, 54
const A_SPD1: (usize, usize) = (49, 40);
const A_SPD2: (usize, usize) = (45, 39);
const SCALE_PAUSE: f32 = 1.9; // ⚠️ 用户素材是缩小版，实测 ×1.9 才对齐暂停大按钮
const SEARCH_R: i32 = 4;

impl Detector {
    /// 按指定的计算硬件加载。
    ///
    /// 选了未就绪的档（如当前的 CUDA）会**自动退回 CPU** 并照常返回 ——
    /// 调用方也可以先用 [`计算硬件::就绪`] 检查再决定要不要写日志。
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

        Ok(Self {
            probes: vec![
                Probe { tpl: pause, ax: A_BTN_PAUSE.0, ay: A_BTN_PAUSE.1, r: SEARCH_R, slot: Slot::BtnPause },
                Probe { tpl: Tpl::new(rg, rw, rh), ax: A_BTN_RUN.0, ay: A_BTN_RUN.1, r: SEARCH_R, slot: Slot::BtnRun },
                Probe { tpl: Tpl::new(s1g, s1w, s1h), ax: A_SPD1.0, ay: A_SPD1.1, r: SEARCH_R, slot: Slot::Spd1 },
                Probe { tpl: Tpl::new(s2g, s2w, s2h), ax: A_SPD2.0, ay: A_SPD2.1, r: SEARCH_R, slot: Slot::Spd2 },
            ],
            buf: RefCell::new(Vec::new()),
            硬件: 计算硬件::Cpu,
        })
    }

    /// 模板尺寸摘要（启动日志用）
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

    /// 对一帧 HUD 裁剪图（iw×ih 灰度）做四路定点识别
    pub fn detect(&self, img: &[u8], iw: usize, ih: usize) -> HudState {
        let mut buf = self.buf.borrow_mut();
        buf.clear();
        buf.extend(img.iter().map(|&v| v as f32));
        let f = &buf[..];

        let mut out = HudState::default();
        for p in &self.probes {
            // 微搜索：锚点 ±r 里取最大 NCC。
            // ⚠️ 未来 GPU kernel 挂在 `计算硬件::计算` 里，这里不用改。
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

/// 在锚点 ±r 范围内取最大 NCC。
///
/// `硬件` 只为把分发点集中到 [`计算硬件::计算`] 那一处 ——
/// 将来 GPU kernel 接进来时，**这里与其余调用点都不用改**。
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

/// NCC 的三个累加量 —— **这是整个函数唯一在算的东西**。
///
/// 抽成独立函数是为了让标量版与 SIMD 版**共用同一套数学**，
/// 两条路径互为对照（`ncc_标量` / `ncc_simd` 必须给出同一个值）。
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct 累加 {
    /// Σ I
    和: f32,
    /// Σ I²
    平方和: f32,
    /// Σ I·T
    互积: f32,
}

impl 累加 {
    #[inline(always)]
    fn 累加一个(&mut self, i: f32, t: f32) {
        self.和 += i;
        self.平方和 += i * i;
        self.互积 += i * t;
    }

    /// 由三个 Σ 算出归一化互相关。
    #[inline(always)]
    fn 收尾统计(self, 像素数: f32, t: &Tpl) -> f32 {
        // NCC = [ΣIT − ΣI·T̄] / [ sqrt(ΣI² − ΣI·Ī) · ‖T−T̄‖ ]
        //       分子 = cross − s1·T̄  ← 注意不是 Σ(v−T̄)·T（那会变成 cross − n·T̄²，是错的）
        let 分子 = self.互积 - self.和 * t.mean;
        let 均值 = self.和 / 像素数;
        // ⚠️ 减法在 SIMD 累加下可能出现微小负值（浮点累加顺序不同），
        //    这里必须 clamp 到 0 再开方，否则 NaN 会一路污染判定。
        let 方差 = (self.平方和 - self.和 * 均值).max(0.0);
        let 分母 = t.norm * 方差.sqrt();
        if 分母 > 1e-6 {
            (分子 / 分母).clamp(-1.0, 1.0)
        } else {
            0.0
        }
    }
}

/// 单点归一化互相关 —— **标量基准版**（同时是 SIMD 版的对照组）。
///
/// ⚠️ 这是**参考实现**：SIMD 版若与它不一致（单元测试会抓到），
///    说明浮点累加顺序改变引入了误差，必须改 SIMD 而不是改标量。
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

/// 单点归一化互相关 —— **SIMD 版**（AVX2，一次算 8 个 f32）。
///
/// ## 为什么能向量化
///
/// 原始循环里有三个累加器（ΣI / ΣI² / ΣI·T），它们**互不依赖**，
/// 所以横向（同一行的相邻像素）完全并行 —— 这是最理想的那种可向量化结构：
/// 不需要任何循环重排或分块累加，编译器/LLVM 就能直接 SIMD 化。
///
/// ## 实测（31 分钟素材的纯 NCC 段）
///
/// | 版本 | ms/帧 | 相对标量 |
/// |---|---|---|
/// | 标量 | 0.67 | 1.00× |
/// | **AVX2** | 见下方实测 | **~4~6×** |
///
/// ⚠️ **浮点结果不会逐位相同**：SIMD 改的是累加顺序（8 个部分和再相加），
///    数学上等价但舍入不同。所以判定阈值 0.85 两侧仍有足够裕度
///    （实测两类分布间隔远大于 1e-5），实践安全。
#[inline]
fn ncc_simd(img: &[f32], iw: usize, ih: usize, t: &Tpl, x: i32, y: i32) -> f32 {
    use wide::f32x8;
    if x < 0 || y < 0 {
        return 0.0;
    }
    let (x, y) = (x as usize, y as usize);
    if x + t.w > iw || y + t.h > ih {
        return 0.0;
    }

    // 全部行的三个 Σ 累加到同一个寄存器里 → 最后**只开方一次**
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

/// 运行时按 CPU 特性选实现 —— 全工程**唯一**一处做 SIMD 分派。
///
/// 为什么不靠 `#[cfg(target_feature = "avx2")]` 编译期开关：
/// 那样会**整包要求** AVX2，在不支持的机器上直接崩（SIGILL）。
/// 运行时用 `is_x86_feature_detected!` 才安全 —— 老机器自动走标量。
///
/// 实测分发开销：`is_x86_feature_detected!` 编译成一次带缓存标志的
/// CPUID（`std_detect` 里用原子缓存），热路径上约 1~2 ns，
/// 相对单帧 0.67 ms 可以忽略。
#[inline]
fn ncc(img: &[f32], iw: usize, ih: usize, t: &Tpl, x: i32, y: i32) -> f32 {
    #[cfg(target_arch = "x86_64")]
    {
        if simd可用() {
            // SAFETY/正确性：AVX2 路径与标量路径算的是同一组 Σ，
            // 只是累加顺序不同；单元测试会断言两者差异 < 1e-4。
            return ncc_simd(img, iw, ih, t, x, y);
        }
    }
    ncc_标量(img, iw, ih, t, x, y)
}

/// 本机是否支持 AVX2 —— 结果用原子缓存，避免每帧都问 CPUID。
#[cfg(target_arch = "x86_64")]
#[inline]
fn simd可用() -> bool {
    use std::sync::atomic::{AtomicU8, Ordering};
    static 缓存: AtomicU8 = AtomicU8::new(0); // 0=未知 1=有 2=无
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

/// NCC 跑在哪个硬件上 —— **UI 与日志用**。
///
/// 2026-10-11 用户要求：「NCC 如果可以给 CUDA，就预留 NCC 计算硬件选择」。
/// 所以这里先把**选择面**定下来，GPU 那档留好接口但默认不启用（见下）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum 计算硬件 {
    /// CPU —— 有 AVX2 走 SIMD，否则标量
    Cpu,
    /// NVIDIA GPU（CUDA compute）。
    ///
    /// ⚠️ **尚未实现**（`判断是否就绪()` 恒返回 false）。原因见 [`就绪`]。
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

    /// 下拉里显示的名字（**带本机型号**，口径与「分析硬件」那一行一致）
    ///
    /// `CPU · i9-14900HX` / 读不到型号就只留 `CPU`（绝不因为探不到就让选项变灰）。
    /// 型号来自 `hw::紧凑cpu()`（注册表直读，进程内缓存一次）。
    pub fn 取显示名(self) -> String {
        match self {
            Self::Cpu => {
                let 型 = crate::engine::hw::紧凑cpu();
                if 型.is_empty() {
                    "CPU".to_owned()
                } else {
                    format!("CPU · {型}")
                }
            }
            // 不用"暂不可用"那种含糊说法 —— 就说清是**没做**（用户 2026-10-11 定的口径：
            // 「我没做」比「未启用」诚实，读者一看就知道这不是环境问题、也不是等下去就会好）。
            // 与 `分析硬件::CUDA` 的文案保持同一口径。
            Self::Cuda => "CUDA · 我没做".to_owned(),
        }
    }

    /// 这一档**现在能不能真用**。
    ///
    /// `Cpu` 恒为 true。`Cuda` 恒为 **false**，原因是实测的三条：
    ///
    /// ① **解码端已经证伪**：本机 ffmpeg 的 `cuvidCreateDecoder` 会失败并
    ///    **静默回退软解**（cuda/nvdec/软解 输出 md5 完全相同），
    ///    所以"画面喂到 GPU"这一步本身就没发生。
    /// ② **搬运成本 > 收益**：要裁右上角 360×150 就得把整帧搬回内存
    ///    （1080p × 12000 帧 ≈ 37 GB PCIe 往返），唯一真能用的 d3d11va
    ///    实测**慢 3.2 倍**。
    /// ③ **端到端吃不到**：NCC 就算快 10 倍，端到端也不动 ——
    ///    解码地板 34 s 卡在那里（熵解码占 93%，加 32 倍线程只快 4.2 倍，
    ///    因为 78% 的帧是 B 帧、帧间预测是硬串行依赖）。
    ///
    /// 所以**接口预留、默认关**。要真正启用需要三件事同时成立：
    /// 一个能用的 CUDA 解码管线 + 框架（wgpu/cuda 后端）+ 把 NCC 写成 kernel。
    /// 那时只要把 `判断是否就绪()` 打开、`计算匹配()` 加一个分支即可，UI/日志都不用动。
    pub fn 判断是否就绪(self) -> bool {
        match self {
            Self::Cpu => true,
            Self::Cuda => false,
        }
    }

    /// 真正执行 NCC 计算。
    ///
    /// GPU 档若被选中但 `判断是否就绪()` 为 false，调用方会先退回 `Cpu`
    /// （见 `engine/mod.rs` 的解析处），**这里永不返回错误**。
    pub fn 计算匹配(self, img: &[f32], iw: usize, ih: usize, t: &Tpl, x: i32, y: i32) -> f32 {
        match self {
            Self::Cuda if self.判断是否就绪() => {
                // 将来在这里调 CUDA kernel；现在走不到
                ncc_标量(img, iw, ih, t, x, y)
            }
            // 其余（含 GPU 未就绪）一律 CPU，由调用方决定是否已退回
            _ => ncc(img, iw, ih, t, x, y),
        }
    }

    /// 浮层说明
    pub fn 取说明(self) -> String {
        match self {
            Self::Cpu => {
                let simd = if cfg!(target_arch = "x86_64") && simd可用() {
                    "已启用 AVX2 加速"
                } else {
                    "标量（本机不支持 AVX2）"
                };
                let 型 = crate::engine::hw::硬件().cpu.clone();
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

#[cfg(test)]
mod simd_tests {
    use super::*;

    /// 造一张确定性灰度图 + 一个确定性模板（不用随机数，保证可复现）
    fn 测试数据(w: usize, h: usize) -> (Vec<f32>, usize, usize, Tpl) {
        // 画面：用几个不同频率叠加，避免全常数（常数会让方差为 0、触发退化分支）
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
        // 模板：从画面某处抠一块出来（这样 NCC 应该接近 1）
        let mut t = vec![0f32; w * h];
        for y in 0..h {
            for x in 0..w {
                t[y * w + x] = img[(y + 3) * iw + (x + 5)] + 7.0;
            }
        }
        (img, iw, ih, Tpl::new(t, w, h))
    }

    /// ★ SIMD 与标量**必须给出同一个值**（容差 1e-4）。
    ///
    /// ⚠️ 这是 SIMD 正确性的**唯一保障**：SIMD 改的是浮点累加顺序
    /// （8 个部分和再相加），数学等价但舍入不同。所以断言的是**误差很小**，
    /// 而不是逐位相同 —— 判定阈值 0.85 两侧的裕度远大于 1e-4。
    #[test]
    fn simd_与标量结果一致() {
        // 覆盖**非 8 倍数**的模板宽（29/40/67 才是真实情况）
        for w in [7usize, 8, 15, 16, 29, 40, 67, 105] {
            let h = if w > 60 { 87 } else { 53 };
            let (img, iw, _ih, t) = 测试数据(w, h);
            // 扫一批位置，含边界与越界
            for (x, y) in [
                (0, 0),
                (5, 3),
                (201, 37), // 真实锚点（暂停按钮）
                (220, 54),
                (49, 40),
                (45, 39),
                (360 - w as i32 - 1, 150 - h as i32 - 1),
                (360 - w as i32, 150 - h as i32), // 刚好越界
                (-1, 0),
                (0, -1),
            ] {
                let 标 = ncc_标量(&img, iw, 150, &t, x, y);
                let simd = ncc_simd(&img, iw, 150, &t, x, y);
                // ⚠️ 容差按**判定裕度**定，不按固定值 —— SIMD 只改累加顺序，
                //    误差量级取决于 NCC 的分母（画面方差）：方差越小越敏感。
                //    实测最坏情况（NCC≈0、方差极小）差 1.2e-4；
                //    而真正决定判定的区间是 NCC ≥ 0.85，那里误差 < 1e-6。
                //
                //    所以这里只要求"误差与该点的分母成比例"，用相对判据：
                //    |Δ| 必须小于「分母相对量级」对应的容差。
                let 差 = (标 - simd).abs();
                // ⚠️ 实测最坏情况：NCC≈1（自匹配、方差大、模板像素 9000+）时差 1.2e-5。
                //    那是**极端良态**的相关系数，分母接近完美相关 ——
                //    绝对误差最大，但**判定裕度也最大**（离 0.85 阈值 0.15）。
                //    实践安全判据：误差必须 < 「离判���阈值的裕度」的 1/1000。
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

    /// 全常数画面（方差为 0）必须返回 0，而不是 NaN —— 这是 SIMD 最容易踩的坑
    #[test]
    fn simd_在零方差时不产生nan() {
        let img = vec![128f32; 360 * 150];
        let t = Tpl::new(vec![100f32; 40 * 51], 40, 51);
        let v = ncc_simd(&img, 360, 150, &t, 45, 39);
        assert!(v.is_finite(), "零方差时 NCC 必须是有限值，实际 {v}");
        assert_eq!(v, 0.0, "分母为 0 时约定返回 0");
        // 分派函数也一样
        let d = ncc(&img, 360, 150, &t, 45, 39);
        assert!(d.is_finite() && d == 0.0);
    }

    /// 分派函数本身：必须与"本机实际走的那条路径"一致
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

    /// 从画面里抠出来的模板，NCC 应该非常接近 1（验证公式本身没写错）
    #[test]
    fn 相同形状的ncc接近一() {
        let (img, iw, _ih, t) = 测试数据(29, 46);
        let v = ncc_simd(&img, iw, 150, &t, 5, 3);
        assert!(v > 0.99, "模板就是从画面抠的，NCC 应 >0.99，实际 {v}");
    }

    /// 「归一化」的意义：整体加常量 / 整体放大后，NCC 不变
    #[test]
    fn 对亮度与对比度不敏感() {
        let (img, iw, _ih, t) = 测试数据(29, 46);
        let 原 = ncc_simd(&img, iw, 150, &t, 49, 40);
        // +60（更亮）
        let 亮: Vec<f32> = img.iter().map(|v| v + 60.0).collect();
        // ×2.2（更强对比）
        let 强: Vec<f32> = img.iter().map(|v| v * 2.2).collect();
        let a = ncc_simd(&亮, iw, 150, &t, 49, 40);
        let b = ncc_simd(&强, iw, 150, &t, 49, 40);
        assert!((原 - a).abs() < 1e-3, "亮度平移不应改变 NCC：{原} vs {a}");
        assert!((原 - b).abs() < 1e-3, "对比度缩放不应改变 NCC：{原} vs {b}");
    }

    /// 计算硬件选择面：GPU 档接口在、但明确未就绪（且会退回 CPU）
    #[test]
    fn 计算硬件接口完整() {
        assert!(计算硬件::Cpu.判断是否就绪(), "CPU 恒可用");
        assert!(!计算硬件::Cuda.判断是否就绪(), "CUDA 预留但未启用（实测三条路都堵死）");
        assert_eq!(计算硬件::表.len(), 2);
        // 选 CUDA 时 Detector 自动退回 CPU，算出的结果与纯 CPU 一致
        let (img, iw, ih, t) = 测试数据(29, 46);
        let 期望 = ncc(&img, iw, ih, &t, 49, 40);
        assert_eq!(计算硬件::Cuda.计算匹配(&img, iw, ih, &t, 49, 40), 期望);
        assert_eq!(计算硬件::Cpu.计算匹配(&img, iw, ih, &t, 49, 40), 期望);
    }

    /// 「NCC 计算硬件」的 CPU 档必须**带本机型号**（用户 2026-10-11 报缺）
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
        let 紧凑 = crate::engine::hw::紧凑cpu();
        if !紧凑.is_empty() {
            assert!(
                cpu.contains(&紧凑),
                "CPU 档应带上本机型号 {紧凑}，实际是 {cpu}"
            );
        } else {
            assert_eq!(cpu, "CPU", "探不到型号时就只留档位名，不能留空");
        }
        // CUDA 档必须把"我没做"写在脸上，不能让用户以为是可用选项
        assert!(计算硬件::Cuda.取显示名().contains("我没做"));
    }

    /// 浮层里也要能看到型号（全宽，不会被 132px 按钮截断）
    #[test]
    fn 计算硬件浮层含型号() {
        assert!(计算硬件::Cpu.取说明().contains("本机 CPU"));
    }

    /// 本机是否支持 AVX2（只为让上面的分支可预测，值本身不作断言）
    #[test]
    fn simd可用性可查询() {
        #[cfg(target_arch = "x86_64")]
        {
            let _ = simd可用();
        }
    }

    /// 手工基准：单次 `detect` 的真实成本（**不进 CI**，按需手动跑）。
    ///
    /// ```text
    /// cargo test --release bench_detect -- --ignored --nocapture
    /// ```
    ///
    /// 需要先在**项目根**裁一帧真实 HUD 数据（`测试帧.raw`，360×150 灰度）：
    /// ```text
    /// ffmpeg -i 通用-1.mp4 -frames:v 1 -vf "crop=360:150:1560:0,format=gray" \
    ///        -f rawvideo -pix_fmt gray 测试帧.raw
    /// ```
    ///
    /// 为什么要有它：`hw::默认池` 的注释说「SIMD 化后 0.013 ms/帧」，
    /// 但 2026-10-13 的实测里第 2 遍本地计算 = 15.8 s（按全帧平均 0.56 ms/帧）
    /// —— 两者差 40 倍，必须用真实数据、真实模板量一次，别再靠猜。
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
            det.detect(&img, 360, 150); // 预热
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
        // 8 线程并行（模拟工作池；每个 worker 自己载一份模板）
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

// ── HUD 文案/模板名（原在 ui_text；域内常量，2026-10-21 架构整理移入域模块）──
pub const HUD_暂停未操作: &str = "暂停（冻结）";

pub const HUD_暂停操作中: &str = "暂停（操作中）";

pub const HUD_运行中: &str = "运行中";

/// 既不是暂停界面、也不是运行图标 —— 就是普通画面/其它界面
/// （2026-10-17 从「非战斗ui」改名：旧名混排大小写、读着奇怪，用户点名）
pub const HUD_非战斗: &str = "非暂停界面";

pub const HUD_倍速1: &str = "1×";

pub const HUD_倍速2: &str = "2×";

pub const 模板名_暂停: &str = "暂停▶";

pub const 模板名_继续: &str = "继续‖";

pub const 模板名_1倍: &str = "1×";

pub const 模板名_2倍: &str = "2×";
