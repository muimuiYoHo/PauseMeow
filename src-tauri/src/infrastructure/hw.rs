//! 硬件枚举喵 名字要洗干净

use std::sync::OnceLock;

#[derive(Debug, Clone, Default)]
pub struct 硬件信息 {

    pub cpu: String,

    pub gpu: Vec<String>,
}

static 缓存: OnceLock<硬件信息> = OnceLock::new();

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
            continue;
        }
        候选.push((独显权重(&名), 名));
    }

    候选.sort_by(|a, b| b.0.cmp(&a.0));

    硬件信息 {
        cpu,
        gpu: 候选.into_iter().map(|(_, n)| n).collect(),
    }
}

fn 清洗名称(s: &str) -> String {
    let mut t = s
        .replace("(R)", "")
        .replace("(TM)", "")
        .replace("(C)", "")
        .replace('\u{00ae}', "")
        .replace('\u{2122}', "");

    if let Some(i) = t.find(" CPU @") {
        t.truncate(i);
    }
    t.split_whitespace().collect::<Vec<_>>().join(" ")
}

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

pub fn 紧凑cpu() -> String {
    let 全 = &硬件().cpu;
    for 前 in ["Intel Core ", "Intel ", "AMD "] {
        if let Some(r) = 全.strip_prefix(前) {
            return r.to_owned();
        }
    }
    全.clone()
}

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

pub fn 第一gpu() -> String {
    硬件().gpu.first().cloned().unwrap_or_default()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum 解码硬件 {

    CPU,

    CUDA,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum 计算硬件 {

    CPU,

    CUDA,
}

pub const 解码硬件表: [解码硬件; 2] = [解码硬件::CPU, 解码硬件::CUDA];
pub const 计算硬件表: [计算硬件; 2] = [计算硬件::CPU, 计算硬件::CUDA];

impl 解码硬件 {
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

pub fn 逻辑线程数() -> usize {
    std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(4)
}

pub fn 线程上限() -> usize {
    逻辑线程数().saturating_sub(4).max(1)
}

pub fn 全部线程() -> usize {
    逻辑线程数()
}

pub fn 默认池() -> usize {
    0
}

pub fn 自动池线程(cpu线程: usize) -> usize {
    (cpu线程 / 4).clamp(2, 8)
}

/// 自动段数：以 4 段为锚点，线程少时按「每段至少 5 线程」收缩。
///
/// 两个实测锚点（同一素材、同一份 NCC 池）：
/// - 32 逻辑线程：4 段 3259 fps > 5 段 3084 > 3 段 2540
/// - 20 逻辑线程（亲和性模拟 4P+12E）：4 段 2640 > 3 段 2539 > 2 段 1783
///
/// 所以「每 8 线程一段」那种线性外推是错的（20 线程会给 2 段，实测比 4 段慢 48%）。
/// 段数主要受**前缀窗浪费 + 进程开销**支配，与线程数弱相关；线程数只决定每段能分到几个线程。
pub fn 自动段数(cpu线程: usize) -> usize {
    // 实测：用亲和性模拟 6 种形态（8/12/16/20/24/32 逻辑线程），仅 CPU 模式，扫 2~5 段：
    //   8 → 1136/1104/1269/1297 · 12 → 1483/1623/1737/1644 · 16 → 1699/1819/1963/2006
    //  20 → 1961/2151/2249/2255 · 24 → 2292/2449/2534/2368 · 32 → 2696/2722/2736/2649
    // 结论：2~3 段一律吃亏（段太长、EOF 与尾窗占比高），4~5 段在噪声内互有胜负，
    // 4 段在所有形态里都不最差。段数受「前缀窗浪费 + 进程开销」支配，与线程数弱相关，
    // 所以固定 4；线程数只通过 每段线程 = 线程×2/段数 影响单段并行度。
    let _ = cpu线程;
    4
}

pub fn 默认线程() -> usize {
    全部线程()
}

pub struct 解码方案 {

    pub 参数: Vec<String>,

    pub 滤镜: String,

    pub 实际解码: 解码硬件,

    pub 实际计算: 计算硬件,

    pub 备注: Option<String>,
}

pub const 帧差滤镜_CUDA: &str = "scale_cuda=400:225,hwdownload,format=nv12,format=gray";

pub const 帧差滤镜_仅解码CUDA: &str =
    "hwdownload,format=nv12,scale=400:225:flags=area+accurate_rnd,format=gray";

pub fn 解析方案(解码: 解码硬件, 计算: 计算硬件, ffmpeg: &str, video: &str) -> 解码方案 {
    let mut 备注: Vec<String> = Vec::new();
    let mut 实解 = 解码;
    let mut 实算 = 计算;

    if 实算 == 计算硬件::CUDA && 实解 == 解码硬件::CPU {
        实解 = 解码硬件::CUDA;
        备注.push("「GPU 缩放」需要帧留在显存，解码已一并切到 CUDA".to_owned());
    }

    if 实解 == 解码硬件::CUDA && !支持硬解(ffmpeg, "cuda") {
        实解 = 解码硬件::CPU;
        备注.push("这个 ffmpeg 不带 cuda 硬解".to_owned());
    }

    if 实算 == 计算硬件::CUDA
        && (!支持滤镜(ffmpeg, "scale_cuda") || !支持滤镜(ffmpeg, "hwdownload"))
    {
        实算 = 计算硬件::CPU;
        备注.push("这个 ffmpeg 没编 CUDA 滤镜（要 scale_cuda + hwdownload）".to_owned());
    }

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
        crate::domain::decode::VF_SMALL
    }
    .to_owned();

    if 实解 == 解码硬件::CUDA && !实测一帧(ffmpeg, video, &参数, &滤镜) {
        备注.push("CUDA 在这条视频 + 这条滤镜链上解不出帧".to_owned());
        return 解码方案 {
            参数: Vec::new(),
            滤镜: crate::domain::decode::VF_SMALL.to_owned(),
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

fn 支持硬解(ffmpeg: &str, 名: &str) -> bool {
    static 记: OnceLock<Vec<String>> = OnceLock::new();
    let 表 = 记.get_or_init(|| {
        let out = std::process::Command::new(ffmpeg)
            .args(["-hide_banner", "-nostdin", "-hwaccels"])
            .output();
        match out {

            Ok(o) => String::from_utf8_lossy(&o.stdout)
                .lines()
                .map(|l| l.trim().to_owned())
                .collect(),
            Err(_) => Vec::new(),
        }
    });

    表.iter().any(|l| l == 名)
}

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

        Ok(o) => o.status.success() && o.stdout.len() == crate::domain::analysis::PX,
        Err(_) => false,
    }
}

#[cfg(windows)]
mod reg {
    use std::ffi::c_void;

    type HKEY = *mut c_void;
    type LPCWSTR = *const u16;

    const HKEY_LOCAL_MACHINE: usize = 0x8000_0002;
    const KEY_READ: u32 = 0x2_0019;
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

    fn 使用子键<T>(路径: &str, f: impl FnOnce(HKEY) -> T) -> Option<T> {
        let 键 = 宽(路径);
        let mut h: HKEY = std::ptr::null_mut();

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

    pub fn 读取注册表值(路径: &str, 名: &str) -> Option<String> {
        使用子键(路径, |h| {
            let 值名 = 宽(名);
            let mut 类: u32 = 0;
            let mut 长: u32 = 0;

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
    for 档 in crate::domain::hud::计算硬件::表 {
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

        assert!(!判断是否虚拟("Intel(R) UHD Graphics"));
        assert!(!判断是否虚拟("NVIDIA GeForce RTX 4060 Laptop GPU"));
        assert!(判断是否虚拟("GameViewer Virtual Display Adapter"));
        assert!(判断是否虚拟("Microsoft Basic Render Driver"));
    }

    #[test]
    fn 独显排在集显前面() {
        assert!(独显权重("NVIDIA GeForce RTX 4060 Laptop GPU") > 独显权重("Intel(R) UHD Graphics"));
    }

    fn 选择方案(解: 解码硬件, 算: 计算硬件) -> 解码方案 {
        解析方案(解, 算, "不存在的ffmpeg.exe", "不存在的视频.mp4")
    }

    #[test]
    fn 纯_cpu_不给硬解参数也不辩解() {
        let s = 选择方案(解码硬件::CPU, 计算硬件::CPU);
        assert!(s.参数.is_empty(), "纯 CPU 不该有输入参数");
        assert_eq!(s.滤镜, crate::domain::decode::VF_SMALL, "该用默认 CPU 滤镜");
        assert_eq!(s.实际解码, 解码硬件::CPU);
        assert_eq!(s.实际计算, 计算硬件::CPU);
        assert!(s.备注.is_none(), "就是要的那一档，不需要辩解");
    }

    #[test]
    fn cuda_在能力不足时回退_cpu() {
        let s = 选择方案(解码硬件::CUDA, 计算硬件::CPU);
        assert!(s.参数.is_empty(), "回退后不该留硬解参数");
        assert_eq!(s.实际解码, 解码硬件::CPU);
        assert!(s.备注.is_some(), "回退原因必须留痕，不能静默换档");
    }

    #[test]
    fn 计算选_cuda_必然把解码也带上() {
        let s = 选择方案(解码硬件::CPU, 计算硬件::CUDA);

        assert_eq!(s.实际解码, 解码硬件::CPU);
        assert_eq!(s.实际计算, 计算硬件::CPU);

        let 说 = s.备注.clone().unwrap_or_default();
        assert!(
            说.contains("显存") || 说.contains("协同"),
            "备注要能看出「先协同、后回退」的链条，实际是：{说}"
        );
        assert!(说.contains("回退") || 说.contains("不带") || 说.contains("没编"),
            "回退原因也得写清楚，实际是：{说}");
    }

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

                if s.实际解码 == 解码硬件::CUDA {
                    assert!(s.滤镜.contains("scale_cuda") || s.滤镜.contains("hwdownload"),
                        "GPU 解码却给了 CPU 滤镜：{}", s.滤镜);
                }
            }
        }
    }

    #[test]
    fn 线程上限留四个给系统且至少为一() {

        let n = 逻辑线程数();
        let 上 = 线程上限();
        assert!(上 >= 1, "上限不能是 0");
        assert!(上 <= n, "上限不能超过逻辑线程");
        if n > 4 {
            assert_eq!(上, n - 4, "正常机器上就是 逻辑线程 − 4");
        }
    }

    #[test]
    fn 默认线程给满全部逻辑线程() {
        let n = 逻辑线程数();
        assert_eq!(全部线程(), n, "全部线程 = 逻辑线程数，一个不留");
        assert_eq!(默认线程(), n, "默认值就是全部线程");

        if n > 4 {
            assert_eq!(线程上限(), n - 4, "限制规则 -4 仍然保留");
        }
    }
}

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
