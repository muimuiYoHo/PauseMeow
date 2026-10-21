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
    缓存.get_or_init(探测硬件)
}

const CPU键: &str = r"HARDWARE\DESCRIPTION\System\CentralProcessor\0";
const 显示适配器类: &str =
    r"SYSTEM\CurrentControlSet\Control\Class\{4d36e968-e325-11ce-bfc1-08002be10318}";

fn 探测硬件() -> 硬件信息 {
    let cpu = reg::读取注册表值(CPU键, "ProcessorNameString")
        .map(|s| 清洗名称(&s))
        .unwrap_or_default();

    let mut 候选: Vec<(u8, String)> = Vec::new();
    for 子 in reg::读取子键(显示适配器类) {
        // 只有 0000/0001/… 这种才是适配器；类键下还有 Properties/Configuration 等
        if 子.is_empty() || !子.chars().all(|c| c.is_ascii_digit()) {
            continue;
        }
        let Some(原名) = reg::读取注册表值(&format!("{显示适配器类}\\{子}"), "DriverDesc") else {
            continue;
        };
        let 名 = 清洗名称(&原名);
        if 名.is_empty() || 判断是否虚拟(&名) {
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
fn 清洗名称(s: &str) -> String {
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
fn 判断是否虚拟(名: &str) -> bool {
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

// ══════════════════════════ 冻结分析的硬件档位 ══════════════════════════
//
// 2026-10-12：按用户要求把原来的「冻结计算硬件」**拆成两个独立下拉** ——
//   · **冻结分析解码硬件**：谁把 H.264 解成像素帧
//   · **冻结分析计算硬件**：谁做缩放（帧差本身极便宜，不是瓶颈）
//
// 拆的理由：原来一个下拉同时决定「解码参数」和「滤镜链」，名字却叫「计算」，
// 名不副实；而且拆开后两者可以各自单独对比。

/// **冻结分析的解码硬件** —— 谁把 H.264 解成像素帧。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum 解码硬件 {
    /// 软件解码（ffmpeg 默认）。**实测最快**：本机 i9-14900HX 上 1204 帧/秒。
    CPU,
    /// NVIDIA NVDEC 硬解。
    ///
    /// ⚠️ 2026-10-12 实测：**比 CPU 软解慢 32%**（912 vs 1204 帧/秒）。
    /// 原因是架构性的 —— H.264 的 CABAC 熵解码本身串行，但**帧与帧之间**可并行；
    /// 32 核 CPU 能同时解多帧，而 NVDEC 是**单个固定功能单元**：
    /// 开 1/2/4 个进程实测 20013 / 19872 / 20044 ms，纹丝不动。
    ///
    /// 保留这一档是为了**换显卡 / 换 ffmpeg 构建后能一键对比** —— 不删，但默认不推荐。
    CUDA,
}

/// **冻结分析的计算硬件** —— 谁做缩放。
///
/// 这里的「计算」指第 1 遍里除解码之外唯一的活：把 1080p 缩到 400×225。
/// （帧差本身极便宜，600 秒素材 <1 s。）
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum 计算硬件 {
    /// CPU 的 swscale，`flags=area`（降采样专用快速算法）。600 秒素材仅 **0.81 s**。
    CPU,
    /// GPU 的 `scale_cuda`。**要求帧留在显存** ⇒ 解码也必须是 CUDA，否则不可用。
    CUDA,
}

/// 界面/CLI 可选的档位（**顺序即 UI 下标，别随便插**）。
pub const 解码硬件表: [解码硬件; 2] = [解码硬件::CPU, 解码硬件::CUDA];
pub const 计算硬件表: [计算硬件; 2] = [计算硬件::CPU, 计算硬件::CUDA];

impl 解码硬件 {
    pub fn 取短名(self) -> &'static str {
        match self {
            Self::CPU => "CPU",
            Self::CUDA => "CUDA",
        }
    }

    /// 下拉里显示的名字：`CPU · i9-14900HX`（读不到型号就只留档位名）
    pub fn 取显示名(self) -> String {
        match self {
            Self::CPU => 拼装参数("CPU", 紧凑cpu()),
            Self::CUDA => 拼装参数("CUDA", 紧凑gpu()),
        }
    }

    /// 浮层说明
    pub fn 取说明(self) -> String {
        match self {
            Self::CPU => "\
用 CPU 软件解码

· **实测最快**：本机 1204 帧/秒（1080p H.264 / 600 秒素材 14949 ms）
· 32 个核能**同时解多帧**（H.264 的帧间并行）—— 这正是它赢过显卡的原因"
                .to_owned(),
            Self::CUDA => "\
用显卡的 NVDEC 解码（`-hwaccel cuda -hwaccel_output_format cuda`）

· 帧留在显存，好让「计算」那一档能用 `scale_cuda` 接着做
· ⚠️ 2026-10-12 实测：**解码本身比 CPU 慢 32%**（912 vs 1204 帧/秒）
  —— 架构性的原因：CABAC 熵解码串行 + NVDEC 只有**一个**固定功能单元
  （开 1/2/4 个进程实测 20013 / 19872 / 20044 ms，完全不变）
· 而且解码单元已经 **99% 满负荷**，没有余量
· ⚠️ 与「合并链 / 并行分段数」不兼容 —— 选它会退回旧两遍结构（更慢）
· 留着是为了换显卡 / 换 ffmpeg 构建后能一键对比"
                .to_owned(),
        }
    }
}

impl 计算硬件 {
    pub fn 取短名(self) -> &'static str {
        match self {
            Self::CPU => "CPU",
            Self::CUDA => "CUDA",
        }
    }

    pub fn 取显示名(self) -> String {
        match self {
            Self::CPU => 拼装参数("CPU", 紧凑cpu()),
            Self::CUDA => 拼装参数("CUDA", 紧凑gpu()),
        }
    }

    pub fn 取说明(self) -> String {
        match self {
            Self::CPU => "\
用 CPU 做缩放（`scale=400:225:flags=area+accurate_rnd`）

· `flags=area` 是**降采样专用**的快速算法，`accurate_rnd` 保证与 GPU 混合段同语义；
  合计几乎免费：600 秒素材实测只占 **0.81 s**（同素材纯解码要 14.9 s）"
                .to_owned(),
            Self::CUDA => "\
用显卡做缩放（`scale_cuda=400:225`）

· 需要帧留在显存 ⇒ **解码那一档必须是 CUDA**（选了 CPU 会自动帮你切过去）
· 收益来自「把缩放搬上 GPU」而不是解码：单跑第 1 遍快 21%
· ⚠️ 但端到端实测**反而慢 22%**（CPU 47.6 / 53.2 s vs CUDA 60.8 / 61.2 s）——
  两遍并行时显存往返 + 同步 + nv12→gray 转换把收益吃了回去
· 所以现在**不推荐开**，留着等换机器 / 换 ffmpeg"
                .to_owned(),
        }
    }
}

fn 拼装参数(档: &str, 型: String) -> String {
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
/// ⚠️ **2026-10-11 起默认改为 0（关）**——但更新一下理由，旧数据有误：
///
/// ⚠️ **2026-10-13 实测更正**（`hud::simd_tests::bench_detect`，真实 HUD 帧 +
///    真实模板组）：单次 `detect` = **0.78 ms**（4 探针 × 9×9 位置 ≈ 324 次 NCC），
///    不是这里曾写的 0.013 ms —— 旧数字在真实数据上**不可复现**（差 60×）。
///    以本测试集（28432 帧、skip=2 ≈ 1/3 采样）计，NCC 全片约 **7.4 s 单线程**，
///    是真实成本；8 线程并行实测 **6.0×** 加速（0.13 ms/次），池化收益是实在的。
///
/// 为什么默认仍关：当前「两遍」结构下 NCC 与解码本就串行/重叠（解码 ~15s 是
/// 大头），池化省下的时间落不到关键路径上（与 2026-10-11 的墙钟实测吻合）。
/// ⚠️ 未来若结构改变（如「单遍双输出合并链」），本开关必须重新评估 ——
///    别再照着「0.013 ms」的旧数字想当然。
///
/// 池开着的唯一好处是"在解码吃不满核的机器上可能有用"，所以**代码与 UI 都保留**。
pub fn 默认池() -> usize {
    0
}

/// 合并链 NCC 工作池的**自动**线程数（`工作池 = 0` 时生效）：
/// 每 4 个 CPU 线程配 1 个 worker，下限 2、上限 8。
///
/// 依据（2026-10-13 实测）：NCC ≈ 1.17 ms/次 × 10246 次 ≈ 12 s CPU 时间，
/// 是合并链消费侧的绝对大头；8 线程池把它完全隐藏进解码等待
/// （总时长 17.0 → **15.9 s**，踩到纯解码骨架速度，NCC 归零成本）。
pub fn 自动池线程(cpu线程: usize) -> usize {
    (cpu线程 / 4).clamp(2, 8)
}

/// 默认线程数 = **全部逻辑线程**（不再自动留 4 个核）。
pub fn 默认线程() -> usize {
    全部线程()
}

// ══════════════════════════ 解码参数解析 ══════════════════════════

/// 第 1 遍（冻结判定）最终要用的东西 + **实际**落在哪一档。
pub struct 解码方案 {
    /// 追加在 `-i` **之前**的输入参数（`-hwaccel cuda` 等），纯 CPU 时为空
    pub 参数: Vec<String>,
    /// 第 1 遍的 `-vf`
    pub 滤镜: String,
    /// **实际生效**的解码档位（可能因协同/回退与用户所选不同）
    pub 实际解码: 解码硬件,
    /// **实际生效**的计算档位
    pub 实际计算: 计算硬件,
    /// 备注（协同 / 回退的原因）。`None` = 就是要的那个，没什么好说的
    pub 备注: Option<String>,
}

/// 计算档 = CUDA 时第 1 遍用的滤镜链。
///
/// 关键：**解码输出必须留在显存**（靠 `-hwaccel_output_format cuda`），
/// 这样 `scale_cuda` 才接得上，缩完的 400×225 才回内存（90 KB/帧）。
/// 若不给 `output_format`，ffmpeg 会把**整帧 1080p（3 MB）**搬回内存再缩
/// —— 这正是 2026-10-11 那轮「硬解更慢」的真正原因（多了 33× 的 PCIe 流量）。
///
/// ⚠️ `hwdownload` **只接受 `nv12`**，不接受 `gray`/`yuv420p`
/// （会报 `Invalid output format … for hwframe download`），
/// 所以灰度转换只能放在它**之后**，在 400×225 的小帧上做。
pub const 帧差滤镜_CUDA: &str = "scale_cuda=400:225,hwdownload,format=nv12,format=gray";

/// 只用 GPU 解码、缩放仍留给 CPU 时的滤镜链。
///
/// 这是「我只想换解码、不想动计算」的组合：先 `hwdownload` 把帧拿回内存，
/// 再用 GPU 解码后仍留在显存的实际格式 `nv12` 去缩。
///
/// ⚠️ `accurate_rnd` 与 [`crate::engine::decode::VF_SMALL`] 同步——
/// 帧差图在任何链上都必须是同一套语义（GPU 混合/模式对照的前提）。
pub const 帧差滤镜_仅解码CUDA: &str =
    "hwdownload,format=nv12,scale=400:225:flags=area+accurate_rnd,format=gray";

/// 把两个档位解析成真正可用的 ffmpeg 参数。
///
/// ## 协同规则（用户只选两格，这里有四格）
///
/// | 解码 | 计算 | 结果 |
/// |---|---|---|
/// | CPU | CPU | 纯软解 + CPU 缩放（默认，最稳） |
/// | CPU | **CUDA** | **不成立** —— `scale_cuda` 要显存帧，自动把解码也切 CUDA 并注明 |
/// | **CUDA** | CPU | 可行：`hwdownload` 后 CPU 缩（「只换解码、不换计算」的组合） |
/// | **CUDA** | **CUDA** | 全程显存（实测端到端反而慢，见 `计算硬件::说明`） |
///
/// ## 两道能力核查 + 一次实测
///
/// `-hwaccels` / `-filters` 查能力，再拿**当前这条视频实测一帧**。
/// 任何一关不过就回退 CPU 并写明原因 —— **绝不静默换档**。
pub fn 解析方案(解码: 解码硬件, 计算: 计算硬件, ffmpeg: &str, video: &str) -> 解码方案 {
    let mut 备注: Vec<String> = Vec::new();
    let mut 实解 = 解码;
    let mut 实算 = 计算;

    // ① 协同：GPU 缩放要帧留在显存，解码必须一起上
    if 实算 == 计算硬件::CUDA && 实解 == 解码硬件::CPU {
        实解 = 解码硬件::CUDA;
        备注.push("「GPU 缩放」需要帧留在显存，解码已一并切到 CUDA".to_owned());
    }

    // ② 解码能力核查
    if 实解 == 解码硬件::CUDA && !支持硬解(ffmpeg, "cuda") {
        实解 = 解码硬件::CPU;
        备注.push("这个 ffmpeg 不带 cuda 硬解".to_owned());
    }

    // ③ 计算能力核查
    if 实算 == 计算硬件::CUDA
        && (!支持滤镜(ffmpeg, "scale_cuda") || !支持滤镜(ffmpeg, "hwdownload"))
    {
        实算 = 计算硬件::CPU;
        备注.push("这个 ffmpeg 没编 CUDA 滤镜（要 scale_cuda + hwdownload）".to_owned());
    }

    // ④ 组装（走到这里不会再出现「CPU 解码 + CUDA 计算」那种不成立的组合）
    let 参数: Vec<String> = if 实解 == 解码硬件::CUDA {
        vec![
            "-hwaccel".to_owned(),
            "cuda".to_owned(),
            "-hwaccel_output_format".to_owned(),
            "cuda".to_owned(),
        ]
    } else {
        Vec::new()
    };
    let 滤镜 = if 实解 == 解码硬件::CUDA {
        if 实算 == 计算硬件::CUDA {
            帧差滤镜_CUDA
        } else {
            帧差滤镜_仅解码CUDA
        }
    } else {
        crate::engine::decode::VF_SMALL
    }
    .to_owned();

    // ⑤ 实测一帧：参数对不对、驱动能不能用，跑一下最实在
    if 实解 == 解码硬件::CUDA && !实测一帧(ffmpeg, video, &参数, &滤镜) {
        备注.push("CUDA 在这条视频 + 这条滤镜链上解不出帧".to_owned());
        return 解码方案 {
            参数: Vec::new(),
            滤镜: crate::engine::decode::VF_SMALL.to_owned(),
            实际解码: 解码硬件::CPU,
            实际计算: 计算硬件::CPU,
            备注: Some(备注.join("；")),
        };
    }

    解码方案 {
        参数,
        滤镜,
        实际解码: 实解,
        实际计算: 实算,
        备注: if 备注.is_empty() {
            None
        } else {
            Some(备注.join("；"))
        },
    }
}

/// `ffmpeg -filters` 里有没有这个滤镜。结果缓存，避免每次分析都起一次进程。
///
/// ⚠️ 与 [`支持硬解`] 不同：这里是**按需**查（用到才查），因为滤镜列表比硬解列表长得多，
/// 而且「计算 = CUDA」这条路本来就要额外两个滤镜（`scale_cuda` + `hwdownload`）。
fn 支持滤镜(ffmpeg: &str, 名: &str) -> bool {
    static 滤镜表: std::sync::OnceLock<std::sync::Mutex<std::collections::HashSet<String>>> =
        std::sync::OnceLock::new();
    let 表 = 滤镜表.get_or_init(|| std::sync::Mutex::new(std::collections::HashSet::new()));
    if let Ok(g) = 表.lock() {
        if g.contains(名) {
            return true;
        }
    }
    let out = std::process::Command::new(ffmpeg)
        .args(["-hide_banner", "-loglevel", "error", "-nostdin", "-filters"])
        .output();
    let 有 = match out {
        Ok(o) => {
            // 行形如：` T.. scale_cuda        V->V       GPU accelerated video resizer`
            String::from_utf8_lossy(&o.stdout)
                .lines()
                .any(|l| l.split_whitespace().nth(1) == Some(名))
        }
        Err(_) => false,
    };
    if 有 {
        if let Ok(mut g) = 表.lock() {
            g.insert(名.to_owned());
        }
    }
    有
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
fn 实测一帧(ffmpeg: &str, video: &str, 参: &[String], vf: &str) -> bool {
    let mut 全: Vec<String> = vec!["-hide_banner".into(), "-loglevel".into(), "error".into()];
    全.extend(参.iter().cloned());
    全.extend([
        "-nostdin".to_owned(),
        "-i".to_owned(),
        video.to_owned(),
        "-frames:v".to_owned(),
        "1".to_owned(),
        "-vf".to_owned(),
        vf.to_owned(),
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
    fn 使用子键<T>(路径: &str, f: impl FnOnce(HKEY) -> T) -> Option<T> {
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
    pub fn 读取注册表值(路径: &str, 名: &str) -> Option<String> {
        使用子键(路径, |h| {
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
    pub fn 读取子键(路径: &str) -> Vec<String> {
        使用子键(路径, |h| {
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
    pub fn 读取注册表值(_路径: &str, _名: &str) -> Option<String> {
        None
    }
    pub fn 读取子键(_路径: &str) -> Vec<String> {
        Vec::new()
    }
}

/// 无头自检入口：`zanting-miao --hw` 打印探到的硬件（**不加载图形界面**）
pub fn 打印方案() {
    let h = 硬件();
    println!("CPU = {}", if h.cpu.is_empty() { "（读不到）" } else { &h.cpu });
    if h.gpu.is_empty() {
        println!("GPU = （读不到）");
    } else {
        for (i, g) in h.gpu.iter().enumerate() {
            println!("GPU{} = {}", i, g);
        }
    }
    println!("—— 冻结分析·解码硬件 ——");
    for 档 in 解码硬件表 {
        println!("  {} → {}", 档.取短名(), 档.取显示名());
    }
    println!("—— 冻结分析·计算硬件 ——");
    for 档 in 计算硬件表 {
        println!("  {} → {}", 档.取短名(), 档.取显示名());
    }
    println!("—— NCC 计算硬件 ——");
    for 档 in crate::engine::hud::计算硬件::表 {
        println!(
            "  {} → {}（就绪：{}）",
            档.取短名(),
            档.取显示名(),
            if 档.判断是否就绪() { "是" } else { "否" }
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 清洗_去掉厂商话术与频率尾巴() {
        assert_eq!(清洗名称("Intel(R) Core(TM) i9-14900HX"), "Intel Core i9-14900HX");
        assert_eq!(
            清洗名称("Intel(R) Core(TM) i7-9750H CPU @ 2.60GHz"),
            "Intel Core i7-9750H"
        );
        assert_eq!(清洗名称("  NVIDIA   GeForce  RTX 4060 "), "NVIDIA GeForce RTX 4060");
    }

    #[test]
    fn 虚拟适配器要被滤掉() {
        // 本机真实存在这三口（实测），第三口必须滤掉
        assert!(!判断是否虚拟("Intel(R) UHD Graphics"));
        assert!(!判断是否虚拟("NVIDIA GeForce RTX 4060 Laptop GPU"));
        assert!(判断是否虚拟("GameViewer Virtual Display Adapter"));
        assert!(判断是否虚拟("Microsoft Basic Render Driver"));
    }

    #[test]
    fn 独显排在集显前面() {
        assert!(独显权重("NVIDIA GeForce RTX 4060 Laptop GPU") > 独显权重("Intel(R) UHD Graphics"));
    }

    /// 解析一个组合（三个用例都走这里）。
    ///
    /// 统一传「不存在的 ffmpeg」—— CUDA 那两档一查能力就失败，
    /// 正好用来验证**回退链路**是否完整。
    fn 选择方案(解: 解码硬件, 算: 计算硬件) -> 解码方案 {
        解析方案(解, 算, "不存在的ffmpeg.exe", "不存在的视频.mp4")
    }

    #[test]
    fn 纯_cpu_不给硬解参数也不辩解() {
        let s = 选择方案(解码硬件::CPU, 计算硬件::CPU);
        assert!(s.参数.is_empty(), "纯 CPU 不该有输入参数");
        assert_eq!(s.滤镜, crate::engine::decode::VF_SMALL, "该用默认 CPU 滤镜");
        assert_eq!(s.实际解码, 解码硬件::CPU);
        assert_eq!(s.实际计算, 计算硬件::CPU);
        assert!(s.备注.is_none(), "就是要的那一档，不需要辩解");
    }

    /// ffmpeg 不存在 ⇒ CUDA 档要**优雅回退**，而不是给出半截参数。
    #[test]
    fn cuda_在能力不足时回退_cpu() {
        let s = 选择方案(解码硬件::CUDA, 计算硬件::CPU);
        assert!(s.参数.is_empty(), "回退后不该留硬解参数");
        assert_eq!(s.实际解码, 解码硬件::CPU);
        assert!(s.备注.is_some(), "回退原因必须留痕，不能静默换档");
    }

    /// **协同**：选「计算 = CUDA」而解码仍是 CPU 时，解码必须被自动切到 CUDA
    /// —— 因为 `scale_cuda` 接不上内存里的帧（这就是拆成两个下拉后新加的规则）。
    #[test]
    fn 计算选_cuda_必然把解码也带上() {
        let s = 选择方案(解码硬件::CPU, 计算硬件::CUDA);
        // 本用例的 ffmpeg 不存在 ⇒ 两道核查都过不了 ⇒ 最终两条都落回 CPU。
        assert_eq!(s.实际解码, 解码硬件::CPU);
        assert_eq!(s.实际计算, 计算硬件::CPU);
        // 但**协同**那一步必须先发生，备注里要能看出这条链
        let 说 = s.备注.clone().unwrap_or_default();
        assert!(
            说.contains("显存") || 说.contains("协同"),
            "备注要能看出「先协同、后回退」的链条，实际是：{说}"
        );
        assert!(说.contains("回退") || 说.contains("不带") || 说.contains("没编"),
            "回退原因也得写清楚，实际是：{说}");
    }

    /// 硬解参数的有无必须**永远等于**实际解码档 —— 四个组合都过一遍。
    #[test]
    fn 硬解参数与实际解码档永远一致() {
        for 解 in 解码硬件表 {
            for 算 in 计算硬件表 {
                let s = 选择方案(解, 算);
                let 给了硬解 = s.参数.iter().any(|p| p.contains("hwaccel"));
                assert_eq!(
                    给了硬解,
                    s.实际解码 == 解码硬件::CUDA,
                    "不一致：选 {解:?} + {算:?} → 实际 {:?}",
                    s.实际解码
                );
                // 只要走了 GPU 解码，滤镜就必须是「先留在显存」那条链
                if s.实际解码 == 解码硬件::CUDA {
                    assert!(s.滤镜.contains("scale_cuda") || s.滤镜.contains("hwdownload"),
                        "GPU 解码却给了 CPU 滤镜：{}", s.滤镜);
                }
            }
        }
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

/// 硬件名称解析纯工具测试（不读注册表）。
#[cfg(test)]
mod 纯工具测试 {
    use super::*;

    #[test]
    fn 清洗名称_去商标与频率尾巴() {
        assert_eq!(
            清洗名称("Intel(R) Core(TM) i9-14900HX CPU @ 2.60GHz"),
            "Intel Core i9-14900HX"
        );
        assert_eq!(清洗名称("NVIDIA® GeForce™ RTX 4060"), "NVIDIA GeForce RTX 4060");
    }

    #[test]
    fn 判断是否虚拟_关键词命中() {
        assert!(判断是否虚拟("Microsoft Basic Display Adapter"));
        assert!(判断是否虚拟("Parsec Virtual Display"));
        assert!(!判断是否虚拟("NVIDIA GeForce RTX 4060 Laptop GPU"));
        assert!(!判断是否虚拟("Intel UHD Graphics"));
    }

    #[test]
    fn 独显权重_按厂商() {
        assert_eq!(独显权重("NVIDIA GeForce RTX 4060"), 3);
        assert_eq!(独显权重("AMD Radeon RX 7800"), 3);
        assert_eq!(独显权重("Intel Arc A770"), 2);
        assert_eq!(独显权重("Intel UHD Graphics"), 1);
        assert_eq!(独显权重("Microsoft Basic Display"), 0);
    }

    #[test]
    fn 自动池线程_夹在2到8() {
        assert_eq!(自动池线程(1), 2);
        assert_eq!(自动池线程(8), 2);
        assert_eq!(自动池线程(16), 4);
        assert_eq!(自动池线程(32), 8);
        assert_eq!(自动池线程(64), 8);
    }
}

