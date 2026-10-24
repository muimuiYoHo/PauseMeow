//! 信息码和固定文案喵 码只增不减 千万别复用

macro_rules! 定义信息码 {
    ($( $(#[$文档:meta])* $名:ident => $码值:literal, $固定文案:literal ),* $(,)?) => {
        $(
            $(#[$文档])*
            pub const $名: &str = $码值;
        )*

        #[allow(dead_code)]
        pub const 全部码: &[(&str, &str, &str)] = &[ $( (stringify!($名), $码值, $固定文案) ),* ];

        pub fn 查询固定文案(信息码: &str) -> &'static str {
            match 信息码 { $( $码值 => $固定文案, )* _ => "", }
        }
    };
}

定义信息码! {

    未找到ffmpeg => "Error-Core-001", "未找到 ffmpeg",

    未取到帧 => "Error-Core-002", "一帧都没取到",

    程序崩溃 => "Error-Core-003", "",

    /// 便携目录骨架（喵干活的依赖/…）创建失败；启动不中断但便携布局不可用
    目录骨架失败 => "Error-Core-004", "依赖目录创建失败: ",

    会话开始 => "Info-Core-001", "",

    启动计时 => "Info-Core-002", "",

    用法提示 => "Info-Core-003", "用法: ",

    调试帧 => "Info-Core-004", "帧: ",

    截图请求 => "Info-Core-005", "",

    截图已存 => "Info-Core-006", "截图已存: ",

    设备信息 => "Info-Core-007", "设备：",

    采集选择 => "Info-Core-011", "信息采集：用户",

    采集上报 => "Info-Core-012", "信息采集上报：",

    分析开始 => "Info-Data-001", "开始真实分析: ",

    分析帧数 => "Info-Data-002", "",

    分析硬件 => "Info-Data-003", "",

    分析CPU线程 => "Info-Data-004", "",

    分析跳帧策略 => "Info-Data-005", "",

    段版GPU行 => "Info-Data-006", "",

    段版确认行 => "Info-Data-007", "",

    段版拼接行 => "Info-Data-008", "",

    段版细分行 => "Info-Data-009", "",

    GPU混合高位深 => "Info-Data-010", "GPU 混合：高位深源（10bit+）——canvasgrab 不支持 p010，本会话段版全 CPU 跑",

    GPU混合像素基线 => "Info-Data-011", "GPU 混合：像素基线统一为「不跳去块滤波」（NVDEC 无法 skip_lf；与软解全滤波逐字节一致）",

    分析完成 => "Info-Data-012", "分析完成: ",

    新建项目 => "Info-Data-014", "新建项目：",

    存档已保存 => "Info-Data-017", "存档已保存：",

    存档保存失败 => "Info-Data-018", "存档保存失败：",

    打开存档 => "Info-Data-019", "打开存档：",

    分析参数快照 => "Info-Data-021", "分析参数：",

    导出完成 => "Info-Export-001", "",

    导出结果弹窗 => "Info-Export-002", "弹出导出结果窗",

    开始导出 => "Info-Export-003", "",

    导出失败 => "Info-Export-004", "导出失败：",

    导出参数快照 => "Info-Export-005", "导出参数：",

    下载MUI => "Info-Plugin-001", "开始下载 mui",

    刷新组件快照 => "Info-Plugin-003", "刷新组件快照",

    下载插件开始 => "Info-Plugin-004", "开始下载插件：",

    插件下载完成 => "Info-Plugin-005", "下载完成：",

    插件下载失败 => "Info-Plugin-006", "下载失败：",

    亚克力成功 => "Info-UI-001", "",
    #[allow(dead_code)]
    颜色热更新 => "Info-UI-002", "颜色.ini 变了，已热更新",

    切换页面 => "Info-UI-005", "切到",

    切换主题 => "Info-UI-006", "主题切换：",

    打开插件窗 => "Info-UI-007", "打开插件窗",

    #[allow(dead_code)]
    打开选择器 => "Info-UI-008", "打开文件选择器",

    插件详情 => "Info-UI-009", "打开插件详情：",

    打开关于页 => "Info-UI-010", "打开关于页：",

    系统对话框 => "Info-UI-011", "",

    恢复性能设置 => "Info-UI-012", "设置恢复：",

    通知被抑制 => "Info-Notify-001", "",

    关闭窗口超时 => "Warn-Core-001", "",

    信息采集失败 => "Warn-Core-002", "信息采集失败：",

    启用跳过去块滤波 => "Warn-Data-001", "已启用跳过去块滤波,像素值可能会变，约 0.6% 的帧可能会翻转，问题不大，但还是尽量人工复核 （＞人＜；）",

    段版段失败 => "Warn-Data-002", "",

    段版缺段 => "Warn-Data-003", "",

    GPU混合缺MUI => "Warn-Data-004", "GPU 混合：设了 --gpu-seg 但没找到 ffmpeg_mui ——本会话按全 CPU 跑",

    存档源丢失 => "Warn-Data-005", "",

    通知发送失败 => "Warn-Notify-001", "",

    亚克力失败 => "Warn-UI-001", "亚克力没开成：",

    截图存盘失败 => "Warn-UI-002", "截图存盘失败: ",

    窗口风格切换失败 => "Warn-UI-003", "子窗口风格切换失败：",

    解码管道无输出 => "Error-Data-001", "ffmpeg 没有给出标准输出",

    解码管道失败 => "Error-Data-002", "",

    模板加载失败 => "Warn-Core-003", "",

    自定义FFmpeg路径保存失败 => "Warn-Core-004", "",

    超分引擎复制失败 => "Warn-Core-005", "",

    自检失败 => "Warn-Core-006", "",

    微型签名不可用 => "Warn-Data-006", "微型签名不可用（该分析路径未采集）——类型判定降级为缓冲处理",

    分析链降级 => "Warn-Data-007", "",

    HUD帧数不符 => "Warn-Data-008", "",

    存档操作失败 => "Warn-Data-009", "",

    NCC工作池失败 => "Warn-Data-010", "",

    段版回退单片 => "Warn-Data-011", "段版失败，本次回退单管道合并链（宁慢勿错，原因见上）",

    混合档掩码失效 => "Warn-Data-012", "混合档下跳帧掩码没用，不是失效了",

    工作池退回 => "Warn-Data-013", "工作池启动失败，本次退回串行 HUD",

    零拷贝链回退 => "Warn-Export-001", "⚠ 零拷贝链失败，自动回退标准硬解链重试",

    缺导出滤镜 => "Warn-Export-002", "⚠ 当前引擎缺导出滤镜（setpts/fps/trim/concat）——重编码可能失败；请在「额外组件」窗口下载完整版 ffmpeg",

    快进锚定未果 => "Warn-Export-003", "",

    音频链降级 => "Warn-Export-004", "",

    导出引擎切换 => "Warn-Export-005", "",

    编码器不可用 => "Warn-Export-006", "",

    没有可导出源视频 => "Warn-Export-007", "没有可导出的源视频",

    直通回退 => "Warn-Export-008", "保留区间没有全部落在关键帧上，转视觉无损重编码",

    ffmpeg候选不可用 => "Warn-Plugin-001", "",

    组件下载失败 => "Warn-Plugin-002", "",

    /// 内置插件清单解析/校验被拒（T0-07）；该插件禁用，宿主照常启动
    内置清单被拒 => "Warn-Plugin-003", "内置插件清单被拒，已禁用：",

    /// 插件启用 ini 读取失败（T0-07）；按全部默认启用降级
    插件启用读取失败 => "Warn-Plugin-004", "插件启用状态读取失败，按默认启用处理：",

    分析进度快照 => "Info-Data-022", "",

    存档打开详情 => "Info-Data-023", "",

    帧生成引擎就位 => "Info-Export-006", "帧生成引擎已就位（nvngx_dlssg.dll，借用组件）",

    DLAA引擎就位 => "Info-Export-007", "DLAA 引擎已就位（nvngx_dlss.dll，借用组件）",

    快进锚定成功 => "Info-Export-008", "",

    音频链快照 => "Info-Export-009", "",

    导出准备快照 => "Info-Export-010", "",

    高位深降位 => "Info-Export-011", "",

    输入侧硬解 => "Info-Export-012", "输入侧硬解：NVDEC 零拷贝链（-hwaccel_output_format cuda）",

    导出进度快照 => "Info-Export-013", "",

    直通无引擎 => "Info-Export-014", "当前可用 ffmpeg 都不支持 showinfo/concat —— 跳过关键帧直通与吸附（转视觉无损重编码）",

    源无音频 => "Info-Export-015", "源视频没有音频轨，将补一条等长静音",

    源无音频完整导出 => "Info-Export-016", "源视频没有音频轨 —— 无法导出完整音频（视频照常输出）",

    分析结果已回传 => "Info-Core-013", "分析结果已回传界面（预览/时间轴就绪）",

    启动参数快照 => "Info-Core-014", "",

    超分引擎已复制 => "Info-Core-015", "AI 超分引擎已从 NVIDIA App 复制到本地（56MB，仅首次；借用系统组件，不随本工具分发）",

    自定义FFmpeg路径 => "Info-Core-016", "",

    焦点调试 => "Info-Core-017", "",

    性能默认已填入 => "Info-UI-013", "性能参数已填入历史最优默认（4 段 + GPU 混合·中后段 + 满线程 + 导出 GPU）",

    性能设置已恢复 => "Info-UI-014", "已恢复上次的性能设置（改哪个点哪个，改完自动记住）",

    拖入文件 => "Info-UI-015", "拖入文件:",

    自动补下载MUI => "Info-Plugin-007", "自动补下载：ffmpeg_mui 缺失且 GPU 混合已启用 —— 正在从云端补下载……",

    开始下载MUI组件 => "Info-Plugin-008", "开始从云端下载 ffmpeg_mui（约 22MB）……",

    开始下载AI引擎 => "Info-Plugin-009", "开始从云端下载 AI 引擎（帧生成 ~7.2MB / DLAA ~56MB，可断点续传）……",

    ffmpeg候选核查 => "Info-Plugin-010", "",

    组件下载进度 => "Info-Plugin-011", "",

    启动环境快照 => "Info-Core-018", "",

    日志目录排查 => "Info-Core-019", "日志目录: ",

    命令行模式 => "Info-Core-020", "命令行模式: ",

    窗口参数 => "Info-Core-021", "",

    渲染后端 => "Info-Core-022", "渲染后端: ",

    主题与字体 => "Info-Core-023", "主题与字体: ",

    界面初始化 => "Info-Core-024", "",

    首帧已绘制 => "Info-Core-025", "",

    状态心跳 => "Info-Core-026", "",

    播放状态 => "Info-Core-027", "",

    播放源 => "Info-Core-028", "播放源: ",

    性能设置已落盘 => "Info-Core-029", "",

    设置恢复详情 => "Info-Core-030", "设置恢复: ",

    窗口状态变化 => "Info-Core-031", "窗口状态: ",

    关闭请求 => "Info-Core-032", "",

    程序退出 => "Info-Core-033", "",

    快捷键 => "Info-Core-034", "快捷键: ",

    进度里程碑 => "Info-Core-035", "进度: ",

    阶段切换 => "Info-Core-036", "阶段: ",

    日志面板已挂载 => "Info-Core-037", "日志面板已挂载（面板最多 300 行）",

    自检完成 => "Info-Core-038", "自检完成: ",

    日志目录异常 => "Warn-Core-007", "",

    设置落盘失败 => "Warn-Core-008", "性能设置写盘失败: ",

    采集询问判定 => "Info-Core-039", "",

    采集窗口打开 => "Info-Core-040", "",

    采集窗口阶段 => "Info-Core-041", "",

    采集配置写入 => "Info-Core-042", "",

    采集加密 => "Info-Core-043", "",

    采集请求 => "Info-Core-044", "",

    采集响应 => "Info-Core-045", "",

    采集窗口关闭 => "Info-Core-046", "",

    采集配置读取失败 => "Warn-Core-009", "",

    /// 外观配置（配置/外观设置.json）损坏或读失败：回退默认三轴，启动不中断（T0-04）
    外观配置读取失败 => "Warn-Core-010", "外观配置读取失败: ",

    子窗口打开 => "Info-UI-016", "打开子窗口: ",

    子窗口关闭 => "Info-UI-017", "关闭子窗口: ",

    日志面板动作 => "Info-UI-018", "日志面板: ",

    下载进度 => "Info-Plugin-012", "下载进度: ",

    导出编码器 => "Info-Export-017", "导出编码器: ",
}

pub fn 拼装日志文本(信息码: &str, 附加文本: &str) -> String {
    let 固定文案 = 查询固定文案(信息码);
    if 固定文案.is_empty() {
        return 附加文本.to_owned();
    }
    if 附加文本.is_empty() {
        return 固定文案.to_owned();
    }
    format!("{固定文案}{附加文本}")
}

pub fn 记日志(信息码: &str, 附加文本: impl AsRef<str>) {
    crate::infrastructure::log::记日志(信息码, 拼装日志文本(信息码, 附加文本.as_ref()));
}

pub fn 静默记日志(信息码: &str, 附加文本: impl AsRef<str>) {
    crate::infrastructure::log::静默记日志(信息码, 拼装日志文本(信息码, 附加文本.as_ref()));
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn 码格式_全部合法() {
        let 合法域 = ["Data", "Export", "Plugin", "UI", "Core", "Notify"];
        for (名, 码, _) in 全部码 {
            let 段: Vec<&str> = 码.split('-').collect();
            assert_eq!(段.len(), 3, "{名} 不是三段式：{码}");
            assert!(matches!(段[0], "Info" | "Warn" | "Error"), "{名} 类型非法：{码}");
            assert!(合法域.contains(&段[1]), "{名} 域非法：{码}");
            assert_eq!(段[2].len(), 3, "{名} 序号不是 3 位：{码}");
            assert!(
                段[2].chars().all(|字符| 字符.is_ascii_digit()),
                "{名} 序号不是数字：{码}"
            );
        }
    }

    #[test]
    fn 码值_不重复() {
        let mut 已见 = HashSet::new();
        for (名, 码, _) in 全部码 {
            assert!(已见.insert(*码), "{名} 的 {码} 与其它码重复");
        }
    }

    #[test]
    fn 固定文案_拼装规则() {
        assert_eq!(拼装日志文本(分析开始, "x.mkv"), "开始真实分析: x.mkv");
        assert_eq!(拼装日志文本(打开插件窗, ""), "打开插件窗");
        assert_eq!(拼装日志文本(分析帧数, "视频共 600 帧"), "视频共 600 帧");
        assert_eq!(拼装日志文本("Info-Nope-999", "原样"), "原样");
        assert_eq!(查询固定文案(设备信息), "设备：");
        assert_eq!(查询固定文案("Info-Nope-999"), "");
    }
}

#[cfg(test)]
mod 拼装测试 {
    use super::*;

    #[test]
    fn 未知码_只输出附加文本() {
        assert_eq!(拼装日志文本("???-???-???", "附加"), "附加");
        assert!(拼装日志文本("???-???-???", "").is_empty());
    }

    #[test]
    fn 已知码_固定文案与附加文本相接() {
        let 固定 = 查询固定文案(打开存档);
        assert!(!固定.is_empty(), "打开存档应有固定文案");
        assert_eq!(拼装日志文本(打开存档, ""), 固定);
        assert_eq!(拼装日志文本(打开存档, "abc"), format!("{固定}abc"));
    }
}
