//! DLSS AI 超分/插帧 —— 引擎「借用」与部署（2026-10-16）
//!
//! # 借用哲学（用户定案）
//!
//! DLSS/NGX 是**硬件自带能力**（NVIDIA 显卡 + 驱动 + NVIDIA App），
//! 本工具**不随包分发引擎**（对比 mui = 自建分发物），运行时从用户系统取用：
//!
//! | 组件 | 来源 | 取用方式 |
//! |---|---|---|
//! | 核心 `_nvngx.dll` | 驱动 DriverStore | **全路径直接加载**，零拷贝（B104 T4 实测） |
//! | 引擎 `nvngx_dlisr.dll` | NVIDIA App（NvDLISR） | **必须「挨着可执行文件」** —— 加载器只认这个（B104 七路实验全灭），所以首次启用复制一份到收纳目录 |
//! | 工具 `dlisr_upscale.exe` | 自研（528KB，`dlisr_upscale.cpp` 编译） | **云端按需下载**（2026-10-17 起不再内嵌；「CUDA DLSS」插件组件） |
//!
//! # 为什么引擎要复制
//!
//! NVIDIA 的 NGX 加载器按「应用目录里的物理文件」找引擎 —— PATH / AddDllDirectory /
//! SetDllDirectory / 预加载 / 工作目录指向 / snippet 直调 **七条"不落盘"路线全部失败**
//! （B104 实验矩阵，2026-10-16）。符号链接是 0 字节的理想形态，但需要管理员/开发者
//! 模式权限。所以落地形态 = **一次性复制 56MB**（来源=用户自己的 NVIDIA App，
//! 零下载零分发），且**仅日志提示**（用户定案：不需要确认弹窗）。

use std::path::PathBuf;

/// 引擎 DLL 名（NVIDIA App 的 NvDLISR 目录里就是这个名字）
pub const 引擎名: &str = "nvngx_dlisr.dll";
/// 自研小工具名（超分管道工具）
pub const 工具名: &str = "dlisr_upscale.exe";
// ── 工具云端下载（2026-10-17 用户定案：「不内置 dlisr_upscale/zt_dlssg，按能力插件打包」）──
//
// 工具不再内嵌进应用二进制；作为「CUDA / DLSS」插件的组件**按需下载**（直链、百 KB 级）。
// 上传材料：`D://work//dlss_exp//cloud_dlss_upload//`（见「上传说明.md」）——
// 2026-10-18 起两插件各用各的目录：`cuda/` = CUDA 插件，`dlss/` = DLSS 插件。

/// dlisr_upscale.exe 直链源（DLISR 超分工具；CUDA 插件独立目录 `cuda/`）
pub const DLISR直链源: &str =
    "https://mui-d7gax0z2m2cc26e1a-1503326486.tcloudbaseapp.com/cuda/dlisr_upscale.exe";
pub const DLISR工具大小: u64 = 529_384;
pub const DLISR工具_SHA256: &str =
    "d82bd9901e65ac73d5ea642b9a61d5572595b411b42ae97cb9838c116ad68987";
/// dlisr 工具源列表（云开发 + 轻量云**全量镜像**；2026-10-18 起两云同份，逐个试）
pub const DLISR源列表: &[&str] = &[
    DLISR直链源,
    "http://106.55.18.169/cuda/dlisr_upscale.exe",
];

/// 引擎的系统来源（NVIDIA App 安装目录）。
///
/// 找不到 = 用户没装 NVIDIA App（或装在非常规位置）→ DLSS 档不可用（能检测、可解释）。
///
/// 支持 `ZT_NGX_DIR` 显式指定引擎目录（**兼作两用**）：
/// * 用户自定义：NVIDIA App 装在非默认位置时指过去；
/// * 测试/模拟：指向不存在的目录即可验证「引擎缺失 → 干净拒绝」路径
///   （实测 MSYS2/GitBash 对 `ProgramFiles` 这类**系统关键变量有注入保护**，
///   测试环境无法用假 ProgramFiles 模拟缺失——B106 负样本踩坑）。
pub fn 系统引擎路径() -> Option<PathBuf> {
    if let Ok(d) = std::env::var("ZT_NGX_DIR") {
        let p = PathBuf::from(d).join(引擎名);
        return p.is_file().then_some(p);
    }
    let pf = std::env::var("ProgramFiles").ok()?;
    let p = PathBuf::from(pf)
        .join("NVIDIA Corporation")
        .join("NVIDIA App")
        .join("NvDLISR")
        .join(引擎名);
    p.is_file().then_some(p)
}

/// NGX 核心（驱动 DriverStore 里的 `_nvngx.dll` / `nvngx.dll`）—— 运行时把
/// **全路径**交给工具（环境变量 `NGX_CORE_PATH`），核心不进收纳目录、零拷贝。
///
/// 目录名形如 `nvxii.inf_amd64_<hash>`（每次驱动更新会变），所以每次运行时现搜；
/// 多个版本时选**目录 mtime 最新**的那个（驱动更新只升不降）。
pub fn 系统核心路径() -> Option<PathBuf> {
    let root = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into());
    let repo = PathBuf::from(root)
        .join("System32")
        .join("DriverStore")
        .join("FileRepository");
    let mut 候选: Vec<(std::time::SystemTime, PathBuf)> = Vec::new();
    let Ok(读目录) = std::fs::read_dir(&repo) else {
        return None;
    };
    for e in 读目录.flatten() {
        let 名 = e.file_name();
        let 名 = 名.to_string_lossy();
        if !名.starts_with("nvxii.inf_amd64_") {
            continue;
        }
        let d = e.path();
        // `_nvngx.dll`（精确版）优先，`nvngx.dll` 兜底 —— 两者都是合法核心
        for f in ["_nvngx.dll", "nvngx.dll"] {
            let p = d.join(f);
            if p.is_file() {
                let t = e
                    .metadata()
                    .and_then(|m| m.modified())
                    .unwrap_or(std::time::SystemTime::UNIX_EPOCH);
                候选.push((t, p));
                break;
            }
        }
    }
    候选.sort_by(|a, b| b.0.cmp(&a.0));
    候选.into_iter().next().map(|(_, p)| p)
}

/// 收纳目录里的引擎（部署目标位置）
pub fn 本地引擎() -> PathBuf {
    crate::engine::ffmpeg_setup::依赖目录().join(引擎名)
}

/// 引擎是否可用 —— **已就位** 或 **系统里有可复制的来源**。
///
/// UI 用它决定 DLSS 档是否置灰（读两个文件系统状态，轻量，可直接在每帧调用）。
pub fn 判断引擎是否可用() -> bool {
    本地引擎().is_file() || 系统引擎路径().is_some()
}

/// 确保超分工具（`dlisr_upscale.exe`）就位。
///
/// 2026-10-17 起**不再内嵌**（按能力插件打包）：
/// * 已就位（大小对得上）→ Ok；
/// * 缺失/损坏 → **按需从云端下载**（约 529KB，「CUDA DLSS」插件组件之一）；
/// * 下载失败（离线等）→ Err（可解释消息，引导去「插件」窗口）。
pub fn 确保工具() -> Result<PathBuf, String> {
    let 目标 = crate::engine::ffmpeg_setup::依赖目录().join(工具名);
    if let Ok(m) = std::fs::metadata(&目标) {
        if m.len() == DLISR工具大小 {
            return Ok(目标);
        }
    }
    下载工具(工具名, &mut |_, _| {}).map_err(|e| {
        format!(
            "{工具名} 未就位（CUDA DLSS 插件组件）——请联网重试，或在「插件」窗口下载；自动下载失败：{e}"
        )
    })
}

/// 确保引擎就位；返回「本次是否新复制了一份」。
///
/// 已就位 → Ok(false)；系统有来源 → 复制（~56MB，1 秒级）→ Ok(true)；
/// 系统也没有 → Err（给 UI / 导出的可解释消息）。
pub fn 确保引擎() -> Result<bool, String> {
    if 本地引擎().is_file() {
        return Ok(false);
    }
    let Some(源) = 系统引擎路径() else {
        return Err(crate::ui_text::导出失败_引擎缺失.into());
    };
    let 目录 = crate::engine::ffmpeg_setup::依赖目录();
    std::fs::create_dir_all(&目录).map_err(|e| format!("创建收纳目录失败：{e}"))?;
    std::fs::copy(&源, 本地引擎()).map_err(|e| format!("复制引擎失败：{e}"))?;
    Ok(true)
}

/// ────────────────────────────────────────────────────────────────
/// 帧生成 / DLAA（2026-10-16 晚）：zt_dlssg.exe（自研工具，内嵌释放）
///
/// 同一支工具双模式：
/// * `--pipe --mode interp` —— DLSSG 2x 帧生成（stdin rgb24 → stdout rgb24，
///   N 帧进、2N-1 帧出；内置块级场景切换检测 auto-reset）；
/// * `--pipe --mode dlaa` —— DLSS SR ×1（DLAA）画面增强（N 帧进 N 帧出）。
///
/// 引擎（必须挨着 zt_dlssg.exe，即收纳目录）：
/// * interp → `nvngx_dlssg.dll`（帧生成引擎，SDK 310.5.3+；驱动自带 310.2.1 会拒绝）
/// * dlaa   → `nvngx_dlss.dll`（DLSS 超分引擎，DLAA = PerfQuality 5）
pub const 帧生成工具名: &str = "zt_dlssg.exe";
pub const 帧生成引擎名: &str = "nvngx_dlssg.dll";
pub const DLAA引擎名: &str = "nvngx_dlss.dll";
/// zt_dlssg.exe 直链源（帧生成/DLAA 管道工具）
pub const ZT工具直链源: &str =
    "https://mui-d7gax0z2m2cc26e1a-1503326486.tcloudbaseapp.com/dlss/zt_dlssg.exe";
pub const ZT工具大小: u64 = 84_480;
pub const ZT工具_SHA256: &str =
    "c28b3ca45a0aef4a36d7b88e0f609cbd2f1285617bd7c50083002de9e0850673";
/// zt 工具源列表（云开发 + 轻量云镜像；逐个试，全失败才报错）
pub const ZT工具源列表: &[&str] = &[
    ZT工具直链源,
    "http://106.55.18.169/dlss/zt_dlssg.exe",
];

/// 收纳目录里的帧生成引擎（部署目标位置）
pub fn 本地帧生成引擎(名: &str) -> PathBuf {
    crate::engine::ffmpeg_setup::依赖目录().join(名)
}

/// 帧生成引擎（interp）是否可用（UI 引擎状态用）
#[allow(dead_code)]
pub fn 判断帧生成引擎是否可用() -> bool {
    本地帧生成引擎(帧生成引擎名).is_file()
}

/// DLAA 引擎是否可用（UI 引擎状态用）
#[allow(dead_code)]
pub fn 判断DLAA引擎是否可用() -> bool {
    本地帧生成引擎(DLAA引擎名).is_file()
}

/// 确保帧生成工具就位（内嵌字节释放到收纳目录；大小一致则跳过）。
pub fn 确保帧生成工具() -> Result<PathBuf, String> {
    let 目标 = crate::engine::ffmpeg_setup::依赖目录().join(帧生成工具名);
    if let Ok(m) = std::fs::metadata(&目标) {
        if m.len() == ZT工具大小 {
            return Ok(目标);
        }
    }
    下载工具(帧生成工具名, &mut |_, _| {}).map_err(|e| {
        format!(
            "{帧生成工具名} 未就位（CUDA DLSS 插件组件）——请联网重试，或在「插件」窗口下载；自动下载失败：{e}"
        )
    })
}

/// 下载一份工具到收纳目录（阻塞式；请在后台线程里调用）。
///
/// * `zt_dlssg.exe`（84KB）→ 直链 + SHA256 校验（源列表逐个试）
/// * `dlisr_upscale.exe`（529KB）→ 同上
///
/// 完成后自动就位（目标 = 收纳目录），无需再调「确保」。
pub fn 下载工具(
    名: &str,
    报进度: crate::engine::ffmpeg_setup::进度回调,
) -> Result<PathBuf, String> {
    let 目标 = crate::engine::ffmpeg_setup::依赖目录().join(名);
    let (源列表, 大小, sha): (&[&str], u64, &str) = match 名 {
        帧生成工具名 => (ZT工具源列表, ZT工具大小, ZT工具_SHA256),
        工具名 => (DLISR源列表, DLISR工具大小, DLISR工具_SHA256),
        _ => return Err(format!("未知工具：{名}（只支持 {帧生成工具名} / {工具名}）")),
    };
    let mut 错集: Vec<String> = Vec::new();
    for &源 in 源列表 {
        match crate::engine::ffmpeg_setup::直链下载文件(&目标, 源, 大小, sha, 报进度) {
            Ok(()) => return Ok(目标),
            Err(e) => 错集.push(format!("{源} → {e}")),
        }
    }
    Err(format!("全部源失败：{}", 错集.join("；")))
}

/// **「CUDA」插件组成**（2026-10-17 用户定案：原「CUDA DLSS」按能力拆分）：
/// 超分链 —— dlisr_upscale 工具 + DLISR 引擎（×2/×4/×8 超分用；引擎从 NVIDIA App 复制）。
pub const CUDA插件组成: &[(&str, &str)] = &[
    ("超分工具 dlisr_upscale.exe", 工具名),
    ("DLISR 引擎 nvngx_dlisr.dll", 引擎名),
];

/// **「DLSS」插件组成**：DLAA 画质增强 + 帧生成 —— zt_dlssg 工具 + DLSS 引擎。
pub const DLSS插件组成: &[(&str, &str)] = &[
    ("帧生成工具 zt_dlssg.exe", 帧生成工具名),
    ("帧生成引擎 nvngx_dlssg.dll", 帧生成引擎名),
    ("DLAA 引擎 nvngx_dlss.dll", DLAA引擎名),
];

/// 某插件组成的缺失项（收纳目录里没有的）。
pub fn 插件缺失项(组成: &[(&'static str, &'static str)]) -> Vec<&'static str> {
    组成
        .iter()
        .filter(|(_, f)| !本地帧生成引擎(f).is_file())
        .map(|(_, f)| *f)
        .collect()
}

/// 「插件」窗口用：确保某个插件项就位（下载 / 借用按项分流）。
///
/// * **工具**（zt_dlssg / dlisr_upscale）→ 云端直链下载（无借用来源）；
/// * **DLSS 引擎**（dlssg / dlss）→ 先借用本机（驱动 / NVIDIA App / 已装游戏），
///   借不到再云端下载；
/// * **DLISR 引擎**（nvngx_dlisr）→ 从 NVIDIA App 复制（无云端通道）。
pub fn 获取插件项(
    名: &str,
    报进度: crate::engine::ffmpeg_setup::进度回调,
) -> Result<PathBuf, String> {
    match 名 {
        帧生成工具名 | 工具名 => 下载工具(名, 报进度),
        帧生成引擎名 | DLAA引擎名 => match 确保帧生成引擎(名) {
            Ok(_) => Ok(本地帧生成引擎(名)),
            Err(_) => 下载引擎(名, 报进度),
        },
        x if x == 引擎名 => {
            确保引擎()?;
            Ok(本地引擎())
        }
        _ => Err(format!("未知插件项：{名}")),
    }
}

// ────────────────────────────────────────────────────────────────
//  已知应用名单扫描（2026-10-16 深夜，用户指令）
//  「预制可能有目标组件的应用名单，在需要时尝试寻找，找不到再提示下载」
//  实测：ZZZ 游戏目录携带全套 310.6.0 引擎（dlss/dlssg/dlssd）——最新、可用。
// ────────────────────────────────────────────────────────────────

/// 盘符根列表（仅存在的盘；不存在的盘 `is_dir` 快速失败，不吃时间）。
fn 盘符根们() -> Vec<std::path::PathBuf> {
    let mut 出 = Vec::new();
    for c in b'A'..=b'Z' {
        let p = std::path::PathBuf::from(format!("{}:\\", c as char));
        if p.is_dir() {
            出.push(p);
        }
    }
    出
}

/// 名单：已知大概率携带 DLSS 组件的游戏目录名（**小写子串**匹配）。
///
/// 维护说明：装新游戏后若发现其带引擎，把目录特征名加进来即可（如 "endfield"）。
const 游戏目录名模式: &[&str] = &[
    // 米哈游系（实测 ZZZ 全套 310.6.0）
    "zenless", "genshin", "star rail", "starrail", "honkai",
    // 鹰角系（2026-10-16 用户情报：终末地在 Hypergryph Launcher/games/Endfield Game/）
    "endfield", "终末地", "hypergryph", "鹰角",
    // 国产热门（大概率带 DLSS）
    "wuthering", "snowbreak", "arknights", "calabiyau", "infinity nikki",
    "绝区零", "星穹铁道", "原神", "崩坏", "鸣潮", "尘白", "明日方舟", "无限暖暖", "归龙潮",
    // 国际 3A（Steam 库常见）
    "cyberpunk", "witcher", "red dead", "black myth", "wukong", "黑神话", "悟空",
    "starfield", "alan wake", "control", "death stranding",
];

/// 已知「启动器 games/ 目录」模式：`{盘}\Program Files\{启动器}\games\*` 下整层是游戏，
/// 无需名单筛选逐目录找引擎（米哈游 / 鹰角；装新启动器时往这里加）。
const 启动器名单: &[&str] = &["miHoYo Launcher", "Hypergryph Launcher"];

/// 目录名是否命中名单（小写子串）。
fn 判断游戏名命中(名: &str) -> bool {
    let 小 = 名.to_lowercase();
    游戏目录名模式.iter().any(|m| 小.contains(m))
}

/// 在目录里（深度 ≤ 2）找目标 DLL：本层 → 子目录 → 孙目录。
fn 目录里找dll(目录: &std::path::Path, 名: &str) -> Option<std::path::PathBuf> {
    let p = 目录.join(名);
    if p.is_file() {
        return Some(p);
    }
    let rd = std::fs::read_dir(目录).ok()?;
    for e in rd.flatten() {
        if !e.path().is_dir() {
            continue;
        }
        let p2 = e.path().join(名);
        if p2.is_file() {
            return Some(p2);
        }
        if let Ok(rd2) = std::fs::read_dir(e.path()) {
            for e2 in rd2.flatten() {
                if e2.path().is_dir() {
                    let p3 = e2.path().join(名);
                    if p3.is_file() {
                        return Some(p3);
                    }
                }
            }
        }
    }
    None
}

/// 扫描「已知应用名单」里的引擎副本。
///
/// 返回 `(来源显示名, 路径, 版本)`：
/// * ① 米哈游启动器 `{盘}\Program Files\miHoYo Launcher\games\*`（不挑名——整目录都是游戏）
/// * ② 各盘根一级/二级子目录名命中 [`游戏目录名模式`] 的
/// * ③ Steam 库 `steamapps\common\*` 名字命中的
pub fn 扫描游戏引擎(
    名: &str,
) -> Vec<(String, std::path::PathBuf, Option<(u16, u16, u16, u16)>)> {
    let mut 出 = Vec::new();
    let mut 已见 = std::collections::HashSet::new();
    let mut 收 = |来源: String, p: std::path::PathBuf| {
        if 已见.insert(p.clone()) {
            let v = 读文件版本(&p);
            出.push((来源, p, v));
        }
    };
    for 盘 in 盘符根们() {
        // ① 启动器 games/（米哈游 / 鹰角……整层都是游戏，无需名单筛选）
        for 启动器 in 启动器名单 {
            for pf名 in ["Program Files", "Program Files (x86)"] {
                let games = 盘.join(pf名).join(启动器).join("games");
                if let Ok(rd) = std::fs::read_dir(&games) {
                    for e in rd.flatten() {
                        if !e.path().is_dir() {
                            continue;
                        }
                        if let Some(p) = 目录里找dll(&e.path(), 名) {
                            收(
                                format!("{}（{}）", e.file_name().to_string_lossy(), 启动器),
                                p,
                            );
                        }
                    }
                }
            }
        }
        // ② 盘根一级 + 二级子目录名命中名单
        if let Ok(rd) = std::fs::read_dir(&盘) {
            for e in rd.flatten() {
                if !e.path().is_dir() {
                    continue;
                }
                let 一级名 = e.file_name().to_string_lossy().to_string();
                if 判断游戏名命中(&一级名) {
                    if let Some(p) = 目录里找dll(&e.path(), 名) {
                        收(一级名.clone(), p);
                    }
                    continue; // 命中即整目录优先，不再扫其二级
                }
                if let Ok(rd2) = std::fs::read_dir(e.path()) {
                    for e2 in rd2.flatten() {
                        if !e2.path().is_dir() {
                            continue;
                        }
                        let 二级名 = e2.file_name().to_string_lossy().to_string();
                        if 判断游戏名命中(&二级名) {
                            if let Some(p) = 目录里找dll(&e2.path(), 名) {
                                收(二级名.clone(), p);
                            }
                        }
                    }
                }
            }
        }
        // ③ Steam 库
        for 库 in [
            盘.join("SteamLibrary").join("steamapps").join("common"),
            盘.join("Program Files (x86)")
                .join("Steam")
                .join("steamapps")
                .join("common"),
            盘.join("Steam").join("steamapps").join("common"),
        ] {
            if let Ok(rd) = std::fs::read_dir(&库) {
                for e in rd.flatten() {
                    if !e.path().is_dir() {
                        continue;
                    }
                    let 目录名 = e.file_name().to_string_lossy().to_string();
                    if 判断游戏名命中(&目录名) {
                        if let Some(p) = 目录里找dll(&e.path(), 名) {
                            收(format!("{}（Steam）", 目录名), p);
                        }
                    }
                }
            }
        }
    }
    出
}

/// 确保帧生成/DLAA 引擎就位；返回「本次是否新部署了一份」。
///
/// 就位链（2026-10-16 深夜升级）：
/// 1. 收纳目录已有 → Ok(false)
/// 2. `ZT_DLSS_ENGINE_DIR` / `ZT_NGX_DIR` 指路（测试/高级用户）→ 复制
/// 3. **本机扫描**（DriverStore 各驱动版本目录 + NVIDIA App）→ 版本达标的复制
/// 4. 都没有 → Err（提示 UI 里的「AI 引擎」行可云端下载）
pub fn 确保帧生成引擎(名: &str) -> Result<bool, String> {
    let 目标 = 本地帧生成引擎(名);
    if 目标.is_file() {
        return Ok(false);
    }
    for 变量 in ["ZT_DLSS_ENGINE_DIR", "ZT_NGX_DIR"] {
        if let Ok(d) = std::env::var(变量) {
            let 源 = std::path::PathBuf::from(&d).join(名);
            if 源.is_file() {
                let 目录 = crate::engine::ffmpeg_setup::依赖目录();
                std::fs::create_dir_all(&目录).map_err(|e| format!("创建收纳目录失败：{e}"))?;
                std::fs::copy(&源, &目标).map_err(|e| format!("复制引擎失败：{e}"))?;
                return Ok(true);
            }
        }
    }
    // 本机扫描（驱动 DriverStore / NVIDIA App + 已知应用名单），版本满足者取最高
    let mut 最好: Option<(std::path::PathBuf, (u16, u16, u16, u16))> = None;
    let mut 尝 = |p: std::path::PathBuf, v: Option<(u16, u16, u16, u16)>| {
        let Some(v) = v else { return };
        if !版本满足(名, v) {
            return;
        }
        if 最好.as_ref().map(|(_, bv)| v > *bv).unwrap_or(true) {
            最好 = Some((p, v));
        }
    };
    for (p, v) in 扫描本机引擎(名) {
        尝(p, v);
    }
    for (_来源, p, v) in 扫描游戏引擎(名) {
        尝(p, v);
    }
    if let Some((源, _)) = 最好 {
        let 目录 = crate::engine::ffmpeg_setup::依赖目录();
        std::fs::create_dir_all(&目录).map_err(|e| format!("创建收纳目录失败：{e}"))?;
        std::fs::copy(&源, &目标).map_err(|e| format!("复制引擎失败：{e}"))?;
        return Ok(true);
    }
    Err(format!(
        "缺少 AI 引擎 {名}（帧生成/DLAA 需要；借用 NVIDIA 组件、不随本工具分发）——\n① 已扫描本机（驱动 / NVIDIA App / 已安装游戏）未找到可用版本；\n② 菜单栏「插件」→ CUDA DLSS 插件「下载缺失」可云端获取；\n③ 或把引擎文件放入收纳目录「喵干活的依赖」"
    ))
}

// ════════════════════════════════════════════════════════════════
//  引擎自动获取（2026-10-16 深夜）：本机扫描 + 云端下载
// ════════════════════════════════════════════════════════════════

/// 读 PE 文件的四段文件版本 `(a,b,c,d)`（如 `(310, 5, 3, 0)`）；读不出 = None。
///
/// 手写 `version.dll` 绑定（不引依赖，与项目 build.rs 的「不进包管理器」哲学一致）。
pub fn 读文件版本(p: &std::path::Path) -> Option<(u16, u16, u16, u16)> {
    use std::os::windows::ffi::OsStrExt;

    #[link(name = "version")]
    extern "system" {
        fn GetFileVersionInfoSizeW(lptszFilename: *const u16, lpdwHandle: *mut u32) -> u32;
        fn GetFileVersionInfoW(
            lptszFilename: *const u16,
            dwHandle: u32,
            dwLen: u32,
            lpData: *mut std::ffi::c_void,
        ) -> i32;
        fn VerQueryValueW(
            pBlock: *const std::ffi::c_void,
            lpSubBlock: *const u16,
            lplpBuffer: *mut *mut std::ffi::c_void,
            puLen: *mut u32,
        ) -> i32;
    }

    let mut 路径: Vec<u16> = p.as_os_str().encode_wide().collect();
    路径.push(0);
    unsafe {
        let mut 句柄 = 0u32;
        let sz = GetFileVersionInfoSizeW(路径.as_ptr(), &mut 句柄);
        if sz == 0 {
            return None;
        }
        let mut buf = vec![0u8; sz as usize];
        if GetFileVersionInfoW(路径.as_ptr(), 0, sz, buf.as_mut_ptr() as *mut _) == 0 {
            return None;
        }
        // 根块 "\" → VS_FIXEDFILEINFO（固定布局，取 FileVersionMS / FileVersionLS）
        let sub: Vec<u16> = "\\".encode_utf16().chain(std::iter::once(0)).collect();
        let mut ptr: *mut std::ffi::c_void = std::ptr::null_mut();
        let mut len = 0u32;
        if VerQueryValueW(buf.as_ptr() as *const _, sub.as_ptr(), &mut ptr, &mut len) == 0
            || ptr.is_null()
            || len < 52
        {
            return None;
        }
        let fi = ptr as *const u32;
        let ms = *fi.add(2);
        let ls = *fi.add(3);
        Some((
            (ms >> 16) as u16,
            (ms & 0xFFFF) as u16,
            (ls >> 16) as u16,
            (ls & 0xFFFF) as u16,
        ))
    }
}

/// dlssg 引擎的最低可用版本（B107 实测：驱动自带 310.2.1 eval 被拒、
/// SDK 310.5.3 通过 —— 版本是钥匙，非 appid/资源/参数）。
pub const DLSSG最低版本: (u16, u16, u16) = (310, 5, 3);

/// 某引擎版本是否达到「可用门槛」（按文件名区分门槛；未知引擎不卡）。
pub fn 版本满足(名: &str, v: (u16, u16, u16, u16)) -> bool {
    if 名 == 帧生成引擎名 {
        (v.0, v.1, v.2) >= DLSSG最低版本
    } else {
        true
    }
}

/// 本机扫描引擎副本：DriverStore 各 `nvxii` 驱动目录 + NVIDIA App（含 NvDLISR）。
///
/// 返回 `(路径, 版本)` 列表（版本读不出时为 None——仍算候选但排序靠后）。
pub fn 扫描本机引擎(名: &str) -> Vec<(std::path::PathBuf, Option<(u16, u16, u16, u16)>)> {
    let mut 出 = Vec::new();
    if let Ok(root) = std::env::var("SystemRoot") {
        let repo = std::path::PathBuf::from(root)
            .join("System32")
            .join("DriverStore")
            .join("FileRepository");
        if let Ok(rd) = std::fs::read_dir(&repo) {
            for e in rd.flatten() {
                if !e.file_name().to_string_lossy().starts_with("nvxii.inf_amd64_") {
                    continue;
                }
                let p = e.path().join(名);
                if p.is_file() {
                    let v = 读文件版本(&p);
                    出.push((p, v));
                }
            }
        }
    }
    if let Ok(pf) = std::env::var("ProgramFiles") {
        let base = std::path::PathBuf::from(pf)
            .join("NVIDIA Corporation")
            .join("NVIDIA App");
        for sub in ["", "NvDLISR"] {
            let p = base.join(sub).join(名);
            if p.is_file() {
                let v = 读文件版本(&p);
                出.push((p, v));
            }
        }
    }
    出
}

// ── 引擎云端下载（用户自己的云托管，与 ffmpeg_mui 同源）──
//
// 云端分发版 = **310.6.0**（与游戏分发版同版、比 SDK 310.5.3 更新；均为实测可 eval、无水印。
// 驱动自带 310.2.1 旧版会被拒——版本是钥匙）。上传材料：
// `D://work//dlss_exp//cloud_dlss_upload//`（切分脚本同目录；上传到云托管 `dlss/` 路径）。
// 2026-10-18 起两组都走**整包 gzip 切半的压缩分片**（省 ~48% 流量），服务器不放原始文件。

/// nvngx_dlssg.dll 直链源（**已退役**：2026-10-17 深夜起服务器只放分片，
/// 改走 `dlss/parts/nvngx_dlssg.partNN.gz` 两片；常量留档）
pub const DLSSG直链源: &str =
    "https://mui-d7gax0z2m2cc26e1a-1503326486.tcloudbaseapp.com/dlss/nvngx_dlssg.dll";
pub const DLSSG大小: u64 = 7_499_376;
pub const DLSSG_SHA256: &str =
    "17e00fc66d32f348fa16d387d635ac1b994aa7317b3e6d968867d1ee77af3564";

/// nvngx_dlss.dll（解压后 58,830,448 = 310.6.0 引擎；分片 = 整包 gzip 切半）
pub const DLSS大小: u64 = 58_830_448;
pub const DLSS分片数: usize = 2;
/// 压缩片 00（整包 gzip 前半，15,407,311）
pub const DLSS分片大小: u64 = 15_407_311;
/// 压缩片 01（后半；奇数长度切半会差 1 字节，正常）
pub const DLSS末片大小: u64 = 15_407_312;
/// nvngx_dlssg.dll（解压后 7,499,376；分片 = 整包 gzip 切半，偶数长度两片等大）
pub const DLSSG分片数: usize = 2;
pub const DLSSG分片大小: u64 = 1_855_924;
pub const DLSS_SHA256: &str =
    "2173e05733fde21c7ae77c7573d1d5b60d651e659f71708807a680afe2829e4d";
/// 分片源基址（每片 URL = 基址 + `nvngx_dlss.partNN.gz`）
pub const DLSS分片源: &str =
    "https://mui-d7gax0z2m2cc26e1a-1503326486.tcloudbaseapp.com/dlss/parts/";
/// DLSS 引擎分片源列表（云开发 + 轻量云镜像；片间轮换首选、互为备份）
pub const DLSS源列表: &[&str] = &[
    DLSS分片源,
    "http://106.55.18.169/dlss/parts/",
];

/// 下载一份引擎到收纳目录（阻塞式；请在后台线程里调用）。
///
/// * `nvngx_dlssg.dll` → 2 片压缩分片（整包 gzip）
/// * `nvngx_dlss.dll`  → 2 片压缩分片（片级断点续传；2026-10-18 起均压缩）
///
/// 完成后自动就位（目标 = 收纳目录），无需再调「确保」。
pub fn 下载引擎(
    名: &str,
    报进度: crate::engine::ffmpeg_setup::进度回调,
) -> Result<std::path::PathBuf, String> {
    let 目标 = 本地帧生成引擎(名);
    match 名 {
        帧生成引擎名 => {
            // 2026-10-17 深夜：与 dlss 同规——服务器只放分片（不放原始文件）
            debug_assert!(
                (DLSSG分片数 as u64) * DLSSG分片大小 < DLSSG大小,
                "压缩分片总长应小于原始大小（整包 gzip）"
            );
            let 规 = crate::engine::ffmpeg_setup::分片规格 {
                片们: vec![DLSSG分片大小; DLSSG分片数],
                源基址: DLSS源列表,
                前缀: "nvngx_dlssg.part",
                后缀: ".gz",
                整体sha: DLSSG_SHA256,
                缓存名: ".zt-dlssg-parts",
                压缩: true,
            };
            crate::engine::ffmpeg_setup::分片下载核心(&目标, &规, 报进度)?;
        }
        DLAA引擎名 => {
            // 分片常量自洽（防「改一半」；测试 `dlss下载常量自洽` 同覆盖）
            debug_assert!(
                DLSS分片大小 + DLSS末片大小 < DLSS大小,
                "压缩分片总长应小于原始大小（整包 gzip）"
            );
            let mut 片们 = vec![DLSS分片大小; DLSS分片数 - 1];
            片们.push(DLSS末片大小);
            let 规 = crate::engine::ffmpeg_setup::分片规格 {
                片们,
                源基址: DLSS源列表,
                前缀: "nvngx_dlss.part",
                后缀: ".gz",
                整体sha: DLSS_SHA256,
                缓存名: ".zt-dlss-parts",
                压缩: true,
            };
            crate::engine::ffmpeg_setup::分片下载核心(&目标, &规, 报进度)?;
        }
        _ => return Err(format!("未知引擎：{名}（只支持 {帧生成引擎名} / {DLAA引擎名}）")),
    }
    Ok(目标)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 工具下载常量自洽：大小正数、SHA 为 64 位 hex、源以 .exe 结尾
    #[test]
    fn 工具下载常量自洽() {
        assert!(ZT工具大小 > 50_000, "zt 工具大小异常：{}", ZT工具大小);
        assert!(DLISR工具大小 > 100_000, "dlisr 工具大小异常：{}", DLISR工具大小);
        assert_eq!(ZT工具_SHA256.len(), 64, "SHA256 应为 64 hex");
        assert_eq!(DLISR工具_SHA256.len(), 64);
        assert!(ZT工具直链源.ends_with(".exe"));
        assert!(DLISR直链源.ends_with(".exe"));
        // 两云互备：每个源列表 ≥2 条，且云开发 / 轻量云各至少一条
        for 列 in [ZT工具源列表, DLISR源列表] {
            assert!(列.len() >= 2, "工具源列表应有云开发 + 轻量云两源");
            assert!(列.iter().any(|s| s.contains("tcloudbaseapp")), "缺云开发源");
            assert!(列.iter().any(|s| s.contains("106.55.18.169")), "缺轻量云源");
        }
        // 素材文件（assets/）如存在，大小必须与常量一致（防「换了 exe 忘改常量」）
        let p = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/zt_dlssg.exe");
        if p.is_file() {
            assert_eq!(std::fs::metadata(&p).unwrap().len(), ZT工具大小, "zt 工具常量与素材不符");
        }
        let p = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/dlisr_upscale.exe");
        if p.is_file() {
            assert_eq!(
                std::fs::metadata(&p).unwrap().len(),
                DLISR工具大小,
                "dlisr 工具常量与素材不符"
            );
        }
    }

    /// 插件清单：CUDA / DLSS 两插件组成齐全、缺失项 ⊆ 组成项、合集覆盖全部组件
    #[test]
    fn 插件清单_自洽() {
        for 组成 in [CUDA插件组成, DLSS插件组成] {
            assert!(!组成.is_empty());
            for (名, f) in 组成 {
                assert!(!名.is_empty());
                assert!(f.ends_with(".exe") || f.ends_with(".dll"));
            }
            let 缺 = 插件缺失项(组成);
            for f in &缺 {
                assert!(组成.iter().any(|(_, x)| x == f), "缺失项 {f} 不在组成里");
            }
        }
        // 拆分完备性：两插件合起来覆盖全部 5 个组件（不重不漏）
        let 全: Vec<&str> = CUDA插件组成
            .iter()
            .chain(DLSS插件组成.iter())
            .map(|(_, f)| *f)
            .collect();
        for f in [工具名, 引擎名, 帧生成工具名, 帧生成引擎名, DLAA引擎名] {
            assert!(全.contains(&f), "组件 {f} 不在任何插件里");
        }
    }

    /// 读版本：本机如存在 ZZZ 引擎，其版本必须可读且是四段数字
    #[test]
    fn 读版本_zzz引擎可读() {
        let p = std::path::PathBuf::from(
            r"D://Program Files//miHoYo Launcher//games//ZenlessZoneZero Game//nvngx_dlssg.dll",
        );
        if p.is_file() {
            let v = 读文件版本(&p).expect("ZZZ dlssg 版本应可读");
            assert!(v.0 >= 300, "版本异常：{v:?}");
            assert!(版本满足(帧生成引擎名, v), "ZZZ dlssg 版本未达标：{v:?}");
        }
    }

    /// 游戏扫描：不 panic；若扫到 ZZZ，其 dlssg 版本必须达标（回归防线）
    #[test]
    fn 游戏扫描_不panic_且zzz达标() {
        for 名 in [帧生成引擎名, DLAA引擎名] {
            let 候选 = 扫描游戏引擎(名);
            for (来源, p, v) in &候选 {
                if 来源.contains("Zenless") && 名 == 帧生成引擎名 {
                    let vv = v.expect("ZZZ 引擎版本应可读");
                    assert!(版本满足(名, vv), "ZZZ {名} 版本 {vv:?} 未达标");
                }
                assert!(p.exists());
            }
        }
    }

    /// 下载常量自洽：压缩分片算术关系、原始大小锚点、SHA 格式（防「改一半」回归）
    #[test]
    fn dlss下载常量自洽() {
        assert_eq!(DLSS分片数, 2);
        assert_eq!(DLSSG分片数, 2);
        assert!(
            DLSS分片大小 + DLSS末片大小 < DLSS大小,
            "dlss 压缩分片总长应小于原始大小（15,407,311+15,407,312 < 58,830,448）"
        );
        assert!(
            DLSS末片大小.abs_diff(DLSS分片大小) <= 1,
            "dlss 两片是同一 gz 流切半，长度差 ≤1"
        );
        assert!(
            (DLSSG分片数 as u64) * DLSSG分片大小 < DLSSG大小,
            "dllsg 压缩分片总长应小于原始大小（2 × 1,855,924 < 7,499,376）"
        );
        assert_eq!(DLSSG大小, 7_499_376);
        assert_eq!(DLSS大小, 58_830_448);
        assert_eq!(DLSSG_SHA256.len(), 64, "SHA256 应为 64 hex");
        assert_eq!(DLSS_SHA256.len(), 64);
        assert!(DLSSG直链源.ends_with(".dll"));
        assert!(DLSS分片源.ends_with('/'));
        assert!(DLSS源列表.len() >= 2, "DLSS 引擎分片应两云互备");
        assert!(DLSS源列表.iter().any(|s| s.contains("106.55.18.169")));
    }

    /// 确保链实测：收纳目录缺引擎时，应从本机来源（驱动/游戏名单）自动就位。
    /// 环境感知：本机来源也没有 → 跳过（不污染陌生环境）。
    #[test]
    fn 确保链_缺时从本机来源自动就位() {
        for 名 in [帧生成引擎名, DLAA引擎名] {
            if 本地帧生成引擎(名).is_file() {
                continue; // 已就位不重测
            }
            let 有来源 = 扫描本机引擎(名)
                .iter()
                .any(|(_, v)| v.map(|v| 版本满足(名, v)).unwrap_or(false))
                || 扫描游戏引擎(名)
                    .iter()
                    .any(|(_, _, v)| v.map(|v| 版本满足(名, v)).unwrap_or(false));
            if !有来源 {
                continue;
            }
            let r = 确保帧生成引擎(名);
            assert!(r.is_ok(), "确保失败：{r:?}");
            assert!(本地帧生成引擎(名).is_file(), "确保后仍未就位：{名}");
            // 复制来的版本必须达标
            let v = 读文件版本(&本地帧生成引擎(名)).expect("就位引擎版本应可读");
            assert!(版本满足(名, v), "就位版本未达标：{名} {v:?}");
        }
    }

    /// 路径函数只做拼接，不 panic（不依赖实际文件是否存在）
    #[test]
    fn 路径函数_不panic() {
        let _ = 系统引擎路径();
        let _ = 系统核心路径();
        let _ = 本地引擎();
        let _ = 判断引擎是否可用();
    }

    /// 真插件下载抽查（手动跑：`cargo test --release -- --ignored 真插件下载`）：
    /// CUDA 工具（`cuda/` 直链）+ DLSS 两工具与两引擎（压缩分片）全走真实服务器；
    /// 落盘到测试 exe 旁收纳目录，跑完自动清。本机专用（联网）。
    #[test]
    #[ignore]
    fn 真插件下载_全通道抽查() {
        use crate::engine::ffmpeg_setup as F;
        let 校对 = |名: &str, 大小: u64, sha: &str| {
            let p = F::依赖目录().join(名);
            assert_eq!(std::fs::metadata(&p).unwrap().len(), 大小, "{名} 大小不符");
            let mut h = F::Sha256::new();
            h.update(&std::fs::read(&p).unwrap());
            assert_eq!(F::十六进制(&h.finish()), sha, "{名} SHA 不符");
        };

        // ① CUDA 超分工具（cuda/ 直链，未压缩）
        let mut 报1 = |_: u64, _: u64| {};
        下载工具(工具名, &mut 报1).unwrap();
        校对(工具名, DLISR工具大小, DLISR工具_SHA256);

        // ② DLSS 帧生成工具（dlss/ 直链，未压缩）
        let mut 报2 = |_: u64, _: u64| {};
        下载工具(帧生成工具名, &mut 报2).unwrap();
        校对(帧生成工具名, ZT工具大小, ZT工具_SHA256);

        // ③ DLSS 两引擎（压缩分片：拉 2 片 → 拼接 → 解压 → SHA）
        let mut 报3 = |_: u64, _: u64| {};
        下载引擎(帧生成引擎名, &mut 报3).unwrap();
        校对(帧生成引擎名, DLSSG大小, DLSSG_SHA256);
        let mut 报4 = |_: u64, _: u64| {};
        下载引擎(DLAA引擎名, &mut 报4).unwrap();
        校对(DLAA引擎名, DLSS大小, DLSS_SHA256);

        // 清场：测试落盘的 4 个文件删掉（分片缓存目录由核心自动清）
        for 名 in [工具名, 帧生成工具名, 帧生成引擎名, DLAA引擎名] {
            let _ = std::fs::remove_file(F::依赖目录().join(名));
        }
    }
}
