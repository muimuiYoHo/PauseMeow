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
//! | 工具 `dlisr_upscale.exe` | 自研（528KB，`dlisr_upscale.cpp` 编译） | 内嵌在应用字节里，运行时释放到收纳目录 |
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
/// 内嵌的工具字节 —— `dlisr_upscale.cpp` 的编译产物（MSYS2 g++ -O2 -static 全静态）。
/// 更新工具时重新编译并替换 `assets/dlisr_upscale.exe` 即可（大小变化会自动重释放）。
const 工具字节: &[u8] = include_bytes!("../../assets/dlisr_upscale.exe");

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
pub fn 引擎可用() -> bool {
    本地引擎().is_file() || 系统引擎路径().is_some()
}

/// 确保工具就位（内嵌字节释放到收纳目录；大小一致则跳过）。
///
/// 先写 `.tmp` 再改名：避免写到一半被中断留半个 exe。
pub fn 确保工具() -> Result<PathBuf, String> {
    let 目标 = crate::engine::ffmpeg_setup::依赖目录().join(工具名);
    if let Ok(m) = std::fs::metadata(&目标) {
        if m.len() == 工具字节.len() as u64 {
            return Ok(目标);
        }
    }
    let 目录 = crate::engine::ffmpeg_setup::依赖目录();
    std::fs::create_dir_all(&目录).map_err(|e| format!("创建收纳目录失败：{e}"))?;
    let 暂 = 目录.join(format!("{工具名}.tmp"));
    std::fs::write(&暂, 工具字节).map_err(|e| format!("写入超分工具失败：{e}"))?;
    // Windows 上改名到已存在目标会失败：先删旧的
    let _ = std::fs::remove_file(&目标);
    std::fs::rename(&暂, &目标).map_err(|e| format!("部署超分工具失败：{e}"))?;
    Ok(目标)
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

#[cfg(test)]
mod tests {
    use super::*;

    /// 内嵌工具必须是完整非空字节（构建期就固定了，这里防止资产丢失）
    #[test]
    fn 内嵌工具_非空且像可执行() {
        assert!(工具字节.len() > 100_000, "工具字节异常小：{}", 工具字节.len());
        assert_eq!(&工具字节[..2], b"MZ", "不是 PE 可执行文件");
    }

    /// 路径函数只做拼接，不 panic（不依赖实际文件是否存在）
    #[test]
    fn 路径函数_不panic() {
        let _ = 系统引擎路径();
        let _ = 系统核心路径();
        let _ = 本地引擎();
        let _ = 引擎可用();
    }
}
