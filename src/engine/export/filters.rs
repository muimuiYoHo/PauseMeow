//! 滤镜图脚本、编码参数、硬解参数（从 export.rs 拆出）。纯参数拼装，不执行。

use std::path::Path;

/// 写一张 `trim + concat` 滤镜脚本，返回脚本路径。
///
/// ## 参数含义（与 Python 版 `_write_filter_script` 完全一致）
///
/// * `带音频` —— **滤镜图里是否画音频分支**。视频遍恒为 `false`
///   （音频已改走复制流，见模块头）；只有兜底的 `剪音频_重编` 会传 `true`。
/// * `音频输入序号` —— 0 = 用源里的音频；1 = 用补进来的 `anullsrc` 静音。
/// * `音频落地` —— 是否把 `[outa]` 真正 map 进输出。`false` 时接 `anullsink`
///   —— ⚠️ 这条路现在**只有兜底重编会走到**，而且实测会让 ffmpeg 收尾抛断言；
///   视频遍已经不用它了。
/// * `只音频` —— **只画音频分支**（直通路径单独剪音频时用）。
///   直通第 ③ 步只 `-map [outa]`，如果这里还画了 `[0:v]trim`+`concat v=1`，
///   `[outv]` 就没人接 → ffmpeg 报
///   `Filter concat has an unconnected output`（实测踩过）。
pub(super) fn 写滤镜脚本(
    路径: &Path,
    区间: &[(usize, usize)],
    fps: f32,
    带音频: bool,
    音频输入序号: usize,
    音频落地: bool,
) -> std::io::Result<()> {
    写滤镜脚本_模式(路径, 区间, fps, 带音频, 音频输入序号, 音频落地, false)
}

/// `只音频 = true` 时：只出 `atrim + concat(n:v=0:a=1)`，产物是 `[outa]`。
pub(super) fn 写滤镜脚本_只音频(
    路径: &Path,
    区间: &[(usize, usize)],
    fps: f32,
    音频输入序号: usize,
) -> std::io::Result<()> {
    写滤镜脚本_模式(路径, 区间, fps, true, 音频输入序号, true, true)
}

#[allow(clippy::too_many_arguments)]
pub(super) fn 写滤镜脚本_模式(
    路径: &Path,
    区间: &[(usize, usize)],
    fps: f32,
    带音频: bool,
    音频输入序号: usize,
    音频落地: bool,
    只音频: bool,
) -> std::io::Result<()> {
    let mut 行: Vec<String> = Vec::with_capacity(区间.len() * 2 + 2);
    let mut 标: Vec<String> = Vec::with_capacity(区间.len() * 2);
    for (i, (s, e)) in 区间.iter().enumerate() {
        // ── 只音频模式：跳过视频分支（否则 [outv] 悬空，见上文）──
        if !只音频 {
            // 视频按**帧号**切：不受容器时间基影响，比按秒切准。
            //
            // ⚠️ 末尾那个 `fps=` **不能少**（2026-10-10 实测踩到）：
            //    `trim` 切完 PTS 还带原时间戳，`setpts=PTS-STARTPTS` 只改 PTS、
            //    **不补帧时长**（duration 字段仍是原值/0）。libx264 不看这个，
            //    但 NVENC 的 VBR 是**按帧时长分配目标码率**的 —— 拿着坏掉的时长
            //    算出来的目标低了一个数量级，编码器于是"省"掉了 12 倍码率。
            //    同一段素材、同一套参数实测（1080p30 / 60s / hevc_nvenc）：
            //      | 滤镜链 | 体积 | SSIM | PSNR |
            //      |---|---|---|---|
            //      | trim + setpts（原状） | 1874 KB | 0.8888 | 9.54 dB |
            //      | trim + setpts + **fps=30** | 23248 KB | **0.9899** | **19.94 dB** |
            //    `fps=` 会把时间戳与帧时长重新铺平，NVENC 的码率控制才回到正轨。
            //    （CPU 侧 libx264 不受影响：同样条件下 1874 KB → 22348 KB 说的是
            //      "有没有 trim" 的差别，加不加 fps 基本不动。）
            行.push(format!(
                "[0:v]trim=start_frame={s}:end_frame={e},setpts=PTS-STARTPTS,fps={fps}[v{i}]"
            ));
            标.push(format!("[v{i}]"));
        }
        if 带音频 {
            // 音频只能按**秒**切（没有"帧"的概念），9 位小数避免累积误差。
            行.push(format!(
                "[{音频输入序号}:a]atrim=start={:.9}:end={:.9},asetpts=PTS-STARTPTS[a{i}]",
                *s as f64 / fps as f64,
                *e as f64 / fps as f64
            ));
            标.push(format!("[a{i}]"));
        }
    }
    // `v=` / `a=` 和输出标签都跟着实际画了几个分支走，**别写死 1**。
    // 只音频模式下 concat 只吐 `[outa]`；若还写 `[outv][outa]` 就多了一个
    // 不存在的标签，ffmpeg 会当成没被 map 的输出报错。
    let v = usize::from(!只音频);
    let a = usize::from(带音频);
    let 出口 = match (v, a) {
        (1, 1) => "[outv][outa]",
        (1, 0) => "[outv]",
        (0, 1) => "[outa]",
        _ => "",
    };
    行.push(format!(
        "{}concat=n={}:v={v}:a={a}{出口}",
        标.concat(),
        区间.len(),
    ));
    if 带音频 && !音频落地 {
        // 不要音频也必须把 outa 吃掉，否则报 "Error binding filtergraph inputs/outputs"
        行.push("[outa]anullsink".to_owned());
    }
    std::fs::write(路径, 行.join(";\n"))
}

/// 推一路「目标码率 + 上限」参数。
///
/// ## 为什么不能只给 `-b:v`（实测教训）
///
/// libx264 单给 `-b:v 2875k` 时它只当"平均目标"看 —— 实测一段 60s、
/// 源视频轨 **2875 kb/s** 的片子，输出跑到了 **3369 kb/s**，体积反而涨了 12%。
/// 加上 `-maxrate` / `-bufsize` 才能真正收住。
///
/// 编码参数 —— **视觉无损**（2026-10-17 修订；原「全链路数学无损」升级退役）。
///
/// 背景：数学无损（qp=0 / lossless）在 H.264 里**物理上强制 High 4:4:4 profile**，
/// 系统播放器/多数硬件解码器不认 444 → 用户实报「非 dlss 导出都是黑屏」。
/// 「数学无损」与「广泛可播」互斥 → 统一改「视觉无损」（用户拍板 2026-10-17）：
///
/// | 编码器 | 视觉无损参数 | 实测（vs 数学无损，seg10s） |
/// |---|---|---|
/// | libx264 | `-preset faster -crf 14` | 48.8dB（肉眼不可辨） |
/// | libx265 | `-preset faster -crf 16` | 同档惯例（HEVC lossless 亦退役） |
/// | `*_nvenc` | `-preset p1 -tune hq -rc vbr -cq 17` | 47.5dB（p5 档则 50.3dB） |
///
/// 体积 ≈1/3.6、全生态可播（High/Main profile）；「真无损」需求由「关键帧直通」档
/// 承担（-c copy 原样保留、可播）。历史（B99f/B102）：qp0 / nvenc lossless 曾逐像素
/// `inf`；史前「码率照抄源」有损档与 2× maxrate 标定见 git 历史与
/// `文档/CPU导出优化-preset与并行-2026-10-16.md` §6。
pub(super) fn 编码参数(编名: &str, 线程: usize) -> Vec<String> {
    // 用 `extend` 而不是 `+=`：`+=` 要求右边是 `Vec<String>`，
    // 而 `["-c:v".into(), …]` 会被推成 `Vec<&str>`（元素类型推断不出来）。
    // ═══ 视觉无损（2026-10-17 拍板，「数学无损」整体退役）═══════
    // 根因：x264 qp0 / nvenc lossless **物理上强制 High 4:4:4 profile**（H.264 规范），
    // 系统播放器/多数硬件解码器不认 444 → 「非 dlss 导出都黑屏」（用户实报）。
    // 「数学无损」与「广泛可播」互斥、无两全解 → 统一改「视觉无损」：
    // 实测（vs 数学无损，seg10s）：x264 crf14 = 48.8dB / nvenc cq17 = 47.5dB（p1）
    // ——肉眼不可辨；体积 ≈1/3.6；全生态可播（High profile）。
    // 「真无损」需求由「关键帧直通」档承担（-c copy 原样保留、逐字节无损、可播）。
    let mut v: Vec<String> = Vec::new();
    let 名 = 编名;
    if 名.ends_with("_nvenc") {
        // NVENC 视觉无损：cq17 恒定质量。p1 = 最快 preset（比 p5 快 22%、质量 -2.8dB，
        // 47.5dB 仍远超「不可辨」阈值——编码是普通链瓶颈，速度优先）。
        // （DLSS 链的编码不是瓶颈，保持 p5/cq17 的 50.3dB 高质量档。）
        v.extend(
            ["-c:v", 名, "-preset", "p1", "-tune", "hq", "-rc", "vbr", "-cq", "17"]
                .map(String::from),
        );
    } else if 名 == "libx265" {
        // HEVC 视觉无损（crf16 ≈ x264 crf14 同档；HEVC 的 lossless 也已退役）。
        v.extend(
            ["-c:v", "libx265", "-preset", "faster", "-crf", "16"].map(String::from),
        );
    } else {
        // libx264（含一切回退兜底）—— preset faster 保持速度，crf14 视觉无损。
        v.extend(["-c:v", "libx264", "-preset", "faster", "-crf", "14"].map(String::from));
    }
    // HEVC 一律打 `hvc1` 标签 —— 少了它 mp4 里会写成 `hev1`，
    // Apple 生态（QuickTime / Safari / iOS 相册）**直接不认**这个文件。
    // ⚠️ 这条以前只挂在 libx265 分支上，**漏了 hevc_nvenc**：
    //    GPU 档出 H.265 时同样是 hevc，同样需要这个标签。
    if 名 == "libx265" || 名.starts_with("hevc") {
        v.extend(["-tag:v", "hvc1"].map(String::from));
    }
    // 导出并行：每路显式线程数（`0` = 不写、沿用 auto —— 单路老行为；
    // B98c 实测 14×4 与 28×4 等价，2× 超订按路数分摊即可）。
    if 线程 > 0 {
        v.push("-threads".to_owned());
        v.push(线程.to_string());
    }
    // 高位深统一降到 8bit（用户定案 2026-10-15「静默降 8」）——
    // 无条件 `yuv420p`：x264/x265（8bit-only 构建）不再报错、hevc_nvenc 也统一出
    // 8bit，编码出口行为完全一致；x264 若不强制会直接报 not compiled 错误。
    // 8bit 源上该参数为透传，无损性不受影响；无损直通（`-c copy`）不经过编码器。
    v.extend(["-pix_fmt", "yuv420p"].map(String::from));
    v
}

/// DLSS 链的编码参数 —— **播放兼容的视觉无损档**（2026-10-16「无法播放」事件后定案）。
///
/// ⚠️ 为什么 DLSS 链**不能用数学无损**（与普通链不同的根本原因）：
/// H.264 的数学无损（qp0/lossless）**只能**装在 `High 4:4:4 Predictive` profile 里
/// —— 实测：x264 对 `-qp 0 -profile:v high` 直接报 "high profile doesn't support
/// lossless"；nvenc 的 `-tune lossless` 同样强制 444（`-profile:v high` 被忽略）。
/// 而 444 profile 在 Windows 生态（系统播放器 / 多数硬件解码 / 剪辑软件）
/// **普遍不认** —— DLSS 产物实测「无法播放」。
///
/// 所以 DLSS 链固定用**恒定质量档 + 强制 High/Main profile**（4:2:0 8bit，
/// 全生态可播），质量实测（vs 数学无损，1080p 内容段）：
/// `nvenc cq17 → PSNR 49.7dB · SSIM 0.9959`、`x264 crf14 → 48.9dB · 0.9960`
/// —— 肉眼下不可分辨，体积只有无损的 1/5~1/6。
pub(super) fn dlss编码参数(编名: &str, 线程: usize) -> Vec<String> {
    let mut v: Vec<String> = Vec::new();
    if 编名.ends_with("_nvenc") {
        // NVENC 恒定质量（VBR + cq）；p5/hq 为高质量档（编码不是 DLSS 链瓶颈）。
        v.extend(
            ["-c:v", 编名, "-preset", "p5", "-tune", "hq", "-rc", "vbr", "-cq", "17"]
                .map(String::from),
        );
        v.extend(
            ["-profile:v", if 编名.starts_with("hevc") { "main" } else { "high" }]
                .map(String::from),
        );
    } else if 编名 == "libx265" {
        v.extend(["-c:v", "libx265", "-preset", "medium", "-crf", "16"].map(String::from));
    } else {
        v.extend(
            ["-c:v", "libx264", "-preset", "medium", "-crf", "14", "-profile:v", "high"]
                .map(String::from),
        );
    }
    // HEVC 打 `hvc1` 标签（Apple 生态），与普通链同规则。
    if 编名 == "libx265" || 编名.starts_with("hevc") {
        v.extend(["-tag:v", "hvc1"].map(String::from));
    }
    if 线程 > 0 {
        v.push("-threads".to_owned());
        v.push(线程.to_string());
    }
    v.extend(["-pix_fmt", "yuv420p"].map(String::from));
    v
}

/// 输入侧的硬解参数（**零拷贝链**）。**只在「CUDA 档」且编码实际落在 NVENC 上时**给。
///
/// （2026-10-16：原「CUDA 硬解」开关退役 —— 硬解 = CUDA 档的一部分。）
/// （2026-10-17：升级零拷贝 —— 视频全部改吃显存帧，见下。）
///
/// ## 2026-10-17 零拷贝升级（CUDA 档 52.6s → 30.6s，-42%）
///
/// 原实现只给 `-hwaccel cuda`（**隐式下载模式**）：NVDEC 解出的帧被下载回内存，
/// 软件滤镜链（trim/setpts/fps/concat）处理完再上传给 nvenc —— **每帧 2 次
/// PCIe 往返**。这是 ffmpeg 官方文档明示的 hybrid graph 行为（社区：「failure
/// mode is invisible」），不是库缺陷、是用法。本机实测这层税 ≈ 17s（全片规模）。
///
/// 零拷贝姿势（NVIDIA 官方推荐）：加 `-hwaccel_output_format cuda` 让帧留在
/// 显存，滤镜链与 nvenc 全程吃显存帧。**2026-10-17 实测验证**：
/// * 导出链的滤镜全是**时间域滤镜**（trim/setpts/fps/concat）——均可保显存帧、
///   不触发下载（G1/G2/G3 实验：小片 + 全片全跑通）；
/// * 分段实测：零拷贝链 **30.6s** vs 下载模式 52.6s vs 软解链 35.3s —— **全场最快**；
/// * NVDEC 与软解 bit-exact（分析链早已逐位验证）。
///
/// （旧注释说「滤镜链有 scale/format=gray 软件滤镜」——那是分析链（GPU 混合）
///  的语境，属于 Python 版复制来的错误知识；导出链滤镜是时间域滤镜，零拷贝完全兼容。）
///
/// 兜底：零拷贝若在个别环境/素材上失败（旧驱动 / 未来 10bit 降位路径等），
/// [`导出一块`] 会自动撤掉 `-hwaccel_output_format`、按下载模式**重试一次**
/// （生产语义不变，只损失速度）。
pub(super) fn 输入硬解参数(开: bool) -> Vec<String> {
    if 开 {
        vec![
            "-hwaccel".to_owned(),
            "cuda".to_owned(),
            "-hwaccel_output_format".to_owned(),
            "cuda".to_owned(),
        ]
    } else {
        Vec::new()
    }
}
