//! 引擎文案喵 用户能看到的阶段 指标 结果都在这里

#![allow(non_snake_case, non_upper_case_globals)]

pub const 阶段_导出准备: &str = "准备导出…";

pub const 阶段_导出查关键帧: &str = "检查关键帧是否对齐…";

pub const 阶段_导出读源参数: &str = "读取源视频参数…";

pub fn 拼装日志_源码参数(编码: Option<&str>, 码率_kbps: Option<u32>) -> String {
    match (编码, 码率_kbps) {
        (Some(c), Some(k)) => format!("源视频参数：{c} · {k} kb/s"),
        (Some(c), None) => format!("源视频参数：{c}（源未标码率）"),
        _ => "源视频参数没探测到（编码器按默认档走）".to_owned(),
    }
}

pub fn 阶段_导出抽片段(当前: usize, 共: usize) -> String {
    format!("直通：抽取片段 {当前}/{共}")
}

pub fn 阶段_导出剪音频(当前: usize, 共: usize) -> String {
    if 共 == 0 {
        "剪音频（原样复制）…".to_owned()
    } else {
        format!("剪音频 {当前}/{共}（原样复制）")
    }
}

pub const 阶段_导出混流: &str = "音视频混流…";

pub const 阶段_导出完整音频: &str = "导出完整音频（MP3）…";

pub const 阶段_导出失败: &str = "导出失败";

pub fn 阶段_导出完成(秒: f32) -> String {
    format!("导出完成，用时 {秒:.1} 秒")
}

pub fn 阶段_导出编码块(当前: usize, 共: usize) -> String {
    format!("重编码 第 {当前}/{共} 块…")
}

pub fn 阶段_导出编码并行(路: usize) -> String {
    format!("重编码（{路} 路并行）…")
}

pub fn 阶段_AI超分(已: usize, 共: usize) -> String {
    format!("AI 超分 {已}/{共} 帧…")
}

pub fn 拼装日志_吸附结果(
    原区间数: usize,
    新区间数: usize,
    多留帧: usize,
    合并数: usize,
) -> String {
    if 合并数 == 0 {
        format!("切点吸附：{原区间数} 个区间已全部对齐到关键帧，代价是多留 {多留帧} 帧（属漏删）")
    } else {
        format!(
            "切点吸附：{原区间数} → {新区间数} 个区间；其中 {合并数} 段暂停太短、\
             夹在两个关键帧之间（无损删不掉），已整段保留。多留 {多留帧} 帧（属漏删）"
        )
    }
}

pub const 日志_音频复制流: &str = "音频按原样复制（不重编码）";

pub fn 拼装日志_音频复制流回退(错: String) -> String {
    format!("音频复制流不可行（{错}），改为重编码 AAC")
}

pub fn 拼装日志_完整音频已导出(路径: &str) -> String {
    format!("完整音频已导出：{路径}")
}

pub fn 拼装日志_完整音频复制(编码: &str) -> String {
    format!("音频按原格式复制（{编码}，未重编）")
}

pub fn 拼装日志_完整音频复制回退(错: String) -> String {
    format!("音频原格式复制不可行（{错}），改为无损 FLAC")
}

pub fn 拼装日志_完整音频转flac(编码: &str) -> String {
    format!("源音频为 {编码}（PR 兼容性不稳定），改为无损 FLAC 导出")
}

pub fn 拼装日志_完整音频失败(错: String) -> String {
    format!("完整音频导出失败（{错}）—— 视频已照常输出")
}

pub fn 拼装日志_直通失败回退(错: String) -> String {
    format!("关键帧直通失败（{错}），自动转视觉无损重编码")
}

pub fn 拼装日志_编码器不可用(想用: &str, 退回: &str) -> String {
    format!("ffmpeg 不含 {想用}，退回 {退回}")
}

pub fn 拼装日志_帧哈希表(n: usize) -> String {
    format!("帧哈希表：{n} 帧（导出快进锚定用）")
}

pub fn 拼装日志_v2锚定成功(路: usize, t0: f64, f0: usize) -> String {
    format!("⏩ 并行路 {路} 快进锚定成功：-ss {t0:.6}（落点帧 {f0}，省 {f0} 帧解码）")
}

pub fn 拼装日志_v2锚定未果(路: usize, 原因: &str) -> String {
    format!("⏩ 并行路 {路} 快进锚定未果（{原因}）——按全解导出")
}

pub fn 拼装日志_单遍耗时(名: &str, 秒: f32) -> String {
    format!("{名} 用时 {秒:.1} s")
}

pub fn 拼装日志_HUD帧数不符(得到: usize, 期望: usize) -> String {
    format!("HUD 帧数 {得到} 与帧差帧数 {期望} 对不上，整份 HUD 作废，本次只按「冻结」判定")
}

pub const 导出失败_无保留区间: &str = "没有可保留的区间（整段都被判成删除了？）";

pub const 导出失败_无产出: &str = "ffmpeg 跑完了但没有产出文件";

pub const 导出失败_引擎缺失: &str =
    "未检测到 AI 超分引擎（需要安装 NVIDIA App；引擎是硬件自带能力，借用系统组件、不随本工具分发）；或改用 CPU / GPU / CUDA 档";

pub fn 拼装日志_高位深降位(位深: u8) -> String {
    let 称呼 = if 位深 <= 16 {
        format!("{位深}bit")
    } else {
        "高位深".to_owned()
    };
    format!("源视频为 {称呼}，已静默降为 8bit 编码（直通不受影响）")
}

pub fn 指标行(帧数: usize, 用时秒: f32, 素材fps: f32, 地板: Option<f64>) -> String {
    let 秒 = (用时秒 as f64).max(1e-9);
    let 实时 = if 素材fps > 0.0 {
        (帧数 as f64 / 素材fps as f64) / 秒
    } else {
        0.0
    };
    let mut s = format!("{用时秒:.1}s · {实时:.1}× 实时");
    if let Some(地) = 地板.filter(|v| v.is_finite() && *v > 0.0) {
        let 实际 = 帧数 as f64 / 秒;
        s.push_str(&format!(
            " · 帧效率 {:.1}%（纯解码 {:.0} 帧/秒）",
            实际 / 地 * 100.0,
            地
        ));
    }
    s
}

pub fn 导出成功_直通(帧: usize, 用时秒: f32, 素材fps: f32, 地板: Option<f64>) -> String {
    format!(
        "关键帧无损直通完成，共 {帧} 帧（零重编码、零画质损失）\n{}",
        指标行(帧, 用时秒, 素材fps, 地板)
    )
}

pub fn 导出成功_重编码(
    帧: usize,
    编码器: &str,
    用时秒: f32,
    素材fps: f32,
    地板: Option<f64>,
) -> String {
    format!(
        "视觉无损重编码完成，共 {帧} 帧（crf14/cq17 视觉无损），编码器 {编码器}\n{}",
        指标行(帧, 用时秒, 素材fps, 地板)
    )
}

pub fn 完成文案_直通(输出路径: &str, 指标: &str) -> String {
    format!("导出完成（关键帧直通；{指标}）：{输出路径}")
}

pub fn 完成文案_重编码(输出路径: &str, 编码器: &str, 指标: &str) -> String {
    format!("导出完成（视觉无损重编码 · {编码器}；{指标}）：{输出路径}")
}

pub const 日志_模板加载失败: &str = "游戏 HUD 模板加载失败";

pub fn 拼装日志_帧差完成(帧: usize) -> String {
    format!("帧差完成：{} 帧", 帧)
}

pub fn 拼装日志_HUD完成(帧: usize) -> String {
    format!("HUD 识别完成：{} 帧", 帧)
}

pub fn 拼装日志_跳帧统计(skip: usize, 总帧: usize, 实算: usize) -> String {
    let 省 = if 总帧 > 0 {
        100.0 - (实算 as f32 / 总帧 as f32) * 100.0
    } else {
        0.0
    };
    format!(
        "跳帧 x{skip}：实际分析 {实算} / {总帧} 帧（省 {:.0}%）",
        省.max(0.0)
    )
}

pub fn 拼装日志_模板失败退回顾(错误: String) -> String {
    format!("{}（{}），退回纯帧差判据", 日志_模板加载失败, 错误)
}

pub fn 拼装日志_地板已测(fps: f64) -> String {
    format!(
        "帧效率基准：本视频纯解码 {fps:.0} 帧/秒（已记住——此后分析/导出的完成信息将带帧效率）"
    )
}

pub const 阶段_探测视频: &str = "探测视频";

pub const 阶段_准备分析: &str = "准备分析…";

pub const 阶段_解码分析: &str = "解码分析…";

pub const 阶段_响度: &str = "音频响度分析…";

pub fn 拼装日志_响度(n: usize) -> String {
    format!("音频响度：{n} 帧点（时间轴音频轨）")
}

pub fn 阶段_帧差(当前: usize, 总数: Option<usize>) -> String {
    match 总数 {
        Some(t) => format!("① 帧差 {} / {} 帧", 当前, t),
        None => format!("① 帧差 {} 帧", 当前),
    }
}

pub fn 阶段_HUD(当前: usize, 总数: Option<usize>) -> String {
    match 总数 {
        Some(t) => format!("② HUD 识别 {} / {} 帧", 当前, t),
        None => format!("② HUD 识别 {} 帧", 当前),
    }
}

pub const 阶段_并行分析: &str = "喵正在努力分析喵 o(*^▽^*)┛";

pub const 阶段名_帧差: &str = "帧差";

pub const 阶段名_HUD: &str = "HUD";

pub fn 阶段_完成耗时(毫秒每帧: f64) -> String {
    format!("完成 · {:.2} ms/帧", 毫秒每帧)
}

pub fn 阶段_合并分析(当前: usize, 总数: Option<usize>) -> String {
    match 总数 {
        Some(t) => format!("合并分析 {} / {} 帧", 当前, t),
        None => format!("合并分析 {} 帧", 当前),
    }
}

pub fn 拼装日志_耗时分解(遍: &str, 读秒: f64, 算秒: f64, 帧: usize) -> String {
    format!("{遍}用时分解：读帧(解码+管道) {读秒:.1}s · 本地计算 {算秒:.1}s · {帧} 帧")
}

pub fn 拼装日志_合并细分(差秒: f64, 拆秒: f64, ncc秒: f64, ncc次: usize) -> String {
    let 每次 = if ncc次 > 0 {
        ncc秒 * 1000.0 / ncc次 as f64
    } else {
        0.0
    };
    format!(
        "合并链细分：帧差状态机 {差秒:.1}s · 拆帧 {拆秒:.1}s · NCC {ncc秒:.1}s（{ncc次} 次 · {每次:.2} ms/次）"
    )
}

pub fn 拼装日志_合并细分池(
    差秒: f64,
    拆秒: f64,
    ncc秒: f64,
    ncc次: usize,
    池线程: usize,
    池等秒: f64,
    池尾秒: f64,
) -> String {
    let 每次 = if ncc次 > 0 {
        ncc秒 * 1000.0 / ncc次 as f64
    } else {
        0.0
    };
    format!(
        "合并链细分：帧差状态机 {差秒:.1}s · 拆帧 {拆秒:.1}s · NCC {ncc秒:.1}s CPU（{ncc次} 次 · {每次:.2} ms/次 · {池线程} 线程池 · 背压 {池等秒:.1}s · 收尾 {池尾秒:.1}s）"
    )
}

pub fn 拼装日志_合并链退两遍(因: &str) -> String {
    format!("合并链（单解码双输出）未启用（{因}），本次按两遍分析")
}

pub fn 拼装日志_工作池(线程数: usize, 进池帧: usize) -> String {
    format!("HUD 走工作池：{线程数} 线程 · {进池帧} 帧进池")
}

pub fn 拼装日志_流水线启动(池: usize) -> String {
    let 池说明 = if 池 >= 2 {
        format!("，工作池 {池} 线程")
    } else {
        "（工作池已关 —— SIMD 化后实测无收益）".to_owned()
    };
    format!(
        "已启用流水线：帧差与 HUD 重叠运行{池说明}\n· 第 2 遍的解码管道提前启动、按帧号待命\n· 第 1 遍每定好一帧的掩码就通知第 2 遍（帧号天然对齐，无需预估/校验）"
    )
}

pub fn 拼装日志_流水线未生效(原因: &str) -> String {
    format!("两遍流水线已开但未生效，本次按关闭运行：{原因}")
}

pub fn 拼装日志_段版未启用(段数: usize, 因: &str) -> String {
    format!("并行分段数已设（{段数} 段）但本次未启用：{因}")
}

pub fn 拼装日志_NCC硬件(短名: &str, 就绪: bool) -> String {
    if 就绪 {
        format!("NCC 计算硬件：{短名}")
    } else {
        format!("NCC 计算硬件：{短名} 我没做")
    }
}

pub fn 拼装日志_探测帧数(总帧数: usize, 探测耗时毫秒: f64) -> String {
    if 探测耗时毫秒.is_finite() && 探测耗时毫秒 < 1000.0 {
        format!("视频共 {总帧数} 帧（探测用时 {探测耗时毫秒:.0} ms）")
    } else if 探测耗时毫秒.is_finite() {
        format!(
            "视频共 {总帧数} 帧（探测用时 {:.2} s）",
            探测耗时毫秒 / 1000.0
        )
    } else {
        format!("视频共 {总帧数} 帧（探测用时未知）")
    }
}

pub fn 拼装日志_分析硬件(解码方案: &str, 计算方案: &str, 备注: &str) -> String {
    if 备注.is_empty() {
        format!("分析硬件：解码 {解码方案} · 计算 {计算方案}")
    } else {
        format!("分析硬件：解码 {解码方案} · 计算 {计算方案} —— {备注}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 阶段_帧差_含总数与不含总数() {
        assert_eq!(阶段_帧差(3, Some(10)), "① 帧差 3 / 10 帧");
        assert_eq!(阶段_帧差(3, None), "① 帧差 3 帧");
    }

    #[test]
    fn 阶段_完成耗时_两位小数() {
        assert_eq!(阶段_完成耗时(12.5), "完成 · 12.50 ms/帧");
        assert_eq!(阶段_完成耗时(0.0), "完成 · 0.00 ms/帧");
    }

    #[test]
    fn 指标行_基本口径含实时倍率() {

        let s = 指标行(60, 1.0, 30.0, None);
        assert!(s.contains("1.0s"), "{s}");
        assert!(s.contains("2.0× 实时"), "{s}");
        assert!(!s.contains("帧效率"), "没有地板数据时不该出现帧效率：{s}");
    }

    #[test]
    fn 指标行_地板给帧效率() {

        let s = 指标行(60, 1.0, 30.0, Some(120.0));
        assert!(s.contains("帧效率 50.0%"), "{s}");
        assert!(s.contains("纯解码 120 帧/秒"), "{s}");
    }

    #[test]
    fn 指标行_极端输入不除零不崩溃() {
        for (帧, 用, fps, 地) in [
            (0usize, 0.0f32, 0.0f32, None),
            (1, 0.0, 0.0, Some(0.0)),
            (60, 1.0, 30.0, Some(f64::NAN)),
            (60, 1.0, 30.0, Some(f64::INFINITY)),
        ] {
            let s = 指标行(帧, 用, fps, 地);
            assert!(!s.is_empty());
            assert!(s.contains("× 实时"), "{s}");
        }
    }

    #[test]
    fn 导出成功_直通_带帧数与指标() {
        let s = 导出成功_直通(120, 2.0, 60.0, None);
        assert!(s.contains("共 120 帧"), "{s}");
        assert!(s.contains("零重编码"), "{s}");
        assert!(s.contains("× 实时"), "{s}");
    }

    #[test]
    fn 拼装日志_单遍耗时_格式稳定() {
        assert_eq!(拼装日志_单遍耗时("帧差", 1.26), "帧差 用时 1.3 s");
    }

    #[test]
    fn 阶段_导出编码_块与并行() {
        assert_eq!(阶段_导出编码块(2, 4), "重编码 第 2/4 块…");
        assert_eq!(阶段_导出编码并行(4), "重编码（4 路并行）…");
    }

    #[test]
    fn 导出失败文案_非空且互不重复() {
        let 全部 = [导出失败_无保留区间, 导出失败_无产出, 导出失败_引擎缺失];
        for s in 全部 {
            assert!(!s.is_empty());
        }
        let mut 集 = std::collections::HashSet::new();
        for s in 全部 {
            assert!(集.insert(s), "失败文案重复：{s}");
        }
    }

    #[test]
    fn 阶段_HUD_含总数与不含总数() {
        assert_eq!(阶段_HUD(5, Some(20)), "② HUD 识别 5 / 20 帧");
        assert_eq!(阶段_HUD(5, None), "② HUD 识别 5 帧");
    }
}

#[cfg(test)]
mod 完成文案测试 {
    use super::*;

    #[test]
    fn 完成文案_直通_含路径与指标() {
        let s = 完成文案_直通("D:/out.mp4", "1.0s · 2.0× 实时");
        assert!(s.contains("关键帧直通"), "{s}");
        assert!(s.contains("D:/out.mp4"), "{s}");
        assert!(s.contains("2.0× 实时"), "{s}");
    }

    #[test]
    fn 完成文案_重编码_含编码器() {
        let s = 完成文案_重编码("D:/out.mp4", "hevc_nvenc", "0.5s · 4.0× 实时");
        assert!(s.contains("视觉无损重编码"), "{s}");
        assert!(s.contains("hevc_nvenc"), "{s}");
        assert!(s.contains("4.0× 实时"), "{s}");
    }
}
