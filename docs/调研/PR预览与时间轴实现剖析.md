# Premiere Pro 的"预览"和"时间轴"是怎么实现的

方法：直接静态分析本机安装的 `Adobe Premiere Pro 2026`（`D:\Program Files\Adobe\Adobe Premiere Pro 2026`，6.6 GB）
—— 扫描 15703 个文件、匹配 147 个，并抽取关键模块的符号/字符串作为证据。
以下结论均有实测证据支撑，但**属于对二进制的逆向推断**，不是 Adobe 官方文档。

---

## 0. 结论速览

| 能力 | 实现方式 | 关键模块 |
|---|---|---|
| **预览 / 播放** | 自研 **GPU 抽象层**（统一 `AVComputeCommand`）+ 三套并行 GPU 后端（CUDA / DirectX / OpenCL）+ 预编译内核；CPU 回退走 MKL/IPP | `GPUFoundation.dll`、`DisplaySurface.dll`、`PrCompute.dll`、`PTX/{CUDA,HLSL,CL}` |
| **时间轴** | 自研 **UI 框架**（Spectrum 风格、全自绘）+ 独立的"时间轴行为层"；对话框用自家声明式 DSL | `dvaui.dll`（`AVUI_TimelineTree`）、`HandlerTimeline.dll`、`.adam.eve` 脚本 |
| GPU/网络/AI 的公共底座 | 自研 C++（`dvacore` 系）+ Intel MKL/IPP + ONNX Runtime/DirectML/OpenVINO + CEF | 见下表 |

**一句话**：PR 的预览与时间轴**完全不是 Web 技术**，而是一套自研 C++ 框架 —— 预览是"自研 GPU 计算管线 + 预编译内核"，时间轴是"自绘 UI 框架里的 TimelineTree"。Web 技术（CEF/UXP）只用在少数面板和插件体系上。

---

## 1. 预览（Playback / Program Monitor）

### 1.1 分层结构（自下而上）

| 层 | 模块 | 实测证据 |
|---|---|---|
| **解码** | `CodecSupport.dll`（+ `Importer*.prm`，其中视频就是 `ImporterFFMPEG.prm` 用自带的 FFmpeg 5.0-dev） | 字符串含 `d3d11.dll`、`dxgi.dll`、`onevpl` → 硬解走 **D3D11VA / Intel oneVPL(QSV)** |
| **GPU 抽象层** | `GPUFoundation.dll`（2.2 MB） | 符号：`AVComputeCommand`、**`AVCUDAComputeCommand`**、**`AVDirectXComputeCommand`**、**`AVOpenCLComputeCommand`**、`VVideoMemoryMonitor` |
| **GPU 内核** | `PTX/CUDA/`（296 个 `.cubin`）、`PTX/HLSL/`（300 个 `.csod`）、`PTX/CL/`（299 个 `.clz`） | 内核名如 `ACEOptMatrixRGBtoRGB`（ACE = Adobe Color Engine，色彩转换）→ **同一套内核预编译成三种 GPU 方言** |
| **帧载体与显示** | `DisplaySurface.dll`（11.5 MB） | 符号：`AUIDirectXDisplaySurfaceTextureVideoFrame`、`AVComputeCommandList`、`AVComputePipelineState`、`AVComputeBufferAllocator`、`GL_NV_timeline_semaphore`、大量 `SPV_*`（SPIR-V/Vulkan） |
| **CPU 回退** | `PrCompute.dll`（**383 MB**，全目录最大）+ `mkl_*.dll`（合计约 450 MB）+ `ippi*.dll` | 软件模式靠 **Intel MKL / IPP** 的 SIMD 内核堆出来的 |
| **显卡选择** | `GPUSniffer.exe` | 这是 Mercury Playback Engine 时代就有的"显卡能力探测/白名单" |
| **AI 功能** | `dvamachinelearning.dll` + `onnxruntime.dll` + `DirectML.dll`（18.5 MB）+ `openvino_intel_{cpu,gpu}_plugin.dll` | 字符串含 `d3d12.dll`、`directml.dll`、`openvino` → 自动重构/语音增强那类走 DirectML / OpenVINO |
| **外接监视器 / 推流** | `TransmitHost.dll` | 名字即答案（Transmit = 输出到第三方硬件/流） |

### 1.2 关键结论

1. **三条 GPU 路线同时存在**：CUDA（NVIDIA）/ DirectX（D3D11/D3D12 + HLSL）/ OpenCL，各带约 300 个**预编译内核**。
   内核按功能命名（`ACEOptMatrixRGBtoRGB` 等），可以看出 GPU 主要承担**色彩管理与合成**这类逐像素运算。
2. **帧是以 GPU 纹理形式流转的**（`...DisplaySurfaceTextureVideoFrame`），不是 CPU 内存拷贝 → 预览能实时。
3. **软件模式极其"重"**：`PrCompute.dll` 383 MB + MKL/IPP 近 450 MB —— 这就是为什么 PR 安装包 6.6 GB。
4. **解码是短板**：`CodecSupport.dll` 只走 D3D11VA / oneVPL，**没有 NVDEC**（与上一份分析一致），
   而它的 FFmpeg 是 **2021 年的 5.0-dev 裁剪版**。

---

## 2. 时间轴

| 层 | 模块 | 实测证据 |
|---|---|---|
| **数据模型** | `dvacore.dll`、`dvamediatypes.dll`、`Mezzanine.dll`（27.8 MB） | 项目/序列/轨道/片段的类型系统与媒体管线 |
| **行为层** | `HandlerTimeline.dll`（5.6 MB） | 符号：`AUIAudioClipTrackItem`、`AUIAudioTransitionTrackItem`、`AVTrackItemsActionDescriptor`、`AEBULayoutPlaceData`、`ApplyDefaultVideoTransitionFromPlayhead`、`ExtendNextEditToPlayhead` → **轨道项模型 + 播放头操作 + 轨道头布局** |
| **视图 / 绘制** | `dvaui.dll`（**31.9 MB**） | 符号：**`AVUI_TimelineTree`**、`AVOS_Dialog`、`CreateTextLayout`；字符串含 `opengl32.dll`/`wglCreate`、`d2d1.dll`、`dwrite.dll`，以及 **`spectrum` 1046 次** |
| **对话框** | `EveScripts/*.adam.eve`（如 `PrepPlaybackDialog.adam.eve`） | Adobe 自家声明式 UI DSL，例如 `view dialog(...) { column(...) { progress_bar(...) }}` |
| **Web 类面板 / 插件** | `CEPHtmlEngine/libcef.dll`（Chromium Embedded Framework）、`UXP/` | 只有部分面板走网页技术，**时间轴不在其中** |
| **图标资源** | `png/SP_*.png`、`svg/S_*.svg` | `SP_` = **Adobe Spectrum** 设计系统的图标集（含 `SP_AppendTimeline_*` 等时间轴图标） |

**关键结论**：

1. **时间轴是自绘画布，不是 HTML**。它由 `dvaui.dll` 里的 `AVUI_TimelineTree` 视图体系绘制，
   `HandlerTimeline.dll` 提供行为与数据操作，二者分离（经典的 Model–View 拆分）。
2. **UI 走 Adobe 自己的 Spectrum 设计语言**（`dvaui.dll` 里 1046 处 spectrum 字符串 + 满目录的 `SP_*` 图标），
   文字用 **DirectWrite**，部分绘制走 **OpenGL / Direct2D**。
3. **对话框用 `.adam.eve` 声明式 DSL**，不是 Qt、不是 Electron、也不是原生 Win32 控件。

---

## 3. 与《剪暂停》工具的对照（两边是两种哲学）

| | 剪暂停工具（Python） | Premiere Pro 2026 |
|---|---|---|
| **预览** | 后台线程 `cv2.VideoCapture` seek/grab → PIL → Tk Canvas（**无音频**） | `GPUFoundation` + `DisplaySurface`：GPU 纹理帧 + CUDA/DX/CL 三套内核 |
| **时间轴** | `PIL` 手绘位图缓存 + Tk Canvas 事件（474 行） | `dvaui` 的 `AVUI_TimelineTree` 自绘视图体系 + `HandlerTimeline` 行为层 |
| **界面技术** | Tkinter 原生控件（427 处） | 自研自绘 C++（Spectrum）+ CEF（少量面板）+ `.eve` DSL（对话框） |
| **计算** | OpenCV（`matchTemplate`）+ 可选 torch CUDA | `PrCompute`（MKL/IPP）+ 三套 GPU 预编译内核 |
| **解码** | 最新 FFmpeg full（**含 NVDEC/NVENC**） | 自带 FFmpeg **5.0-dev（2021）**，仅 D3D11VA/QSV |
| **体积** | 86 MB（onefile） | 6.6 GB |

有趣的是：**两者都"重"**，只是重的地方不同——
工具把 82 MB 花在 OpenCV 上，PR 把 383 MB + 450 MB 花在自研计算内核与 MKL/IPP 上。

---

## 4. 附：证据清单（可直接复核）

```
D:\Program Files\Adobe\Adobe Premiere Pro 2026\
├─ GPUFoundation.dll        2.2 MB   AVComputeCommand / AVCUDAComputeCommand /
│                                    AVDirectXComputeCommand / AVOpenCLComputeCommand
├─ DisplaySurface.dll      11.5 MB   AUIDirectXDisplaySurfaceTextureVideoFrame /
│                                    AVComputePipelineState / GL_NV_timeline_semaphore / SPV_*
├─ PrCompute.dll          383.0 MB   CPU 计算内核（配 mkl_*.dll ≈450MB、ippi*.dll）
├─ dvaui.dll               31.9 MB   AVUI_TimelineTree / AVOS_Dialog / spectrum×1046 /
│                                    opengl32.dll + d2d1.dll + dwrite.dll
├─ HandlerTimeline.dll      5.6 MB   AUIAudioClipTrackItem / AVTrackItemsActionDescriptor /
│                                    ApplyDefaultVideoTransition{From,To}Playhead
├─ CodecSupport.dll                  d3d11.dll / dxgi.dll / onevpl（硬解）
├─ TransmitHost.dll                  外接监视器 / 推流输出
├─ GPUSniffer.exe                    GPU 能力探测（Mercury 时代的白名单机制）
├─ PTX\CUDA\   296 个 .cubin         ACEO* 系列 GPU 内核（色彩管理/合成）
├─ PTX\HLSL\   300 个 .csod
├─ PTX\CL\     299 个 .clz
├─ EveScripts\PrepPlaybackDialog.adam.eve    声明式对话框 DSL 示例
└─ CEPHtmlEngine\libcef.dll                  CEF（仅部分面板/插件用）
```
