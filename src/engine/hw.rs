//! 本机硬件识别（CPU / GPU 型号）+「分析硬件」档位。
//!
//! ## 为什么自己读注册表，而不是起 `wmic` / `reg.exe` / PowerShell
//!
//! 要在下拉里写「CPU · i9-14900HX」「GPU · RTX 4060」这种**带型号**的文案，
//! 就得先问系统本机是什么硬件。常见做法是起个查询进程，但那条路有三个坑：
//!
//! * **必须在 UI 线程外等**：一次进程创建 + 查询是 50~300 ms，
//!   放在首帧里就是肉眼可见的启动卡顿；
//! * **可能被安全软件拦**（本项目已经吃过一次「黑名单程序」的亏）；
//! * `wmic` 在新版 Windows 上**已经被移除**，`reg.exe` 的输出格式又要靠文本解析。
//!
//! 所以这里**直接调 Win32 注册表 API**（`advapi32.dll`，MSVC 工具链自带导入库，
//! 不引入任何 crate、不起任何进程）：
//!
//! | 要什么 | 从哪读 |
//! |---|---|
//! | CPU 营销名 | `HKLM\HARDWARE\DESCRIPTION\System\CentralProcessor\0` → `ProcessorNameString` |
//! | 显卡型号 | `HKLM\SYSTEM\CurrentControlSet\Control\Class\{4d36e968-…}` 下 `0000`/`0001`… → `DriverDesc` |
//!
//! 第二个键是「显示适配器」类的 GUID，每个数字子键对应一台适配器。
//! 实测本机三口子键：`Intel(R) UHD Graphics` / `NVIDIA GeForce RTX 4060 Laptop GPU`
//! / `GameViewer Virtual Display Adapter`（**虚拟显示器要滤掉**，见 [`是虚拟`]）。
//!
//! 只探一次，进程内 [`OnceLock`] 缓存。**读不到就退回空串**，
//! UI 只显示档位名（「CPU」/「GPU」），绝不因为读不到型号就让选项变灰。

use std::sync::OnceLock;

// ══════════════════════════ 硬件信息 ══════════════════════════

/// 本机探到的硬件型号（已清洗，可直接贴到 UI 上）
#[derive(Debug, Clone, Default)]
pub struct 硬件信息 {
    /// CPU 营销名（清洗后），如 `Intel Core i9-14900HX`；读不到 = 空串
    pub cpu: String,
    /// 显卡型号，**主 GPU（独显优先）排第一**；读不到 = 空
    pub gpu: Vec<String>,
}

static 缓存: OnceLock<硬件信息> = OnceLock::new();

/// 本机硬件（首次调用时探测，之后走缓存）
pub fn 硬件() -> &'static 硬件信息 {
    缓存.get_or_init(探测)
}

const CPU键: &str = r"HARDWARE\DESCRIPTION\System\CentralProcessor\0";
const 显示适配器类: &str =
    r"SYSTEM\CurrentControlSet\Control\Class\{4d36e968-e325-11ce-bfc1-08002be10318}";

fn 探测() -> 硬件信息 {
    let cpu = reg::取值(CPU键, "ProcessorNameString")
        .map(|s| 清洗(&s))
        .unwrap_or_default();

    let mut 候选: Vec<(u8, String)> = Vec::new();
    for 子 in reg::子键(显示适配器类) {
        // 只有 0000/0001/… 这种才是适配器；类键下还有 Properties/Configuration 等
        if 子.is_empty() || !子.chars().all(|c| c.is_ascii_digit()) {
            continue;
        }
        let Some(原名) = reg::取值(&format!("{显示适配器类}\\{子}"), "DriverDesc") else {
            continue;
        };
        let 名 = 清洗(&原名);
        if 名.is_empty() || 是虚拟(&名) {
            continue;
        }
        if 候选.iter().any(|(_, n)| *n == 名) {
            continue; // 同型号多口（比如双路 SLI）只留一份
        }
        候选.push((独显权重(&名), 名));
    }
    // 独显优先（RTX 4060 排在 Intel UHD 前面）
    候选.sort_by(|a, b| b.0.cmp(&a.0));

    硬件信息 {
        cpu,
        gpu: 候选.into_iter().map(|(_, n)| n).collect(),
    }
}

/// 把厂商话术洗掉：`Intel(R) Core(TM) i9-14900HX` → `Intel Core i9-14900HX`
fn 清洗(s: &str) -> String {
    let mut t = s
        .replace("(R)", "")
        .replace("(TM)", "")
        .replace("(C)", "")
        .replace('\u{00ae}', "") // ®
        .replace('\u{2122}', ""); // ™
    // 频率尾巴（` CPU @ 2.60GHz`）对「型号」没有信息量
    if let Some(i) = t.find(" CPU @") {
        t.truncate(i);
    }
    t.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// 虚拟/镜像适配器 —— 这些不是真显卡，摆在选项里只会让用户犯嘀咕
fn 是虚拟(名: &str) -> bool {
    const 关键词: [&str; 7] = [
        "Virtual",
        "Basic Display",
        "Basic Render",
        "Mirror",
        "Indirect",
        "Remote",
        "DameWare",
    ];
    关键词.iter().any(|k| 名.contains(k))
}

/// 独显权重 —— 只用来看谁该坐「主 GPU」那把椅子
fn 独显权重(名: &str) -> u8 {
    if 名.contains("NVIDIA") || 名.contains("GeForce") || 名.contains("Radeon") {
        3
    } else if 名.contains("AMD") || 名.contains("Arc") {
        2
    } else if 名.contains("Intel") {
        1
    } else {
        0
    }
}

/// 紧凑 CPU 名：`Intel Core i9-14900HX` → `i9-14900HX`
///
/// 下拉按钮只有百来像素宽，全称塞不下；真要看全名可以把鼠标停在这行上（浮层里给全称）。
pub fn 紧凑cpu() -> String {
    let 全 = &硬件().cpu;
    for 前 in ["Intel Core ", "Intel ", "AMD "] {
        if let Some(r) = 全.strip_prefix(前) {
            return r.to_owned();
        }
    }
    全.clone()
}

/// 紧凑 GPU 名：`NVIDIA GeForce RTX 4060 Laptop GPU` → `RTX 4060`
pub fn 紧凑gpu() -> String {
    let 全 = 第一gpu();
    let mut t = 全.clone();
    for 前 in ["NVIDIA GeForce ", "NVIDIA ", "AMD Radeon ", "AMD ", "Intel "] {
        if let Some(r) = t.strip_prefix(前) {
            t = r.to_owned();
            break;
        }
    }
    for 后 in [" Laptop GPU", " Laptop", " GPU"] {
        if let Some(r) = t.strip_suffix(后) {
            t = r.to_owned();
        }
    }
    t
}

/// 主 GPU 全名（独显优先）；没有就空串
pub fn 第一gpu() -> String {
    硬件().gpu.first().cloned().unwrap_or_default()
}

// ══════════════════════════ 分析硬件档位 ══════════════════════════

/// 分析（解码）阶段用谁解画面 —— **顺序即 UI 下标，别随便插**。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(dead_code)] // GPU / 混合 已移出界面表，但变体与解析逻辑保留（能力探测 + 测试仍覆盖）
pub enum 分析硬件 {
    CPU,
    /// ⚠️ **已从界面移除**（2026-10-11）：半长片实测 GPU 硬解 86.4 s vs CPU 44.1 s（慢 96%），
    /// 因为后续缩放/灰度是软件滤镜，帧要从显存拷回内存。变体保留是因为
    /// **「混合」的第 2 遍仍要走它**（见 `解析单档`）—— 只是用户不再能选。
    GPU,
    CUDA,
    /// **同时用两块硬件**：第 1 遍（帧差）走 CPU 软解、第 2 遍（HUD）走 GPU 硬解，
    /// 两条 ffmpeg 管道**并行**推进。详见 [`解析`]。
    混合,
}

/// 界面/CLI 可选的档位。
///
/// * `GPU` 档已移除（实测慢 96%，见枚举上的说明）。
/// * `混合` 档已移除（用户 2026-10-11 指示）—— 它的价值就是"两遍并行"，
///   而**两遍流水线**（`Cfg::流水线`，已默认开启）做得更好：
///   流水线让两遍重叠**且掩码精确**，混合档第 2 遍拿不到掩码、要全帧算 NCC。
/// * **`CUDA` 保留**（用户同日指示）—— 换机器 / 换 ffmpeg 后可能真的走硬件。
///
/// `--ahw` 下标：`0=CPU 1=CUDA`。
pub const 分析硬件表: [分析硬件; 2] = [
    分析硬件::CPU,
    分析硬件::CUDA,
];

// ⚠️ 关于**保留 CUDA 这一档**的实测事实（2026-10-11 GPU 熵解码专项实测）：
//
//   本机 ffmpeg 报 `cuvidCreateDecoder(...) failed → CUDA_ERROR_INVALID_VALUE`
//   然后**静默回退软解**并把片子解完 —— 逐字节验证：cuda / nvdec / 软解
//   三者输出 md5 **完全相同**。也就是说**在本机上，选 CUDA 等价于选 CPU**。
//
//   但仍然保留，理由：
//   ① 回退是「本机 + 本 ffmpeg 版本」的行为，换机器 / 换 ffmpeg 可能真的走硬件；
//   ② 选了没生效时日志会明写「CUDA 硬解我没做，本次按 CPU 跑」，不留黑；
//   ③ 保留着将来不用重新做 UI。
//
//   唯一真能用的硬解是 `d3d11va`（即 `GPU` 档），而它**慢 3.2 倍** —— 因为要裁
//   右上角那块 360×150 就必须把整帧从显存搬回内存
//   （1080p × 12000 帧 ≈ 37 GB PCIe 往返），搬回来的画面还得交给 NCC
//   单线程算。省下的熵解码时间早被搬运吃掉了 ⇒ `GPU` 档已移除。
//
//   枚举变体 `GPU` / `混合` **保留在代码里**（不再对外暴露），
//   这样 `解析()` 的能力探测逻辑与单元测试都还在，将来复用。
//
//   GPU 在本工具里唯一确定有效的地方是**导出的 NVENC 编码** ——
//   那是独立的硬件编码单元，与 CUDA/NVDEC 无关。

impl 分析硬件 {
    pub fn 短名(self) -> &'static str {
        match self {
            Self::CPU => "CPU",
            Self::GPU => "GPU",
            Self::CUDA => "CUDA",
            Self::混合 => "混合",
        }
    }

    /// 下拉里显示的名字：`CPU · i9-14900HX`（读不到型号就只留档位名）
    pub fn 显示名(self) -> String {
        match self {
            Self::CPU => 拼("CPU", 紧凑cpu()),
            Self::GPU => 拼("GPU", 紧凑gpu()),
            // ⚠️ 本机实测会**静默回退软解**（cuvidCreateDecoder 失败），
            //    所以直接写「我没做」（用户 2026-10-11 定的口径）——
            //    不写"暂不可用"，后者暗示换台机器就能用，
            //    实测是这台机器 + 这个 ffmpeg 的行为。
            Self::CUDA => "CUDA · 我没做".to_owned(),
            // 两块硬件的型号都塞进按钮太长了（132px 塞不下），
            // 型号写在下面这段说明里（点开下拉就看得见）。
            Self::混合 => "混合 · CPU+GPU".to_owned(),
        }
    }

    /// 浮层说明
    pub fn 说明(self) -> String {
        match self {
            Self::CPU => "\
用 CPU 软件解码
· 最稳，任何机器都能跑
· 本工具的分析链里有缩放+灰度两步软件滤镜，画面本来就要回内存，\
硬解省下的那点解码时间经常还不够来回拷贝的"
                .to_owned(),
            Self::GPU => "\
用显卡做 D3D11 硬解
· 解码丢给显卡，但滤镜仍在 CPU（画面要拷回内存）
· 选中后本喵会**先实测一帧**，过不了会自动退回 CPU 并记进日志
· ⚠️ 实测本机（1080p30 / 1806 帧）：CPU 20.6 s、GPU 22.7 s ——
  本工具的解码**不是**瓶颈（见「混合」那条里的耗时拆分），硬解往往看不到收益"
                .to_owned(),
            Self::CUDA => "\
用 CUDA 解码
· **我没做**：这条路径实测走不通（本机 ffmpeg 的 cuvidCreateDecoder 失败后
  会静默回退软解），现在选它等于按 CPU 跑
· 保留这一档是为了以后接上，不用重新改界面"
                .to_owned(),
            Self::混合 => {
                let c = 紧凑cpu();
                let g = 紧凑gpu();
                let c = if c.is_empty() { "（未探到型号）".to_owned() } else { c };
                let g = if g.is_empty() { "（未探到型号）".to_owned() } else { g };
                format!(
                    "\
两遍分给两块硬件，**同时**跑
· 第 1 遍（帧差）走 CPU 软解 · {c}
· 第 2 遍（HUD）走 GPU 硬解 · {g}
· ⚠️ 实测本机（1080p30 / 1806 帧）：① 帧差只用 1.5 s、② HUD 要 19.8 s，
  **HUD 那一遍占九成时间** —— 所以「把第 2 遍丢给显卡 + 两遍并行」的总时长只是持平
  （瓶颈是 HUD 的定点匹配计算，不是解码；两遍的耗时之和 20.8 s ≈ 总时长 19.9 s）
· ⚠️ 跳帧间隔 > 0 时这档**可能更慢**：并行拿不到第 1 遍的「已分析掩码」，
  HUD 只能逐帧全算（串行时它会跳过没分析的帧）
· 硬解与软解万一差帧 → 整份 HUD 作废（退回「只看冻结」），绝不带着错位的识别往下走"
                )
            }
        }
    }
}

fn 拼(档: &str, 型: String) -> String {
    if 型.is_empty() {
        档.to_owned()
    } else {
        format!("{档} · {型}")
    }
}

// ══════════════════════════ CPU 线程预算 ══════════════════════════

/// 逻辑处理器数（就是 Windows 任务管理器里的「逻辑处理器」）。
///
/// ⚠️ 用**逻辑**数而不是物理核数：ffmpeg 的 `-threads` 数的也是逻辑线程，
/// 两边口径必须一致，否则用户按"我 24 核"填 20、实际只用了 20/32 会很困惑。
pub fn 逻辑线程数() -> usize {
    std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(4)
}

/// CPU 线程上限 —— 逻辑线程 − 4（给系统与游戏本身留 4 个），下限 1。
///
/// ⚠️ **限制代码保留，但不再作为默认值**（2026-10-11）。
/// 实测本机分析时 CPU 只用到 ~50%，白留 4 个核是浪费；现在默认走 [`全部线程`]。
/// 要给游戏让路，把「CPU 线程」调回这个值即可（UI 的范围就是 1..=逻辑线程数）。
pub fn 线程上限() -> usize {
    逻辑线程数().saturating_sub(4).max(1)
}

/// 全部逻辑线程，**一个不留** —— 2026-10-11 起的默认。
pub fn 全部线程() -> usize {
    逻辑线程数()
}

/// 第 2 遍（NCC）工作池的**默认线程数** = 逻辑线程 / 8，钳到 3~6。
///
/// ## 为什么是这么小的一个数（2026-10-11 全档扫描实测）
///
/// 池 0..12 全档实测（57327 帧 / n=0 / 软解 32，指标 = HUD 遍耗时）：
///
/// ```text
/// 池0 51.3s  池1 53.4s  池2 40.3s  池3 31.9s  池4 33.3s
/// 池5 33.0s  池6 33.0s  池8 32.9s  池12 32.1s
/// ```
///
/// **池 3 起完全横盘** —— 不是「甜点是 4」，而是：
///
/// ```text
/// T(W) = max( 解码地板 36.3s ,  NCC串行 38.9s / W )
/// ```
///
/// 两个分量**量级相同**，交点在 `W ≈ 38.9/36.3 ≈ 1.1` 附近，
/// 加上流水线启动/队列开销，实测交点在 2~3。
/// 再往上 NCC 掉得再快，端到端也不动 —— **加线程只是把算力丢进一个已经不是瓶颈的段**。
///
/// 顺带一条实证：**池 1 比池 0 还慢**（53.4 vs 51.3）。`scan_hud_池` 里有
/// `线程数.max(2)`，且每多一个 worker 就多一次 `Detector::load()` 与队列争用 ——
/// 所以 <2 绝不该开。
///
/// 上限取 6 而不是 32：地板就在那里，给再大也只是让池和 ffmpeg 抢同一份 CPU。
/// ⚠️ **2026-10-11 起默认改为 0（关）**：NCC SIMD 化之后，工作池**实测已无收益**。
///
/// SIMD 前：单线程 0.67 ms/帧 → 池 4 能把 HUD 段从 55.3 s 压到 33.8 s（1.64×）。
/// SIMD 后：单线程 **0.013 ms/帧**（约 50×），NCC 那段已便宜到不值得并行 ——
/// 实测池 0 / 2 / 4 的总墙钟是 46.4 / 46.8 / 46.3 s，**完全无差别**。
///
/// 池开着的唯一好处是"在解码吃不满核的机器上可能有用"，所以**代码与 UI 都保留**。
pub fn 默认池() -> usize {
    0
}

/// 默认线程数 = **全部逻辑线程**（不再自动留 4 个核）。
pub fn 默认线程() -> usize {
    全部线程()
}

// ══════════════════════════ 解码参数解析 ══════════════════════════

/// 一次分析的解码方案：要给 ffmpeg 追加的参数 + 实际落在哪一档 + 备注
pub struct 解码方案 {
    /// 追加在 `-i` **之前**的参数（`-hwaccel d3d11va` 之类），没有就是空
    pub 参数: Vec<String>,
    /// 备注（回退原因等），`None` = 就是要的就是它，没什么好说的
    pub 备注: Option<String>,
}

/// [`解析`] 的结果：单档（两遍用同一套参数）或混合（两遍各一套、并行跑）。
pub enum 方案 {
    单(解码方案),
    混合 { 帧差: 解码方案, hud: 解码方案 },
}

impl 方案 {
    /// 日志备注：混合时把两条备注并起来（都没话说就是 `None`）
    pub fn 备注(&self) -> Option<String> {
        match self {
            Self::单(m) => m.备注.clone(),
            Self::混合 { 帧差, hud } => match (&帧差.备注, &hud.备注) {
                (None, None) => None,
                (a, b) => Some(
                    [a.as_deref(), b.as_deref()]
                        .into_iter()
                        .flatten()
                        .collect::<Vec<_>>()
                        .join("；"),
                ),
            },
        }
    }

    /// 是不是混合档（决定要不要并行开两条管道）
    pub fn 是混合(&self) -> bool {
        matches!(self, Self::混合 { .. })
    }

    /// (第 1 遍参数, 第 2 遍参数)。单档就是同一套给两遍。
    pub fn 两遍参数(&self) -> (Vec<String>, Vec<String>) {
        match self {
            Self::单(m) => (m.参数.clone(), m.参数.clone()),
            Self::混合 { 帧差, hud } => (帧差.参数.clone(), hud.参数.clone()),
        }
    }
}

/// 把 UI 档位解析成真正可用的 ffmpeg 参数。
///
/// * `CPU` → 空参数（ffmpeg 默认软解），**从来没出过问题的那条路**。
/// * `GPU` → `-hwaccel d3d11va`，但要过**两道关**：
///   ① `ffmpeg -hwaccels` 里得有 `d3d11va`（能力核查，同 `ffmpeg_setup` 的思路）；
///   ② 拿当前这条视频**实测一帧**，确实吐出一个完整帧才算数。
///   任何一关不过 → 静默回退 CPU，并写明原因。
/// * `CUDA` → **按用户要求暂时路由到 CPU**（返回空参数 + 备注）。
///   之所以先不上：这条路径没实测过，宁可按已知可用的那条跑。
/// * `混合` → 见 [`解析混合`]。
pub fn 解析(档: 分析硬件, ffmpeg: &str, video: &str) -> 方案 {
    match 档 {
        分析硬件::混合 => 解析混合(ffmpeg, video),
        单 => 方案::单(解析单档(单, ffmpeg, video)),
    }
}

fn 解析单档(档: 分析硬件, ffmpeg: &str, video: &str) -> 解码方案 {
    match 档 {
        分析硬件::CPU | 分析硬件::混合 => 解码方案 {
            参数: Vec::new(),
            备注: None,
        },
        分析硬件::CUDA => 解码方案 {
            参数: Vec::new(),
            备注: Some("CUDA 硬解我没做，本次按 CPU 跑".to_owned()),
        },
        分析硬件::GPU => {
            if !支持硬解(ffmpeg, "d3d11va") {
                return 解码方案 {
                    参数: Vec::new(),
                    备注: Some("这个 ffmpeg 不带 d3d11va，本次按 CPU 跑".to_owned()),
                };
            }
            let 参 = vec!["-hwaccel".to_owned(), "d3d11va".to_owned()];
            if 实测一帧(ffmpeg, video, &参) {
                解码方案 {
                    参数: 参,
                    备注: None,
                }
            } else {
                解码方案 {
                    参数: Vec::new(),
                    备注: Some("D3D11 硬解在这条视频上解不出帧，本次按 CPU 跑".to_owned()),
                }
            }
        }
    }
}

/// 混合档：第 1 遍（帧差）走 **CPU 软解**、第 2 遍（HUD）走 **GPU 硬解**。
///
/// ## 为什么这么分
///
/// 第 1 遍的瓶颈是"整幅缩到 400×225"（CPU 的 swscale，占了整遍的大头），
/// 第 2 遍只裁右上角一小块、但要在**原生分辨率**上读（解码数据量一样大）。
/// 把解码那半交给显卡、把缩放那半留在 CPU，两块硬件各干一段 ——
/// 用户要的正是"同时用 CPU/GPU"，而不是让其中一块全程闲着。
///
/// ## GPU 那半上不了怎么办
///
/// 走 `解析单档(GPU)` 的同一套核查（`-hwaccels` + 实测一帧）。
/// 不过关就**整档退回两遍都走 CPU**，并把原因写进备注 —— 绝不半硬半软地硬撑。
fn 解析混合(ffmpeg: &str, video: &str) -> 方案 {
    let gpu = 解析单档(分析硬件::GPU, ffmpeg, video);
    if gpu.参数.is_empty() {
        return 方案::单(解码方案 {
            参数: Vec::new(),
            备注: Some(format!(
                "混合档的第二路要 D3D11 硬解，但这台机器上不了（{}）→ 两遍都按 CPU 跑",
                gpu.备注.unwrap_or_else(|| "原因未知".to_owned())
            )),
        });
    }
    方案::混合 {
        帧差: 解码方案 {
            参数: Vec::new(),
            备注: None,
        },
        hud: gpu,
    }
}

/// `ffmpeg -hwaccels` 里有没有这一项（结果缓存，一次分析只跑一次）。
fn 支持硬解(ffmpeg: &str, 名: &str) -> bool {
    static 记: OnceLock<Vec<String>> = OnceLock::new();
    let 表 = 记.get_or_init(|| {
        let out = std::process::Command::new(ffmpeg)
            .args(["-hide_banner", "-nostdin", "-hwaccels"])
            .output();
        match out {
            // 输出形如：
            //   Hardware acceleration methods:
            //   cuda
            //   d3d11va
            Ok(o) => String::from_utf8_lossy(&o.stdout)
                .lines()
                .map(|l| l.trim().to_owned())
                .collect(),
            Err(_) => Vec::new(),
        }
    });
    // ⚠️ 必须**整行相等**：`d3d11va` 与 `d3d12va` 是两条不同的记录，
    //    用 `contains` 判断会互相串（就像 Edge 那份 ffmpeg.dll 的教训：
    //    只看"有没有"不看"是不是"，最后拿到一个能力残缺的东西）。
    表.iter().any(|l| l == 名)
}

/// 拿一小段真实视频试解码一帧 —— 出得来完整一帧才算硬解可用。
///
/// 用 `-frames:v 1` + 与第 1 遍完全相同的滤镜链（缩到 400×225 灰度），
/// 这样"能出帧"这个结论对后续两遍扫描直接有效。
fn 实测一帧(ffmpeg: &str, video: &str, 参: &[String]) -> bool {
    let mut 全: Vec<String> = vec!["-hide_banner".into(), "-loglevel".into(), "error".into()];
    全.extend(参.iter().cloned());
    全.extend([
        "-nostdin".to_owned(),
        "-i".to_owned(),
        video.to_owned(),
        "-frames:v".to_owned(),
        "1".to_owned(),
        "-vf".to_owned(),
        crate::engine::decode::VF_SMALL.to_owned(),
        "-f".to_owned(),
        "rawvideo".to_owned(),
        "-pix_fmt".to_owned(),
        "gray".to_owned(),
        "-".to_owned(),
    ]);
    match std::process::Command::new(ffmpeg).args(&全).output() {
        // 一帧灰度图的字节数必须**刚好**是 PROC_W×PROC_H，短一截就是没解全
        Ok(o) => o.status.success() && o.stdout.len() == crate::engine::PX,
        Err(_) => false,
    }
}

// ══════════════════════════ 注册表 ══════════════════════════

#[cfg(windows)]
mod reg {
    use std::ffi::c_void;

    type HKEY = *mut c_void;
    type LPCWSTR = *const u16;

    /// `HKEY_LOCAL_MACHINE` 的句柄值（系统预定义句柄，见 winreg.h）
    const HKEY_LOCAL_MACHINE: usize = 0x8000_0002;
    const KEY_READ: u32 = 0x2_0019; // KEY_QUERY_VALUE | KEY_ENUMERATE_SUB_KEYS | KEY_NOTIFY
    const ERROR_SUCCESS: u32 = 0;

    #[link(name = "advapi32")]
    extern "system" {
        fn RegOpenKeyExW(
            hkey: HKEY,
            sub: LPCWSTR,
            options: u32,
            sam: u32,
            out: *mut HKEY,
        ) -> u32;
        fn RegQueryValueExW(
            hkey: HKEY,
            name: LPCWSTR,
            reserved: *const u32,
            ty: *mut u32,
            data: *mut u8,
            len: *mut u32,
        ) -> u32;
        fn RegEnumKeyExW(
            hkey: HKEY,
            index: u32,
            name: *mut u16,
            name_len: *mut u32,
            reserved: *const u32,
            class: *mut u16,
            class_len: *mut u32,
            written: *mut c_void,
        ) -> u32;
        fn RegCloseKey(hkey: HKEY) -> u32;
    }

    fn 宽(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    /// 打开 `HKLM\<路径>` 的子键；拿到就交给 `f`，**无论成功与否都会关掉句柄**。
    fn 用子键<T>(路径: &str, f: impl FnOnce(HKEY) -> T) -> Option<T> {
        let 键 = 宽(路径);
        let mut h: HKEY = std::ptr::null_mut();
        // SAFETY: 传进去的都是合法指针；句柄在下面统一关闭。
        let r = unsafe {
            RegOpenKeyExW(
                HKEY_LOCAL_MACHINE as HKEY,
                键.as_ptr(),
                0,
                KEY_READ,
                &mut h,
            )
        };
        if r != ERROR_SUCCESS || h.is_null() {
            return None;
        }
        let v = f(h);
        unsafe { RegCloseKey(h) };
        Some(v)
    }

    /// 读一个字符串值（REG_SZ / REG_EXPAND_SZ 都按 UTF-16 处理）
    pub fn 取值(路径: &str, 名: &str) -> Option<String> {
        用子键(路径, |h| {
            let 值名 = 宽(名);
            let mut 类: u32 = 0;
            let mut 长: u32 = 0;
            // 先问长度
            let r = unsafe {
                RegQueryValueExW(
                    h,
                    值名.as_ptr(),
                    std::ptr::null(),
                    &mut 类,
                    std::ptr::null_mut(),
                    &mut 长,
                )
            };
            if r != ERROR_SUCCESS || 长 == 0 {
                return None;
            }
            let mut buf = vec![0u8; 长 as usize];
            let r = unsafe {
                RegQueryValueExW(
                    h,
                    值名.as_ptr(),
                    std::ptr::null(),
                    &mut 类,
                    buf.as_mut_ptr(),
                    &mut 长,
                )
            };
            if r != ERROR_SUCCESS {
                return None;
            }
            let 字: Vec<u16> = buf
                .chunks_exact(2)
                .map(|c| u16::from_le_bytes([c[0], c[1]]))
                .collect();
            let s = String::from_utf16_lossy(&字);
            let s = s.trim_end_matches('\0').trim();
            if s.is_empty() {
                None
            } else {
                Some(s.to_owned())
            }
        })
        .flatten()
    }

    /// 列出一级子键名
    pub fn 子键(路径: &str) -> Vec<String> {
        用子键(路径, |h| {
            let mut 出 = Vec::new();
            let mut buf = vec![0u16; 256];
            let mut i: u32 = 0;
            loop {
                let mut 长: u32 = buf.len() as u32;
                let r = unsafe {
                    RegEnumKeyExW(
                        h,
                        i,
                        buf.as_mut_ptr(),
                        &mut 长,
                        std::ptr::null(),
                        std::ptr::null_mut(),
                        std::ptr::null_mut(),
                        std::ptr::null_mut(),
                    )
                };
                if r != ERROR_SUCCESS {
                    break;
                }
                i += 1;
                出.push(String::from_utf16_lossy(&buf[..长 as usize]));
            }
            出
        })
        .unwrap_or_default()
    }
}

#[cfg(not(windows))]
mod reg {
    pub fn 取值(_路径: &str, _名: &str) -> Option<String> {
        None
    }
    pub fn 子键(_路径: &str) -> Vec<String> {
        Vec::new()
    }
}

/// 无头自检入口：`zanting-miao --hw` 打印探到的硬件（**不加载图形界面**）
pub fn 打印() {
    let h = 硬件();
    println!("CPU = {}", if h.cpu.is_empty() { "（读不到）" } else { &h.cpu });
    if h.gpu.is_empty() {
        println!("GPU = （读不到）");
    } else {
        for (i, g) in h.gpu.iter().enumerate() {
            println!("GPU{} = {}", i, g);
        }
    }
    for 档 in 分析硬件表 {
        println!("  {} → {}", 档.短名(), 档.显示名());
    }
    println!("—— NCC 计算硬件 ——");
    for 档 in crate::engine::hud::计算硬件::表 {
        println!(
            "  {} → {}（就绪：{}）",
            档.短名(),
            档.显示名(),
            if 档.就绪() { "是" } else { "否" }
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 清洗_去掉厂商话术与频率尾巴() {
        assert_eq!(清洗("Intel(R) Core(TM) i9-14900HX"), "Intel Core i9-14900HX");
        assert_eq!(
            清洗("Intel(R) Core(TM) i7-9750H CPU @ 2.60GHz"),
            "Intel Core i7-9750H"
        );
        assert_eq!(清洗("  NVIDIA   GeForce  RTX 4060 "), "NVIDIA GeForce RTX 4060");
    }

    #[test]
    fn 虚拟适配器要被滤掉() {
        // 本机真实存在这三口（实测），第三口必须滤掉
        assert!(!是虚拟("Intel(R) UHD Graphics"));
        assert!(!是虚拟("NVIDIA GeForce RTX 4060 Laptop GPU"));
        assert!(是虚拟("GameViewer Virtual Display Adapter"));
        assert!(是虚拟("Microsoft Basic Render Driver"));
    }

    #[test]
    fn 独显排在集显前面() {
        assert!(独显权重("NVIDIA GeForce RTX 4060 Laptop GPU") > 独显权重("Intel(R) UHD Graphics"));
    }

    /// 取单档方案（测试里用；混合档要走 `方案::混合` 分支）
    fn 单档参数(档: 分析硬件, ffmpeg: &str, video: &str) -> (Vec<String>, Option<String>) {
        let s = 解析(档, ffmpeg, video);
        assert!(!s.是混合(), "这个档不该解析成混合");
        let (a, b) = s.两遍参数();
        assert_eq!(a, b, "单档的两遍参数必须一致");
        (a, s.备注())
    }

    #[test]
    fn cuda_暂时路由到_cpu() {
        // 用户要求：CUDA 还没实测通过，先按 CPU 跑 —— 但必须**留下原因**
        let (参, 备注) = 单档参数(分析硬件::CUDA, "不存在的ffmpeg.exe", "不存在的视频.mp4");
        assert!(参.is_empty(), "CUDA 现在不该给任何硬解参数");
        assert!(备注.is_some(), "回退原因必须写出来，不能静默换档");

        // CPU 就是 CPU，不需要任何辩解
        let (参, 备注) = 单档参数(分析硬件::CPU, "不存在的ffmpeg.exe", "不存在的视频.mp4");
        assert!(参.is_empty());
        assert!(备注.is_none());
    }

    /// GPU 档在 ffmpeg 不存在时必须**优雅回退**，而不是给出半截参数
    #[test]
    fn gpu_在能力不足时回退() {
        let (参, 备注) = 单档参数(分析硬件::GPU, "不存在的ffmpeg.exe", "不存在的视频.mp4");
        assert!(参.is_empty());
        assert!(备注.is_some());
    }

    /// 混合档要的是「第 1 遍 CPU、第 2 遍 GPU」两套参数；
    /// GPU 上不了时必须**整档退回单 CPU**（不能半硬半软地硬撑）。
    #[test]
    fn 混合档两遍参数分开且可整档回退() {
        let s = 解析(分析硬件::混合, "不存在的ffmpeg.exe", "不存在的视频.mp4");
        // 这台机器上"不存在的 ffmpeg"过不了 D3D11 那两个核查 → 整档回退
        assert!(!s.是混合(), "GPU 不可用时混合档必须退回单档");
        let (a, b) = s.两遍参数();
        assert!(a.is_empty() && b.is_empty(), "回退后两遍都该是软解");
        assert!(s.备注().is_some(), "回退原因要写清楚");
    }

    #[test]
    fn 线程上限留四个给系统且至少为一() {
        // 这里断言的是**规则**（-4、下限 1），不是本机具体数字
        let n = 逻辑线程数();
        let 上 = 线程上限();
        assert!(上 >= 1, "上限不能是 0");
        assert!(上 <= n, "上限不能超过逻辑线程");
        if n > 4 {
            assert_eq!(上, n - 4, "正常机器上就是 逻辑线程 − 4");
        }
    }

    /// 默认给满全部逻辑线程（2026-10-11 起）——
    /// 「留 4 个核」的规则仍在 [`线程上限`] 里，只是不再当默认值。
    #[test]
    fn 默认线程给满全部逻辑线程() {
        let n = 逻辑线程数();
        assert_eq!(全部线程(), n, "全部线程 = 逻辑线程数，一个不留");
        assert_eq!(默认线程(), n, "默认值就是全部线程");
        // 限制代码仍然在（只是不默认）：给游戏让路时用得上
        if n > 4 {
            assert_eq!(线程上限(), n - 4, "限制规则 -4 仍然保留");
        }
    }
}
