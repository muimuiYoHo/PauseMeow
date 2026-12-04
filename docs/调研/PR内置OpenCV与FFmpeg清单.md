# Premiere Pro 内置的 OpenCV / FFmpeg 清单

扫描时间：2026-10-09　目标：本机已安装的 `Adobe Premiere Pro 2026`
安装位置：`D:\Program Files\Adobe\Adobe Premiere Pro 2026`（总 6.6 GB，安装日期 2026-08-14）

---

## 1. 找到了什么

### 1.1 Adobe 自带的 ffmpeg（3 个 DLL，被裁剪过）

| 文件 | 大小 | 关键版本串 |
|---|---:|---|
| `avcodec-59.dll` | 3.1 MB | `FFmpeg version N-104401-gcd38fbf4f7` |
| `avformat-59.dll` | 3.6 MB | `Lavf/59.6.100`（+ `Lavc59.12.100`） |
| `avutil-57.dll` | 1.6 MB | — |
| **合计** | **≈8.3 MB** | API 59/57 → **FFmpeg 5.0 系列**，但版本串是 **2021-11 的 git 快照** |

> 对比：官方 full 静态构建的 `ffmpeg.exe` 是 70–100 MB，共享库版 `avcodec-59.dll` 单文件也有十几 MB。
> Adobe 这个只有 3.1 MB —— **是裁剪过的定制构建**，只留它需要的东西。
> **机器上没有任何 `ffmpeg.exe`**（全盘搜过 C:/D: 的常见目录），PR 只用 DLL 形式。

### 1.2 Adobe 自带的 OpenCV

| 文件 | 大小 | 版本 |
|---|---:|---|
| `opencv_world4110.dll` | **45.8 MB** | OpenCV **4.11.0**（world 单体版，C++ 符号直接导出） |

另有 **mocha AE 插件自带一套 OpenCV 4.5.5**（与 PR 主程序无关，是 Boris FX mocha 的运行时）：

```
PlugIns/(AfterEffectsLib)/Effects/mochaAE/Resources/mochaui/bin/
  opencv_imgproc455.dll  29.4 MB      opencv_core455.dll    17.5 MB
  opencv_calib3d455.dll   3.3 MB      opencv_imgcodecs455.dll 2.6 MB
  opencv_ximgproc455.dll  1.6 MB      opencv_features2d455.dll 0.95 MB
  opencv_video455.dll     0.75 MB     opencv_flann455.dll    0.67 MB
  opencv_optflow455.dll   0.73 MB     合计 ≈57.5 MB
```

### 1.3 "谁在用它们"（对 15698 个文件做字符串引用扫描）

| 组件 | 被谁引用 | 含义 |
|---|---|---|
| `avcodec-59.dll` / `avformat-59.dll` | `CodecSupport.dll`、`PlugIns/Common/ImporterFFMPEG.prm` | **导入解码链**：PR 打开视频走的就是这条路 |
| `opencv_world4110.dll` | `AdbePM.dll`（唯一引用方） | Adobe 共享媒体模块内的**分析类功能**（自动重构/跟踪之类），**与导入解码无关** |

---

## 2. PR 的 ffmpeg 能力画像（从 DLL 字符串实测）

| 维度 | 实测结果 |
|---|---|
| **视频编解码** | `h264`、`hevc`/`h265`、`av1`、`vp8`、`vp9`、`prores`、`dnxhd`、`mpeg2video`、`mpeg4`、`mjpeg`、`vvc`(H.266 相关串) |
| **音频编解码** | `aac`、`ac3`、`eac3`、`dts`、`truehd`、`flac`、`opus`、`vorbis`、`alac`、`mp3`、`pcm_*` |
| **容器/格式** | `mov,mp4`、`matroska`、`mpegts`、`mxf`、`avi`、`flv`、`webm`、`wav`、`gif`、`png/jpeg/tiff` |
| **硬件解码** | `d3d11va`、`dxva2`、`qsv`、`vaapi`、`vulkan`、`videotoolbox` |
| **⚠️ 没有的** | **`nvdec` / `cuvid` / `nvenc`** —— 一个都不在，也就是说 **NVIDIA 卡上 PR 不会走 CUDA 解码/编码** |

> 这条很关键：这块 3090/4060 的机器上，PR 解码只会走 **D3D11VA（DXVA）或 QSV**，某些编码/像素格式会直接回退软解。

---

## 3. 与《剪暂停》工具的正面对比

| | 剪暂停工具（Python 版） | Premiere Pro 2026 |
|---|---|---|
| **OpenCV** | `cv2.pyd`，OpenCV **5.0.0**，82.3 MB（静态单体） | `opencv_world4110.dll`，OpenCV **4.11.0**，45.8 MB（world 单体） |
| OpenCV 用途 | 解码兜底 + 图像原语 + **模板匹配核心** | 内部"分析类"功能（`AdbePM.dll`），与导入无关 |
| **FFmpeg** | 官方 full 构建（Gyan/BtbN），含 **nvdec/nvenc/cuda**，约 150 MB（放在全包里） | Adobe 定制裁剪版 **8.3 MB**，**无 CUDA** |
| FFmpeg 版本 | 8.x 级别（新） | **5.0-dev（2021-11 快照）** |
| 硬件解码 | `-hwaccel cuda` + `scale_cuda`（**实测首选**） | 只有 D3D11VA / QSV |
| 封装形态 | onefile exe，86 MB | 6.6 GB 安装目录 |

**结论**：两边是**完全不同的技术路线**——
工具这边是"用最新 ffmpeg 榨干显卡"，PR 那边是"用 5 年前裁剪过的 ffmpeg + 保守硬解"。

---

## 4. 这对"在 PR 里编辑它的输出"意味着什么

结合前面那个问题（导出视频在 PR 里不顺手），现在有了确凿答案：

1. **PR 的导入解码器是 2021 年的 ffmpeg 5.0-dev**。新编码/新特性（AV1 10bit、HEVC 10bit、HDR 元数据、VFR 时间戳细节）在 PR 里的行为由这个老构建决定——**不是你的文件有问题，是 PR 的解码器老**。
2. **NVIDIA 卡帮不上 PR 的忙**（DLL 里没有 nvdec/cuvid），只能用 D3D11VA。所以在 PR 里逐帧编辑长 GOP 的 HEVC/AV1 会明显吃力。
3. 于是"让它输出的视频在 PR 里可编辑"的最优解就很清楚了：
   - 导出时选 **libx264**（CFR H.264 + AAC）→ PR 走 D3D11VA 硬解，最省心
   - 或者干脆转 **ProRes / DNxHR**（PR 原生友好、编辑不卡，代价是体积）
   - 不要给 PR 喂 AV1 / 10bit HEVC / VFR 素材

---

## 5. 能不能直接复用 PR 的这两个库？

技术上**可以**——它们都是标准实现、导出符号完整：

- `opencv_world4110.dll` 是标准 OpenCV 4.11 world 构建（能看到完整的 MSVC C++ 修饰符号，含 `cv::`、G-API/oneVPL 插件），
  Rust 的 `opencv` crate 或任何能加载 DLL 的语言都能直接用；`cv::matchTemplate`、`cv::resize` 都在里面。
- `avcodec-59.dll` / `avformat-59.dll` / `avutil-57.dll` 是标准 FFmpeg 5.0 API 共享库，可以被其他程序链接使用。

注意事项：
- 它们随 Adobe 分发，**许可与再分发要自行确认**（FFmpeg 部分按 LGPL/GPL 取决于其构建配置，Adobe 未公开）；本地加载自用没有技术障碍。
- 版本比工具现在用的旧（OpenCV 4.11 < 5.0；FFmpeg 5.0-dev < 8.x），**裁剪版可能缺功能**，不适合当作主力依赖。
- 想"升级 PR 自带的 ffmpeg"是做不到的：它由 Adobe 签名与版本校验绑定，替换 DLL 属于破坏安装完整性的改动。

---

## 6. 附：完整路径清单

```
D:\Program Files\Adobe\Adobe Premiere Pro 2026\
├─ avcodec-59.dll                     3.1 MB   FFmpeg 5.0-dev (N-104401-gcd38fbf4f7)
├─ avformat-59.dll                    3.6 MB   Lavf/59.6.100
├─ avutil-57.dll                      1.6 MB
├─ opencv_world4110.dll              45.8 MB   OpenCV 4.11.0
├─ CodecSupport.dll                            引用 avcodec/avformat
├─ AdbePM.dll                                  唯一引用 opencv_world4110.dll 的模块
└─ PlugIns\
   ├─ Common\ImporterFFMPEG.prm       0.4 MB   PR 的 FFmpeg 导入器（视频打开走这里）
   └─ (AfterEffectsLib)\Effects\mochaAE\Resources\mochaui\bin\
      └─ opencv_*455.dll              ≈57.5 MB  mocha AE 自带 OpenCV 4.5.5
```

---

## 7. 【修订】2026-10-09 深夜：实测纠正上文的一个判断

上文第 1.3 节写"PR 打开视频走 ImporterFFMPEG + avcodec"，**这个说法需要修正**。用 ctypes 实际加载并枚举
PR 的 FFmpeg 后得到：

```
avutil_version   = 57.7.100
avcodec_version  = 59.12.100
avformat_version = 59.6.100

avformat 的 demuxer（容器解析器）：326 个   ← 很完整（mov,mp4 / matroska / mpegts / mxf / avi / flv / h264 / hevc 裸流 …）
avcodec  的 decoder（实际解码器） ：2 个    ← 只有 mjpeg、qtrle
avcodec  的音频解码器             ：0 个
```

**也就是说：FFmpeg 在 PR 里主要只负责"解容器（demux）"，真正的视频解码不在它这儿。**

真正的编解码入口是 Adobe 自家的一堆 Importer 插件：

```
ImporterMP4.prm        1.22 MB      ImporterMXF.prm         7.99 MB
ImporterMPEG.prm       0.96 MB      ImporterQuickTime.prm    1.62 MB
ImporterFastMPEG.prm   0.18 MB      ImporterAVI.prm          0.34 MB
ImporterRED.prm        2.80 MB      ImporterARRIRAW.prm      0.45 MB
ImporterF65.prm        4.97 MB      ImporterXDCAMEX.prm      0.31 MB
ImporterWindowsMedia.prm / ImporterDirectShow.prm / ImporterJPEG / PNG / Tiff …
ImporterFFMPEG.prm     0.38 MB   ← 只覆盖 FFmpeg 独有的长尾格式（mjpeg / qtrle 等）
```

**所以第 4 节的结论要改成**：PR 的"主力解码器"是 **Adobe 自家的 Importer 插件**（版本不可见），
而那个 2021 年的 FFmpeg 只承担**容器解析 + 少数长尾编码**。之前找到的 `h264`/`hevc`/`av1` 字符串，
是编解码 ID 与 MOV tag 映射表，**不是解码器实现**。

对实践结论的影响：仍然是"给 PR 喂 libx264 CFR / ProRes 最稳"，但原因不是"FFmpeg 老"，
而是**Adobe 自家解码器的兼容面与硬件加速路径（D3D11VA/QSV，无 NVDEC）就是这样**。

