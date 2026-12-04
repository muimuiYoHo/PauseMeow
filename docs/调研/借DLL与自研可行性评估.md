# 借 DLL + 自研 可行性评估

> 目标：四个环节（算法匹配帧 / 抽帧 / 导出 / 音频处理）各需要什么能力、能不能从浏览器自带的
> `ffmpeg.dll` 里借到、借不到的部分自研要付多少代价，并与现有 Python 版做内存与性能对比。
> **本机实测**：Edge 154.0.4258.62 / QQ NT 9.9.36 / 微信 XPlayer 15065 / VS Code / Python 3.12.10 + uv
> 数据来源：`reverse/tools/probe_dll_demux.py`、`probe_borrow_decode_es.py`、`dev/bench_real.py`、`dev/bench_probe.py`、`poc/mem_probe.py`

---

## 0. 结论速览

| 环节 | DLL 能给什么 | 缺什么 | 自研可行性 |
|---|---|---|---|
| **算法匹配帧** | **零** | resize / 转灰度 / 掩码 NCC / 帧差 全部要自研 | ✅ 可行（代价约 350–450 行） |
| **抽帧** | **只有 H.264 软解码** | demux、parser、avcC 组装、像素缩放 | ⚠️ 可借一半，另一半自研 |
| **导出** | Edge 家族**全无**；微信有 encoder/muxer 但缺 `avio_open` | 编码、封装、文件 IO 全要自研 | ❌ **不建议** |
| **音频处理** | **零**（swresample 5 个函数全部缺失） | 重采样、声道、格式转换全要自研 | ❌ **不建议** |

**一句话**：借 DLL 唯一实打实的收益是"H.264 软解"这一件事，而为它要付出
**ABI 布局猜测 + 自研 MP4 demux + 自研 AVCC 分帧 + 自研缩放 + 依然无法导出**。
**结论：不要借。** 真正该做的是"自备 ffmpeg.exe + 把缩放移进 ffmpeg 管道"，那是 4.3 倍的性能提升，
且零维护风险。

---

## 1. 四个环节到底需要哪些能力

| # | 环节 | 需要的具体能力 | 对应 API |
|---|---|---|---|
| 1 | **算法匹配帧** | 缩放到 400×225（面积平均） | `cv2.resize(INTER_AREA)` |
| | | BGR→灰度 | `cv2.cvtColor`（或直接取 Y 平面） |
| | | 帧间差分 + 均值 | `cv2.absdiff` + `mean` |
| | | **掩码 NCC** | `cv2.matchTemplate(TM_CCOEFF_NORMED, mask=)` + `minMaxLoc` |
| | | 二值化（取 alpha 掩码） | `cv2.threshold` |
| 2 | **抽帧** | 解容器（mp4/mkv/…） | `avformat_open_input` / `av_read_frame` |
| | | 关键帧定位 | `av_seek_frame` / 自研读 `stss` box |
| | | H.264/HEVC/AV1 解码 | `avcodec_*` |
| | | 像素访问 | `AVFrame.data/linesize` |
| | | 缩放/转灰 | `sws_scale` |
| 3 | **导出** | 找到并打开编码器 | `avcodec_find_encoder` / `avcodec_open2` |
| | | 送帧取包 | `avcodec_send_frame` / `receive_packet` |
| | | 建输出流 + 写文件 | `avformat_alloc_output_context2` / `avio_open` / `av_write_frame` |
| | | 时间戳换算 | `av_packet_rescale_ts` |
| | | 无损直通拼接 | `-c copy` + concat（CLI 层） |
| 4 | **音频处理** | 解音频 | `avcodec`（AAC/MP3/Opus…） |
| | | **重采样 / 声道 / 格式转换** | `swr_alloc` / `swr_convert` |
| | | 裁剪与拼接（atrim/concat） | `avfilter` |
| | | 时间戳重排 | `av_rescale_q` |

---

## 2. 实测：DLL 供给矩阵

导出符号实测（`✅` 有 / `❌` 无）：

| 能力 | 需要的 API | Edge | VS Code | QQ NT | 微信 XPlayer |
|---|---|:--:|:--:|:--:|:--:|
| **解容器** | `avformat_open_input` | ✅ | ✅ | ✅ | ✅ |
| | `avformat_find_stream_info` | ✅ | ✅ | ✅ | ✅ |
| | `av_read_frame` | ✅ | ✅ | ✅ | ✅ |
| | `av_seek_frame` | ✅ | ✅ | ✅ | ✅ |
| | **`av_find_best_stream`** | ❌ | ❌ | ❌ | ❌ |
| **解码** | `avcodec_find_decoder` | ✅ | ✅ | ✅ | ✅ |
| | `avcodec_alloc_context3` / `open2` | ✅ | ✅ | ✅ | ✅ |
| | `avcodec_parameters_to_context` | ✅ | ✅ | ✅ | ✅ |
| | `avcodec_send_packet` / `receive_frame` | ✅ | ✅ | ✅ | ✅ |
| | **`av_hwframe_transfer_data`** | ❌ | ❌ | ❌ | ❌ |
| | **`av_opt_set` / `av_opt_set_int`** | ❌ | ❌ | ❌ | ❌ |
| **导出·编码** | `avcodec_find_encoder` | ❌ | ❌ | ❌ | **✅** |
| | `avcodec_send_frame` / `receive_packet` | ❌ | ❌ | ❌ | **✅** |
| | `av_frame_make_writable` | ❌ | ❌ | ❌ | **✅** |
| **导出·封装** | `avformat_alloc_output_context2` | ❌ | ❌ | ❌ | **✅** |
| | `avformat_write_header` / `av_write_trailer` | ❌ | ❌ | ❌ | **✅** |
| | `av_interleaved_write_frame` | ❌ | ❌ | ❌ | **✅** |
| | `av_packet_rescale_ts` | ❌ | ❌ | ❌ | **✅** |
| | **`avio_open` / `avio_open2`** | ❌ | ❌ | ❌ | ❌ |
| **音频** | `swr_alloc` … `swr_convert` … `swr_free` | ❌ | ❌ | ❌ | ❌ |
| | `av_samples_alloc` | ❌ | ❌ | ❌ | ❌ |
| **像素** | `sws_getContext` / `sws_scale` | ❌ | ❌ | ❌ | ❌ |
| | `av_image_alloc` / `av_image_copy` | ❌ | ❌ | ❌ | ❌ |
| | **导出符号总数** | **53** | 53 | 51 | **68** |

### 2.1 三个致命细节

1. **`avio_open` 谁都没有** → 即使借微信的 encoder+muxer，也无法打开输出文件；
   只能自己实现 `avio_alloc_context` 的读写回调（把 ffmpeg 当"编码内核"塞进自研 IO 层）。
2. **`swresample` 一个函数都没有** → 音频"能解不能转"。工具现在依赖
   `atrim/asetpts/concat` + AAC 重编码，这些在 DLL 里全部不存在。
3. **`swscale` 一个函数都没有** → 那 3.38 ms/帧的缩放（见 §4）必须自研。

---

## 3. 决定性实测：真能抽出帧吗？

### 3.1 按文件路径打开 → **四个 DLL 全部失败，且返回码完全相同**

```
【Edge】     avformat_open_input  ret=-1330794744  (0xB0ADAF08)  ❌
【QQ NT】    avformat_open_input  ret=-1330794744  (0xB0ADAF08)  ❌
【微信】     avformat_open_input  ret=-1330794744  (0xB0ADAF08)  ❌
【VS Code】  avformat_open_input  ret=-1330794744  (0xB0ADAF08)  ❌
（对照）avcodec_descriptor_get(27) → 有效指针 ✅（说明调用通道本身正常）
```

- 换成纯英文短路径、加 `AVDictionary` 重试 → **一样失败**。
- 四个不同厂商、不同来源的 DLL 返回**同一个值** `0xB0ADAF08`：这不是"数据问题"，
  是**同一个上游构建配置**下的同一个策略性拒绝。
- `0xB0ADAF08` 不符合 ffmpeg 的 `FFERRTAG`（`0x46`='F' 开头）格式 → 更像**被裁剪的返回**。
- DLL 里**有** demuxer 名字（`mov,mp4,m4a,3gp,3g2,mj2`、`matroska,webm`、`mpegts`、`flv`…）
  和错误消息字符串，但**打开文件这条路被堵死**。
  → 合理推断：Chromium 禁用了 ffmpeg 的文件协议层，数据只能从 `avio_alloc_context` 的自定义回调进。

### 3.2 绕开容器、直接喂裸 H.264 → 解码器**是活的**，但缺 parser

```
avcodec_find_decoder(27=H264)  = 0x7ffc7e19ba80   ✅
avcodec_alloc_context3 / avcodec_open2 = 0        ✅ 解码器打开成功
av_new_packet(...)                                ❌ 用不了（stub）
改用 av_malloc + av_buffer_create 自管内存          ✅ AVPacket 完全构造成功
   [dbg] nal#0 type=6  len=704  data=0x…  size=704  buf=0x…   ← 赋值确实生效
   avcodec_send_packet → -1094995529
   avcodec_send_packet → -1094995529
   avcodec_send_packet → -1094995529
喂入 0 个 NAL（send 失败 185）→ 解出 0 帧
```

`-1094995529` = **`AVERROR_INVALIDDATA`**（`FFERRTAG('I','N','D','A')`）—— 这是个**真实**的
ffmpeg 错误码，说明 `avcodec_send_packet` **是真实实现，不是 stub**，它在真的解析数据。

失败原因是 **Chromium 的 ffmpeg 不带任何 parser**：
- 它只接受 **AVCC 分帧**（长度前缀），不接受 annexb（start code）；
- 且要求 **SPS/PPS 走 `extradata`（avcC）**，而不是内联在码流里。

想让它真的解出帧，你还得自己：
1. 解析 MP4 拿到 `avcC` box（SPS/PPS/`lengthSizeMinusOne`）；
2. 把 annexb 转成 AVCC 分帧；
3. 手工构造 `AVCodecParameters` 填 `extradata` 再 `avcodec_parameters_to_context`
   —— 而这就需要**猜 `AVCodecContext` / `AVCodecParameters` 的内存布局**。

### 3.3 这一段实测说明了什么

| 实测项 | 结果 | 含义 |
|---|---|---|
| DLL 能否加载 | ✅ | 只依赖 KERNEL32 |
| 解码器能否拿到/打开 | ✅ | H.264 软解**可借** |
| AVPacket 能否自管内存 | ✅ | 可行（Chromium 同款姿势） |
| 按路径 demux | ❌ 四家全挂 | 文件协议被禁 |
| 裸流喂解码器 | ❌ INVALIDDATA | 没有 parser，需自研 AVCC + extradata |
| 像素输出 | 未取得 | 但要拿到就**直接是 Y 平面**（= 灰度），无需 swscale |

---

## 4. 「借 DLL + 自研」的完整账单

### 4.1 自研工作量

| 要做的事 | 为什么要做 | 代码量 | 风险 |
|---|---|---:|---|
| **MP4 box 解析**（moov/trak/stsd/stss/stco/avcC） | DLL 拒绝 demux | 300–400 行 | 中（上游已有 `_mp4_keyframes` 读 stss 的基础） |
| AVCC ↔ annexb 转换 + extradata 组装 | 解码器只吃 AVCC | 80–150 行 | 中 |
| **ABI 布局推断**（AVFormatContext / AVStream / AVPacket / AVFrame / AVCodecParameters） | 无头文件 | 一次性，但**每次 Edge 更新都要重验** | **高（版本一变就崩）** |
| 缩放 400×225（面积平均） | 无 swscale | 60–100 行 | 中（边界权重/取整要自校） |
| 掩码 NCC | 无 matchTemplate | 250–350 行 | 中 |
| 灰度 | **免费**（`AVFrame.data[0]` 就是 Y） | 0 行 | — |
| 音频重采样 / 声道 / 格式 | 无 swresample | 200–300 行 | 高（精度/抖动难对齐） |
| 导出编码 + 封装 + 文件 IO | 无 encoder/avio | **不建议做** | 极高 |

### 4.2 借到的收益 vs 付出的代价

| | 内容 |
|---|---|
| **借到** | H.264 软解码（1 个解码器）、音频解码（14 个，但不含转换） |
| **付出** | 自研 demux + AVCC + 缩放 + **ABI 布局推断**（最大风险）+ 音频全链路 + 导出全链路 |
| **省下** | 理论上是"不带 ffmpeg.exe"（0 MB） |
| **但** | 导出与音频处理**仍然必须**带 ffmpeg.exe（或重写整条编码链）→ **体积收益归零** |
| **额外风险** | Edge 每 4 周一个大版本；Chromium 未公开 ABI；一旦崩溃是**段错误级**，无法优雅降级 |

> **判定：借 DLL 的性价比是负的。** 它解决了唯一一件"本来就不贵"的事（H.264 软解，
> ffmpeg.exe 里那 533 个解码器之一），却把最贵的两件事（导出、音频）留在原地。

---

## 5. 内存与性能：Python 版 vs 自研路径（本机实测）

### 5.1 性能（真实口径：1080p 输入 → 400×225 分析尺度）

| 环节 | Python + cv2（实测） | 说明 |
|---|---:|---|
| 解码 1080p H.264（ffmpeg 软解） | **0.224 ms/帧** | 与语言无关，取 ffmpeg |
| **resize 1080p→400×225（INTER_AREA）** | **3.380 ms/帧** | ← **占 81%，真正的瓶颈** |
| cvtColor 400×225 BGR→GRAY | 0.025 ms | |
| absdiff + mean | 0.062 ms | |
| **匹配 6 模板（真实模板 + 真实 ROI）** | **0.711 ms/帧** | 单线程 cv2_direct 后端 |
| 取 Y 平面（灰度可免 cvtColor） | 0.002 ms | |
| **合计（Python 版现状）** | **≈4.40 ms/帧 → 227 帧/秒** | |
| **合计（缩放移进 ffmpeg 管道）** | **≈1.02 ms/帧 → 980 帧/秒** | **4.3× 提升，零自研** |
| （对照）Rust PoC 实测 | 0.413 ms/帧 → 2424 帧/秒 | 窄范围搜索，工作量口径不同 |

**真实模板与 ROI（实测）**：

| 模板 | 尺寸 | ROI（+16px 余量） | 单次 matchTemplate |
|---|---|---|---|
| templates_pause/1 | 18×24 | 50×56 | 0.129 ms |
| templates_pause/2 | 20×25 | 52×57 | 0.144 ms |
| templates_pause/3 | 12×25 | 44×57 | 0.133 ms |
| templates_1x | 6×10 | 38×42 | 0.097 ms |
| templates_2x | 8×11 | 40×43 | 0.090 ms |
| templates_play | 14×11 | 46×43 | 0.119 ms |
| **合计** | | | **0.711 ms/帧** |

**两个反直觉的点**：

1. **匹配不是瓶颈，缩放才是**。搜索窗口只有"模板 + 32px"（`_MATCH_PAD = 16`），
   6 个模板合计仅 0.711 ms/帧；而 1080p→400×225 的 INTER_AREA 要 3.38 ms/帧。
   → **把 `-vf scale=400:225:flags=area,format=gray` 交给 ffmpeg，直接省掉 3.38 ms。**
2. **带 mask 是 5–6 倍慢路径**：`matchTemplate(..., mask=)` 0.126 ms 对比不带 0.021 ms。
   这是 OpenCV 的固有代价（带 mask 的归一化互相关走标量实现），自研也绕不开同等计算量。

### 5.2 内存

| 指标 | Python（tk + numpy + cv2 + Pillow） | Rust PoC（egui + 自研匹配） |
|---|---:|---:|
| 冷启动 RSS | **61.8 MB** | **66.2 MB**（纯 UI 空转） |
| 提交内存（虚拟） | **771 MB** ← numpy/cv2 预留 | 135 MB |
| 处理 2400 帧（40s@60fps）RSS | **281.5 MB** | **141.4 MB** |
| 峰值 RSS | **436.0 MB**（含额外缓冲） | 144.5 MB |
| 批量帧数组本身 | 206 MB（2400×400×225 uint8） | ≈0（流式，只留 1 帧 = 90 KB） |

**解读**：

- **UI 基线两者基本持平**（61.8 vs 66.2 MB）→ 换 UI 框架**不省内存**，
  Rust 那 66 MB 里有相当部分是 OpenGL 驱动上下文。
- **差的是批处理策略**：Python 版把 2400 帧灰度全存进 `gray_batch`（206 MB），
  Rust PoC 是流式（只留上一帧 90 KB）→ **同一份工作差 2–3 倍 RSS**。
- **771 MB 提交内存**值得注意：那 200+ MB 的 Python 交错开销 + OpenBLAS 线程栈预留，
  在 32 位进程或受限容器里会直接失败；64 位上只是"看着吓人"。
- 若把 Python 版改成流式（不保留整批帧），RSS 可从 281 MB 压到 ~90 MB ——
  **这是零成本优化，且与语言无关。**

### 5.3 结论

| 想改善 | 最有效手段 | 代价 |
|---|---|---|
| **性能 4.3×** | 缩放移进 ffmpeg 管道 | **零**（改一行 `-vf`） |
| 性能再 3× | 匹配后端换 GPU/批量（上游已有 4 后端自动测速） | 已实现 |
| **内存 3×** | 批处理改流式 | 小改 |
| 体积 | 自备 ffmpeg.exe（用户已有 5 份）或精简自编译 | 零 / 一次性构建 |
| 体积（激进） | 自研匹配以去掉 cv2 的 82 MB | 350–450 行 + 阈值重标定 |

**没有一项需要"借浏览器 DLL"。**

---

## 6. 三条路线对比

| 路线 | 体积 | 性能 | 导出能力 | 维护风险 | 判定 |
|---|---|---|---|---|---|
| **A. 现状保持**（cv2 + 自带 ffmpeg.exe） | 88 MB | 227 帧/秒 | ✅ 完整 | 无 | 可用但体积没优化 |
| **B. 自备 ffmpeg.exe + 缩放移入管道** | **≈5 MB** | **980 帧/秒** | ✅ 完整 | 无 | ✅ **推荐** |
| **C. 借浏览器 ffmpeg.dll + 自研全部** | ≈5 MB | 未知（要重写匹配/音频/导出） | ❌ **做不到** | **极高**（ABI 随 Edge 版本变） | ❌ 不可行 |

---

## 7. 复现脚本

```bash
# 1) 导出矩阵：四环节能力 × 4 个 DLL（§2 的表）
python reverse/tools/probe_api_matrix.py

# 2) 按路径 demux 实测（四家全失败，同一错误码，§3.1）
python reverse/tools/probe_dll_demux.py

# 3) 裸流喂解码器实测（AVERROR_INVALIDDATA，§3.2）
FF=\工具\ffmpeg.exe
$FF -y -t 3 -i poc/test40_h264.mp4 -c:v copy -bsf:v h264_mp4toannexb -f h264 probe_es.h264
python reverse/tools/probe_borrow_decode_es.py

# 4) Python 版真实性能与内存（§5）
cd dev
uv run python bench_real.py      # 真实模板 + 真实 ROI 的每帧耗时
uv run python bench_probe.py     # 冷启动/批处理内存曲线

# 5) Rust PoC 内存
python poc/mem_probe.py
```
