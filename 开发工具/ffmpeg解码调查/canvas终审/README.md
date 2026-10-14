# canvas 单下载链终审 + 系统级压榨判决（2026-10-14 夜）

## 结论：canvas 单下载链（3037 fps 候选）**永久存档，不进生产**

### 证据链（T 系列，纯净落盘法）

关键方法：**`-fps_mode passthrough`**（ffmpeg 9 已移除 `-vsync 0`）—— 消除 CLI 输出端
dup/drop 重排的混淆后，才有可信的图内行为观测。早期所有「vsync 重排导致偏移」的判断
均为误诊（当时 dump 自带 vsync 假象）。

| 实验 | 文件 | 结果 |
|---|---|---|
| T2 | T2_CanvasFix2.sh | 三种 pts 修复候选（基线/pad-2/视频 setpts）60 帧对拍 golden：分别 4/2/1 帧脏 |
| T3 | T3_Mapping.sh | 帧映射真值分析（初代，first-match，被黑帧歧义误导） |
| T5b | T5b_Pts3.sh | pts 法证：解码 pts=(n-2)/30；setpts 后 =n/30 干净；输出 pts 连续无缺 |
| T6b | T6b_StageDump.sh | 逐级落盘（受 dump vsync 混淆，结论以 T7 为准） |
| T7 | T7_PureDumps.sh | **纯净落盘 7 流**（true/golden/canvas/asc/p1/bsc/p2，全部 passthrough） |
| T8 | t8c_signature.py 等 | 内容签名法（mean/std/nonzero + 精确字节候选集）替代 first-match |

### 三条铁证

1. **`prod(默认 vsync) vs b0(纯净 golden 图) = 0 差异`**、`t2b vs c0 = 0`
   → **输出 vsync 对本素材从来不是问题**；生产目标 = 纯净 golden 图。
2. **asc / golden 图 = 纯净解码序（0 差异）**；canvas 图内在错乱
   （p1 = 黑×3→A×4→D→C→D→D→D'，含重复与错位；c0 = 56 帧黑、66 帧=decode[63]）。
3. **p2 与 c0（同一张图 + 直通滤镜）内容不一致** → overlay_cuda 的 framesync
   配对是**时序相关的、不确定的** → 修不胜修。

### OptA 免疫机理（明白版）

源视频坏 pts（全局 -2）使 overlay 的次要流内容被 **+2** 抽取；OptA 末尾的 vstack
用「另一支路（跨帧 -2 配对）」**恰好抵消**（两处偏移同源反向）——这是 OptA 300 帧
逐字节的本质原因。代价：双下载（a 135KB + b 81KB = 216KB/帧）→ 混合被拖 +28.6%，
仍换来 2867 fps（好窗口）。

## 系统级压榨判决（B14-B17，全部阴性）

| 实验 | 内容 | 结果 |
|---|---|---|
| B14 | 逐段时间线 + 分段扫描（6200/6970/7744 ×2） | bash 启动错峰 2.6s；GPU 是极点（被拖至 ~640fps，solo 986）；平衡方向 6200>6970>7744 |
| B15 | 快速启动（预计算+裸 &）+ 4700/5300/5900 | 10.35~11.40s —— 无收益（极点本就首启动） |
| B16 | 错峰启动（GPU 1.2s/2.0s 干净跑道） | 12.12~12.84s —— **负收益**，模型不成立 |
| B17 | 线程变体（4×12/5×12/5×16） | 4×12@6200 = 10.64 ≈ 4×16 = 10.67 —— 无差异 |

**3k 线（9.48s）在 CLI 层不可达**；好状态基线 B12 = 9.92s / 2867 fps（差 4.4%）。
状态方差 ±5% 淹没一切配置信号——凡性能结论必须交错多轮。

## 剩余路径（按可信度）

1. **Rust 集成**（生产正途）：直接 spawn 消 bash 2.6s 错峰 + 0.4s tail；若 CPU 侧为
   共同极点则值 ~1s；好状态 9.92 → ~9.0-9.3s → **3060-3160 fps**。GPU 段用
   ffmpeg_mui（min 构建 12.99MB，area kernel + pts 修复，bit-exact 已验证）。
2. 早晨好状态窗口复验调优配置（6200 + 4×12/4×16）。
3. GPU 下载量再压缩（需新能力：kernel 输出更小格式 / 分平面下载）。
4. 关注 ffmpeg 上游 overlay_cuda framesync 确定性修复（若修复，canvas 可重开）。

## 复跑指引

脚本内路径按当时环境写死（`MUI=/d/ProgramData/ffmpeg_mui/build/ffmpeg.exe`、
`V=<PauseMeow>/测试集/通用-1.mp4`、`R=/d/ProgramData/ffmpeg_mui/ref`），迁移时改这三处。
T7 的 golden/truth 依赖 ref/ 下既有落盘（cfull375_80.raw / truthA_pure.raw）。
