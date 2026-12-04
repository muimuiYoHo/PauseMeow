# 用 Tauri + JS 重构《剪暂停》的难度评估

评估对象：`arknight-auto-editing`（剪暂停26109.exe 对应源码，上游 commit `c6726a87b7`）
评估时间：2026-10-09

---

## 0. 结论先说

| 项目 | 结论 |
|---|---|
| **总难度** | **中等偏上（6.5 / 10）**——难的不是代码量，是**性能核心的迁移** |
| 代码量 | 12 个模块 **7778 行 Python**，其中真正的"算法"约 2150 行，占 28% |
| 难度分布 | **极不均衡**：UI/导出/配置 ≈ 2–4/10（Web 反而更省事）；解码/匹配 ≈ 7–9/10（必须重建） |
| 推荐路线 | **Tauri + Rust 核心 + JS 只做 UI**（方案 A）；纯 JS（WebGPU）在 Windows 可行但会**牺牲跨平台与性能确定性** |
| 最省力替代 | 不追求"纯 JS"的话：**Tauri 调 Python sidecar** 或先只换 UI 外壳，成本降一个量级 |
| 前置便利 | 上游是公开仓库，直接 fork 源工程即可，**逆向成本已归零** |

一句话：**这个项目的价值几乎全部押在"解码 + 掩码 NCC 匹配"这一条约 2000 行的高速链路上**（README 的卖点是 14.24× 加速、1.92 ms/帧）。重构的难度等于"你愿不愿意、能不能在这条链路上重新做到同等性能"，其余部分都只是体力活。

---

## 1. 现有代码画像

### 分层归类（按行数）

| 层 | 模块 | 行数 | 占比 | 重写难度 |
|---|---|---:|---:|---|
| **UI 层** | settings_panel 796 + preview_player 1197 + timeline_widget 474 + main 234 | 2701 | 34.7% | 低 |
| **算法层** | analyzer 的匹配/分类/段落（约 1200）+ pipeline 656 + video_io 294 | 2150 | 27.6% | **高** |
| **导出编排层** | analyzer 的导出段（747–2080 行，约 1333）+ gpu_caps 里的编码器部分 | ~1730 | 22.2% | 低–中 |
| **硬件探测层** | gpu_caps 其余（检测/实测/加速包） | ~780 | 10.0% | 中 |
| **基础设施** | app_core（配置/缓存/事件日志） | 366 | 4.7% | 极低 |
| 兼容壳 | matcher / exporter / frame_types | 20 | 0.3% | — |

### 关键依赖密度（全工程调用点）

| 依赖 | 调用点 | 迁移含义 |
|---|---:|---|
| numpy | 213（+ `numpy` 19） | 向量化逻辑要**逐条重写**（Rust ndarray / JS TypedArray） |
| cv2 (OpenCV) | 89 | 7 个原语：`absdiff/mean/threshold/matchTemplate/resize/cvtColor/VideoCapture` |
| torch | 153 | 仅用于**可选 CUDA 匹配加速**（可裁剪） |
| tkinter/ttk | 320 + 107 | 全部废弃，换成 DOM |
| subprocess | 32 | 全是 ffmpeg/ffprobe 调用，**可近乎原样搬** |
| threading / futures / mp | 36 / 9 / 6 | Rust rayon / JS Worker |

> 值得注意：**没有音频播放代码**（预览是无声的，靠 cv2 线程 seek + PIL→ImageTk 刷帧）。换到 Web 后 `<video>` 直接白赚音频、原生 seek 和逐帧步进。

---

## 2. 逐块映射与难度评级

| # | 能力 | 现有实现 | Tauri/JS 落点 | 难度 |
|---|---|---|---|---|
| 1 | 视频预览 | cv2 后台线程 seek/grab，PIL→ImageTk 复用位图，**无音频** | `<video>` + 原生 seek / WebCodecs | **易 2/10**（还白赚音频） |
| 2 | 时间轴 | timeline_widget：PIL 手绘位图缓存、四态掩码、右键翻转、拖动把手 | Canvas 2D/WebGL + DOM 事件 | **易 3/10** |
| 3 | 设置面板 | settings_panel 796 行 Tk 布局 | HTML/CSS 声明式 | **易 2/10**（代码量可减 50%+） |
| 4 | 配置 / 缓存 / 事件日志 | app_core：JSON + 候选目录写测试 + 环形事件队列 | tauri-plugin-store / fs | **易 1/10** |
| 5 | 导出阶梯 | 5 级回退 + ffmpeg 命令行编排 + 进度解析 + 可取消 + 分段并发 + 无损直通 concat | Rust sidecar 调 ffmpeg，**命令行几乎 1:1 照搬** | **中 4/10**（全项目最大的单体代码块，但零算法风险） |
| 6 | 硬件能力实测 | gpu_caps：`-hwaccels/-encoders` 实测、解码变体实测、编码器探测、CUDA 包下载 | 逻辑照搬，接口换 Rust | **中 5/10** |
| 7 | 解码 | `FfmpegGraySource`：软解 `scale=W:H:flags=area,format=gray` 或 NVDEC `scale_cuda`+`hwdownload,format=gray` → rawvideo 灰度管道；读帧线程 + 预处理线程池 | Rust+ffmpeg（等价）**或** WebCodecs（不等价） | **难 7/10** |
| 8 | 模板匹配 | 掩码 NCC = `num/den` 两次互相关；CUDA(torch) / OpenCL(UMat) / CPU 批量 / 多进程池 四后端 + 自动测速 + 与 cv2 逐位对齐自检 | Rust GPU（candle/tch/ort）**或** WebGPU compute 重写 | **最难 9/10** |
| 9 | 帧差 / 边界上下文 | `absdiff`+`mean`、`_BoundaryTracker`、两遍分析 | 简单原语，WASM/WebGPU 均可 | **中 5/10** |
| 10 | 段落 / 掩码 / 变速 | 纯 numpy 向量化（含 O(N) 的 `_speedup_mask` 技巧） | 逐段直译，注意 TypedArray 性能 | **中 4/10** |
| 11 | 打包分发 | PyInstaller onefile 82 MB（全包 217 MB） | Tauri 安装包 ~10–20 MB + ffmpeg sidecar | **易，且收益大** |

### 一个关键量级（决定了混合方案可行）

分析前会先把帧缩到 **400×225 灰度 = 90 KB/帧**，60 fps 也就 **5.4 MB/s**。也就是说"**Rust 解码 → 传给 JS 匹配**"这种混合架构在 IPC 带宽上是完全成立的——不必为了性能被迫把一切塞进同一个运行时。反过来，1080p 原始 BGR 帧（8 MB/帧）走 IPC 是绝对不可行的。

---

## 3. 三条路线对比

| 路线 | 组成 | 难度 | 性能 | 跨平台 | 评价 |
|---|---|---|---|---|---|
| **A（推荐）** | Tauri(Rust 核心) + JS UI | 中高 | 可保住（ffmpeg 硬解链可等价） | 好 | 本质是"**用 Rust 重写核心**"，JS 只做壳。Rust 侧可选 ffmpeg sidecar + candle/tch/ort/opencv-rust |
| **B** | 全 WebGPU：WebCodecs 解码 + WebGPU 匹配 + ffmpeg 仅做导出 | 高 | 不确定 | **差** | Windows（WebView2，evergreen Chromium）可行；但 macOS 用 WKWebView、Linux 用 WebKitGTK，两者 WebCodecs/WebGPU 支持明显更弱 → **跨平台这个重写动机反而丢了** |
| **C（务实）** | JS UI + ffmpeg sidecar 承担解码/导出，匹配先用 Worker CPU 批量/可选 WebGPU | 中 | 降 1–3× | 好 | 最快落地"能用的新 UI"；GPU 匹配作为二期 |

> 若最终目标只是"更好的界面 + 更小的安装包"，路线 C 甚至"只换 UI、Python 核心做 sidecar"就能拿到 80% 收益。

---

## 4. 动手前必须先跑的 3 个技术验证（spike）

1. **解码吞吐是否等价**：Rust+ffmpeg（`-hwaccel cuda -hwaccel_output_format cuda` + `scale_cuda` + `hwdownload,format=gray`）跑同一份 2400 帧素材，对比现在 README 里 1.92 ms/帧 的量级。
2. **匹配后端选型与精度门槛**：候选 candle / tch / ort / opencv-rust(UMat)，必须满足作者自己定的验收线——**分数 max|Δ| ≤ 1e-3、分类一致率 100%**（对照 cv2 直算基准）。
3. **IPC 帧传输方案**：共享内存 / 自定义 protocol / 批量 128×90 KB，测延迟与峰值内存。
   （走路线 B 则先加一条：WebView2 版本矩阵实测 WebCodecs 硬解与 WebGPU 可用性。）

---

## 5. 白赚的收益（重写的实际理由）

- 预览直接有音频 + 原生 seek（现在是无声手写线程）
- 时间轴/选片交互代码量大幅下降；设置面板 796 行 Tk 布局 → 声明式 HTML
- 安装包 82 MB → 10–20 MB（ffmpeg 另算），跨平台与自动更新、多语言、主题都变容易
- 导出编排、段落判定等纯逻辑**可以照搬**，是现成的资产

## 6. 容易被低估的成本

- 要重建"与 cv2 逐位对齐"的整套等价性自检（上游 `tools/selftest.py` + `bench.py` 那套验证体系），否则无法判断重写是否走样
- ffmpeg sidecar 的分发与许可（LGPL/GPL）、Windows 上 NVDEC 对驱动的依赖
- 音频混流里"**故意不用 `-shortest`**"这类由踩坑换来的经验，重写时若照搬直觉写法会引入尾部截帧 bug
- GPU 路径的"自动测速选后端"策略要按新硬件/新 API 重新实测，不能查表

---

## 7. 工作量粗估（量级，不给具体日程）

| 阶段 | 内容 | 量级 |
|---|---|---|
| 0 | fork 上游、跑通 Python 版基线、固化验收指标（帧数/一致率/耗时） | 小 |
| 1 | Tauri 壳 + Web UI（时间轴/设置/预览）+ 配置层 | 中 |
| 2 | Rust sidecar：ffmpeg 解码 + 导出阶梯（照搬命令行） | 中 |
| 3 | 匹配与段落判定移植 + 精度对齐自检 | **大（核心风险）** |
| 4 | 打包分发、安装器、ffmpeg 与加速包分发 | 小–中 |

**最大的不确定性集中在阶段 3**；如果接受"先用 CPU 批量匹配、GPU 后补"，阶段 1–2 就能交付一个可用版本。

---

## 8. 附一：OpenCV 到底用了什么，为什么少不了它

全工程 `cv2.*` 调用点 **89 处**，分布在 6 个模块：
`analyzer 42 / pipeline 12 / video_io 7 / gpu_caps 5 / main 1 / preview_player 1`。
真正用到的 API 只有 **约 15 个**，分四类：

| 类别 | 用到的 API | 用途 | 可替代性 |
|---|---|---|---|
| **视频 IO** | `VideoCapture`、`CAP_PROP_FRAME_COUNT/FPS/POS_FRAMES`、`CAP_PROP_HW_ACCELERATION`、`VIDEO_ACCELERATION_ANY`、`CAP_FFMPEG`、`VideoWriter`、`VideoWriter_fourcc` | 预览线程的 seek/grab、取时长帧率、**没有 ffmpeg 时的兜底读/写** | 可（ffmpeg 管道 / WebCodecs） |
| **图像原语** | `resize(INTER_AREA/INTER_NEAREST)`、`cvtColor(BGR2GRAY)`、`imread/imdecode(IMREAD_GRAYSCALE)`、`absdiff`+`mean`、`threshold(THRESH_BINARY)` | 帧缩到 400×225 灰度、读模板图、算帧差、取 alpha 蒙版 | 可（自写 / ffmpeg 滤镜） |
| **匹配内核** | `matchTemplate(TM_CCORR / TM_CCOEFF_NORMED)`、`minMaxLoc` | 掩码 NCC 的**基准实现**；也是无 GPU 时唯一的 `cv2_direct` 后端 | 可替代，但**会丢掉基准** |
| **GPU 后端** | `ocl`（OpenCL）、`UMat`、`cuda` 探测 | 免额外依赖的通用 GPU 路径（NVIDIA/AMD/Intel 通吃），"自动测速"里的一档 | 可（wgpu / WebGPU） |

三个要点：

1. **它是正确性锚点，不是顺手用的工具库**。README 白纸黑字："所有 GPU 路径都以 cv2 直算为基准做逐帧对照，分数 max|Δ| ≤ 1e-6"。没有 `cv2.matchTemplate` 就没有验收标准——这是重写时最容易被忽略、代价最大的一点。
2. **需要的只是 15 个函数，却要付 82.3 MB**（`cv2.pyd`）。wheel 把整个 OpenCV 静态链接进单个 pyd：dnn、features2d、calib3d、objdetect、stitching、photo… 这些**一个都没用到**。
3. 它顺带带来 **30.9 MB 的 `opencv_videoio_ffmpeg500_64.dll`**（VideoCapture 读 mp4 的后端），这也是"为什么明明都用 ffmpeg 了还得带 OpenCV"的直接原因。

> 顺带说明：换 `opencv-python-headless` 在本项目上**省不了多少**（Windows 版本来就没有 Qt，差异主要在 Linux）；
> 要真省得自编译裁剪版 OpenCV，成本远高于收益。**最彻底的省法是"不用它"**——15 个函数在 Rust 里都是几十行的事。

## 9. 附二：Tauri 版的体积预算

| 组成 | 说明 | 体积 |
|---|---|---|
| **Tauri 外壳**（Rust 二进制 + 前端产物） | 默认 WebView2 用系统自带（Win11 内置 / Win10 下载式 bootstrapper，0 MB）。⚠️ 别选"离线捆绑 WebView2"，那要 +127 MB | **3–10 MB** |
| **图像/匹配计算** | Rust 自写 NCC（`image` crate）+ 可选 `candle`+`wgpu`（走系统 DX12/Vulkan，零额外 DLL） | **0**（若用 onnxruntime CPU ≈ +15 MB；**别用 tch/libtorch，那是 2 GB+**） |
| **OpenCV** | 不带（见上一节） | **0**（现状：压缩后约占 exe 的 45 MB） |
| **ffmpeg sidecar** | ① 不带，靠系统/用户指定 ② 精简构建（h264/hevc 解码 + NVENC + mp4 封装）③ 官方 full 静态版（ffmpeg+ffprobe） | **0 / ≈10–40 MB / 150–200 MB** |
| **模板素材** | 就是现在那 9.3 MB；转 WebP 可压到 1–2 MB | 9.3 MB |
| **CUDA 加速包** | 现在要下 2.75 GB 的 torch；改用 wgpu 后**完全不需要** | 省掉 2.75 GB |

三种落地形态：

| 形态 | 体积 | 前提 |
|---|---|---|
| **极简** | **8–15 MB** | 不带 ffmpeg，要求用户自备（或让用户指定路径） |
| **务实（推荐）** | **30–60 MB** | 自带精简 ffmpeg + ffprobe，开箱即用 |
| **偷懒** | 150–220 MB | 照搬现在的 full 版 ffmpeg —— **比现在的 91 MB 还大**，等于白改 |

> 对比现状：发布文件夹 **91 MiB**（exe 82.2 MiB + 松散素材 9.3 MB）。
> **结论：只要不把 full 版 ffmpeg 塞进包，Tauri 版能稳定落在 30–60 MB；复用系统 ffmpeg 甚至能压到 15 MB 以内。**
> 注：以上为工程量级预算（基于 Tauri 2 的官方分发参数与各组件的典型体积），不是实测值；真正数值要在 spike 阶段用实际构建确认。
>
> ⚠️ **本节只算了"安装包体积"。已经实测出它遗漏了两笔更大的账 —— 见 §10 的修正。**

---

## 10. 附三：WebView2 的真实成本（内存 / 磁盘 / 启动，全部实测）

### 10.1 为什么必须单独算这一笔

Tauri 的"轻"来自两点：① exe 极小；② 复用系统 WebView2 而不捆绑内核。
第 ② 点意味着**成本从安装包转移到了运行时的内存和系统磁盘**上——而这两笔在 §9 里没有计量。

### 10.2 实测方法

编译了一个最小 wry 程序（`wry 0.57` —— **Tauri 用的就是这同一个 WebView2 抽象层**，
`tao 0.37` 负责窗口），两个页面：

- `blank`：`<html><body style="background:#111"></body></html>`
- `ui`：完整界面（Canvas 时间轴 480 色块 + 播放头 + 预览区 + 20 组参数控件 + 中文）

用 Toolhelp32 枚举进程树，累计 **宿主进程 + 所有 `msedgewebview2.exe` 后代**的工作集，
等满 8 秒取终值。工具：`wvprobe/measure.py`、`reverse/tools/probe_wv2_mem.py`。

### 10.3 内存结果（本机实测）

| 方案 | 进程数 | 稳定 RSS | 启动到内存稳定 |
|---|---:|---:|---:|
| **Rust egui 自绘 UI**（PoC 实测） | 1 | **66.2 MB** | 瞬时 |
| **Python + tkinter GUI**（完整运行，非冷启动） | 1 | **97.2 MB** | ~0.5 s |
| **Tauri / wry 空白页** | **6** | **253.4 MB** | 1355 ms |
| **Tauri / wry 完整 UI** | **6** | **261.7 MB** | 1348 ms |
| （参照）SearchHost.exe 的 WebView2 组 | 7 | 411.8 MB | — |
| （参照）XiaomiPcManager 的 WebView2 组 | 6 | 286.6 MB | — |

单进程分解（`ui` 模式）：

```
msedgewebview2.exe (browser 进程)  119.8 MB   ← Chromium 内核本身，固定开销
msedgewebview2.exe                  42.6 MB   ← GPU 进程
msedgewebview2.exe                  41.8 MB   ← renderer
msedgewebview2.exe                  28.2 MB   ← utility
msedgewebview2.exe                   4.0 MB   ← crashpad
wvprobe.exe                         25.3 MB   ← 我们的 Rust 主进程
                                   ─────────
                          合计     261.7 MB
```

### 10.4 三个结论

1. **Tauri 的内存是 egui 的 3.9 倍、Python tkinter 的 2.6 倍。**
   "Rust 应用内存小"这条在 Tauri 上**不成立**——因为真正跑起来的是 Chromium。
   `wvprobe.exe` 自己只有 25.3 MB，另外 236 MB 全是 WebView2 的。

2. **这是"入场费"，与 UI 复杂度几乎无关**：
   空白页 253.4 MB vs 完整 UI 261.7 MB，**只差 8.3 MB（3%）**。
   那 119.8 MB 的 browser 进程是固定开销 —— 也就是说 **UI 越简单，Tauri 的相对劣势越大**。

3. **磁盘同样要算**：WebView2 Runtime 占 **587 MB**
   （对照 Edge 本体 593 MB），随 Edge 一起更新、不可裁剪。
   若目标机器未装 Runtime，安装包需额外携带约 127 MB 的离线安装器。

### 10.5 启动时间（本机实测）

| 阶段 | 实测 |
|---|---|
| WebView2 内核进程就绪（≥4 个后代） | **676–684 ms** |
| 应用内存稳定（可交互） | **1348–1355 ms** |

⚠️ 这与"Tauri 启动快"的直觉相反：Rust 原生 egui 是**瞬时出窗口**，Python 版 GUI 约 0.5 s。
Tauri 每次启动都要付 **0.7–1.4 秒的 Chromium 初始化成本**。
**它的优势在安装包体积，不在启动速度，也不在内存。**

### 10.6 对 §9 的修正

| §9 的说法 | 实测结论 |
|---|---|
| Tauri 外壳极小 | ✅ **确认**：实测 exe 仅 **0.59 MB** |
| 安装包能落在 30–60 MB | ✅ 方向正确（前提是别捆 WebView2 离线包和 full ffmpeg） |
| —— | ❌ **遗漏：运行时内存 +250 MB** |
| —— | ❌ **遗漏：系统磁盘 +587 MB（WebView2 Runtime）** |
| —— | ❌ **遗漏：启动多付 0.7–1.4 s** |

> **一句话：Tauri 是"用 250 MB 内存 + 590 MB 磁盘 + 1.4 秒启动，换 80 MB 安装包体积"的交换。**
> 对桌面工具类应用，这个交换几乎总是亏的。

### 10.7 对本项目选型的含义

| | Rust 原生（egui） | Tauri | Python（tk） |
|---|---:|---:|---:|
| 内存 | **66 MB** | 262 MB | 97 MB |
| 安装包 | ~5 MB | **0.6 MB** | — |
| 系统磁盘依赖 | 0 | **587 MB**（WebView2） | 0 |
| 启动 | **瞬时** | 1.35 s | ~0.5 s |
| Web 生态/复杂 UI | 弱 | **强** | 中 |

→ **Rust 原生 UI 在"内存 / 磁盘 / 启动"三项上全面占优，只在"用 Web 技术做复杂界面"时才轮到 Tauri。**
对「剪暂停」这种"一个窗口 + 一条时间轴 + 一块预览"的形态，egui 的能力完全够用，
**选用 Tauri 的收益（省 80 MB 安装包）远小于代价（+250 MB 内存、+590 MB 磁盘、启动慢 3 倍）。**

> 复现：
> ```bash
> cd wvprobe && cargo build --release
> python measure.py blank     # 空白页
> python measure.py ui        # 完整 UI
> python ../reverse/tools/probe_wv2_mem.py            # 系统内所有 WebView2 应用分组
> python ../dev/gui_probe.py                          # Python GUI 真实运行内存
> ```

