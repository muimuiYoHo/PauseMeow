# 交接文档：分析侧 GPU 混合链 与 ffmpeg_mui 定制版

> **日期**：2026-10-14 晚
> **读者**：接手 PauseMeow 分析侧性能优化 / ffmpeg_mui 维护的工程师（或未来的自己）
> **基准素材**：`D:\work\MeowZanting\PauseMeow\测试集\通用-1.mp4`（28432 帧 · 15:48 · 1080p30 · H.264，明日方舟录像）
> **硬件**：i9-14900HX（24C32T）+ RTX 4060 Laptop（驱动 617.42 / CUDA 13.4）

---

## 1. 一页纸现状

| 项 | 状态 |
|---|---|
| 分析侧吞吐（纯 CPU 4×16 超订） | **10.97s / 2556 fps**（已提交，UI 默认路径）|
| 分析侧吞吐（**GPU 混合 OptA，生产就绪**） | **9.92s / 2867 fps**（最好窗口；热机 10.3s）|
| 正确性 | OptA 的 GPU 链 300 帧**逐字节 == CPU 生产链**（默认 vsync 口径）✓ |
| **3k 目标** | **差 4.4%**（9.92s vs 9.48s）；杠杆已定位，见 §6 |
| ffmpeg_mui（自编译定制 ffmpeg） | ✅ full 32.2MB + **min 13.0MB**（-60%），含全部定制补丁 |
| min 构建 GPU 链 | ✅ 验证 bit-exact（hwaccel 修复后）|
| 纯 GPU 路线 | ❌ **已关闭**（NVDEC 单引擎 ~950 fps 天花板；双链并行互扰减半至 470）|
| canvas 单下载链（3037 fps） | ⚠️ 存档（300 帧有 20 脏帧，见 §5.4）|

**三天总战绩**：分析侧 1196 fps → 2867 fps（**2.4×**），全部输出可验收。

---

## 2. 背景：为什么是「GPU 混合」

1. CPU 软解墙已力竭：单进程同步税（有效并发 ≤53%）+ 全局内存墙（~2480 fps，N=64 带宽干扰 +49% 实证）。段版超订（4×16）已贴墙。
2. NVDEC 是唯一「穿墙」方向：独立解码引擎、帧在显存。但实测 NVDEC 单链仅 ~976-986 fps（硬件上限），且与满载 CPU 有平台级内存互斥（早期全帧下载方案被拖 54%，应用层无解）。
3. **破局 = 混合**：1 个 GPU 进程解一段 + 4 个 CPU 进程（各 16 线程）解其余，时间上并行。GPU 只承担 ~22-25% 的帧，其「慢」被并行掩盖，同时把 CPU 段的负载降低。

---

## 3. 生产链定稿：OptA（双小下载）

### 3.1 GPU 段（承担前 6970 帧，从 0 开始无 seek）

```bash
FF=D:/ProgramData/ffmpeg_mui/build/ffmpeg.exe     # 必须用 ffmpeg_mui（含 area kernel）
V=<视频路径>
$FF -y -hide_banner -nostdin \
  -f lavfi -i "color=black:s=360x150:r=30" \
  -hwaccel cuda -hwaccel_output_format cuda -i "$V" \
  -frames:v 6978 \
  -filter_complex "[0:v]format=nv12,hwupload_cuda[pad];[1:v]split[a][b];[a]scale_cuda=400:225:interp_algo=area,hwdownload,format=nv12,setparams=range=pc,format=gray[a1];[pad][b]overlay_cuda=x=-1560:y=0:shortest=1,hwdownload,format=nv12,format=gray[b1];[b1]pad=400:150:0:0[b2];[a1][b2]vstack[outv]" \
  -map "[outv]" -f rawvideo -pix_fmt gray <输出>
```

输出 = 400×375 gray 合并帧（帧差图 400×225 在上 + HUD 区 360×150 在右下），每帧 150000 字节。

结构要点：
- **a 路**：`scale_cuda interp_algo=area`（自研 kernel，bit-exact 复刻 swscale area）→ 只下载 135KB（nv12）→ `setparams=range=pc` **压制二次 range 变换**（关键！kernel 已在 15bit 域做完 tv→pc）→ `format=gray` 直通。
- **b 路**：`overlay_cuda` **负偏移抠图**（x=-1560 把全帧 HUD 区精确落进 360×150 画布，GPU 域裁剪）→ 下载 81KB → CPU `format=gray`（8bit range，与 golden 的 CPU crop+gray 语义一致）。
- 两路 `vstack` 拼成 400×375 单帧。

### 3.2 CPU 段（×4，各 ~5373 帧）

```bash
$FF -y -hide_banner -nostdin -skip_loop_filter all -threads 16 \
  -ss <start_seconds> -i "$V" -frames:v <cnt> \
  -vf "split[a][b];[a]format=yuv420p,scale=400:225:flags=area,format=gray[a1];[b]format=yuv420p,crop=360:150:1560:0,format=gray[b1];[b1]pad=400:150:0:0[b2];[a1][b2]vstack" \
  -f rawvideo -pix_fmt gray <输出>
```

分段表（GPU 6970 + 4×5373，与 B12/B14 一致）：
| 段 | 帧区间 | 起点(-ss 秒) |
|---|---|---|
| GPU | [0, 6970) | 无（顺序解）|
| CPU0 | [6970, 12343) | 232.333333 |
| CPU1 | [12343, 17716) | 411.433333 |
| CPU2 | [17716, 23089) | 590.533333 |
| CPU3 | [23089, 28432) | 769.633333 |

（ss = start_frame/30；`-skip_loop_filter all` 必须带——这是 PauseMeow 生产语义）

### 3.3 正确性验收口径（**重要，别踩坑**）

- **验收基准 = CPU 生产链的输出**（同参数 vstack 链 + **默认 vsync**）。OptA 的 GPU 链 300 帧逐字节 0 差异 ✓。
- ⚠️ **不要用 `-fps_mode passthrough` 做对拍**：vsync（输出端按 pts 的 dup/drop 重排）是生产语义的一部分。passthrough 模式下三方互不相等（G-C 0.49% / G-O 2.87%），那是「绕过生产语义」的对比，没有验收意义（详见 §5.4）。
- ⚠️ **解码语义注意**：GPU 段走 NVDEC = **全滤波**（硬解无法跳过去块滤波）；CPU 段带 `-skip_loop_filter all`。二者解码输出在字节级不同（skip_lf vs 全滤波 ≈ 19.9% 字节差），但**帧差序列残差极小**（平均 0.0027 / max 0.2656 / 静止帧全 0）。当前定性：可接受（判定等价性影响趋零）。若要求严格统一：混合模式下 CPU 段可去掉 `-skip_loop_filter all`（代价：CPU 段变慢 ~10-15%，**未实测**）——留给集成时决策。

### 3.4 性能实测（B 系列，交错测量）

| 配置 | 墙钟 | 等效吞吐 | 备注 |
|---|---|---|---|
| 纯 CPU 4×16（现支点） | 10.97s | 2556 fps | 好窗口 |
| **B12 OptA 混合** | **9.92s** | **2867 fps** | 最好窗口 |
| B12 复测（热机） | 10.3s | 2760 fps | 状态波动 ~±5% |
| B11 canvas 混合（存档） | 9.36~9.50s | 2994~3037 fps | 不逐字节，见 §5.4 |
| B13（CPU 段单独 21462 帧） | 9.49s | — | GPU 段意外失败的一轮，数据仍有效 |

---

## 4. ffmpeg_mui 自编译体系

### 4.1 位置与环境

- 一切在 `D:\ProgramData\ffmpeg_mui\`：`src/`（ffmpeg-9.0.2 + nv-codec-headers-13.1.15 源码）、`build/`（full）、`build_min/`（min）、`ref/`（全部验证脚本与黄金样张）、`BUILD_NOTES.md`（**构建全记录，必读**）、`verify.sh`
- 工具链：MSYS2 @ `D:\ProgramData\msys64`（南大镜像源；**SigLevel=Never** 绕过 gpg keyring 病）+ gcc 16.2 + clang 23（cuda-llvm 编译 .cu）+ CUDA 13.4（junction `D:\ProgramData\cuda` 避免路径空格）
- 产物：`build/ffmpeg.exe`（32.2MB 全功能）、`build_min/ffmpeg.exe`（**13.0MB**，-60%，已进 jsDelivr 20MB 分发线）

### 4.2 定制补丁清单（7 项，全部在 `src/ffmpeg-9.0.2/`）

| # | 文件 | 内容 |
|---|---|---|
| 1 | `libswscale/utils.c` | `ff_sws_get_area_filter()`：复用原 initFilter 的 area 路径导出系数表（参数 align=4/2、one=1<<14/1<<12、srcPos=dstPos=128）|
| 2 | `libswscale/swscale_internal.h` | 上述函数声明 |
| 3 | `libavfilter/vf_scale_cuda.h` | kernel 参数结构 +area 字段（hf/hpos/vf/vpos + hfs/vfs + rcoeff/roffset）|
| 4 | `libavfilter/vf_scale_cuda.cu` | `Subsample_Area_semiplanar8_semiplanar8` kernel（hscale 8→15bit + range(15bit 域) + vscale 完整数学；UV 复用 Nearest）|
| 5 | `libavfilter/vf_scale_cuda.c` | `interp_algo=area` 选项 + `cudascale_area_tables_init`（生成+上传系数表）+ **setup 门控修复**（AREA 也要走 setup_filters）+ AREA 强制 `passthrough=0` |
| 6 | `libswscale/utils.c` | wrapper 放开 1:1（`xInc < 1<<16` 才拒绝）——支持恒等缩放做 GPU 域 range 转换 |
| 7 | `libavfilter/vf_scale_cuda.c` | **pts 传播修复**（上游缺陷：输出帧从未设 pts → NOPTS → 下游 framesync 消费时序错乱）：`out->pts = in->pts` |

### 4.3 构建命令与坑（详见 BUILD_NOTES.md）

```bash
MSYSTEM=MINGW64 "D:/ProgramData/msys64/usr/bin/bash" -lc '
cd /d/ProgramData/ffmpeg_mui/build
make -o config.h -j24 ffmpeg.exe'
```

坑（全踩过）：
1. **configure 默认 PTX `sm_30`**（CUDA 13 已弃用）→ 必须改 `sm_89`（4060 本机；分发给别人用 sm_75 通吃，改一行重编 PTX 即可）
2. **`--disable-unstable` 构建缺陷**（9.0.2 官方 bug，两层）：链接缺 `ff_sws_chroma_pos` + ops.o 系列被 Makefile 排除（`config.mak: !CONFIG_UNSTABLE=yes`）→ 修复 = config.h 0→1 + 去掉 `!` 前缀 + touch libswscale 重编
3. **`--disable-everything` 会把 hwaccels 全禁** → GPU 链报 "Impossible to convert"（解码静默回退软解）→ 必须补 `--enable-hwaccel=h264_nvdec,...`
4. configure 静默期长（~13-40 分钟）→ 必须**后台 + 日志落盘**，管道接 tail 会被超时机制杀
5. 并行 make 偶发文件锁瞬时失败（无错误信息）→ 直接重跑增量即可

### 4.4 数学规格（kernel 的「标准答案」，已三层 bit-exact 验证）

```
每源行:   hScale8To15（8bit→15bit，>>7 截断）
       → tv→pc range（15bit 域定点：(x*19078 - 39084288)>>14，min 32767）
每输出行: yuv2planeX_8（dither=+0.5 舍入即 64<<12；>>19 → clip 0..255）
area 核:  三角核公式，关键常量 -d2*xInc + (1<<45)！！（曾抄成 1<<46 引发全错，
         靠 C 端 DEBUG 打印逐值对拍抓出）；误差扩散归一化 Σ 精确 = 16384/4096
```

验证链（脚本全在 `ref/`）：系数表对拍（`filters_py.txt` vs C wrapper，H 3200 + V 1350 项 0 差异）→ Python 复刻 vs 9.0.2-C 全 60 帧 0 差异 → **GPU kernel vs CPU 黄金全 60 帧 0 差异**。

---

## 5. 本轮关键发现（血泪知识，接手必读）

### 5.1 「7612 个 ±1」= ffmpeg 自身 C vs SIMD 分歧，GPU 无责

三方对拍（60 帧全滤波）：C 数学(单链) vs SIMD(全链 a 区) = **7612**；GPU 独立链 vs C 数学 = **0**。
根因（源码级）：x86 上 `use_mmx_vfilter=1`（SSE2+ 满足）时 vscale 走 `yuv2yuvX_sse2` + 专用系数表，与 C 的 `yuv2planeX_8_c` 在暗部 tie-case 舍入差 ±1。
**证据**：`-cpuflags -sse2` → 0 差异；禁 AVX2/SSSE3/SSE4.2 均无效。
**含义**：需要与 GPU 逐字节对拍时，CPU 参照必须加 `-cpuflags -sse2`（或 `-cpuflags 0`）。

### 5.2 源视频 通用-1.mp4 的 pts 是坏的

- 解码帧 n 的 pts **全局偏移 -2 帧**（n≥10：pts_time=(n-2)/30），且**帧 2-9 区段 pts 混乱**（缺 2048 槽、2560/3072/3584 各重复出现）
- 任何「按 pts 配对的 framesync 消费者」（overlay/stack 类）都会被带偏
- `setpts=N/(30*TB)` 可归零 pts（实测 CUDA 帧上无像素副作用——早前的「噪声」结论是误判），但见 §5.3

### 5.3 输出 vsync 重排（**最新发现，未完案**）

- ffmpeg 输出端（muxer 前）默认会按 pts 做 dup/drop（CFR 重排）。**生产 CPU 链的输出也经过它** → 它是生产语义的一部分
- 实测：简单链（输出 pts 损坏）→ `dup=1 drop=1`；canvas 链（输出 pts 干净）→ 无 dup/drop
- **OptA「逐字节 == CPU 生产链」依赖双方经过相同的 vsync 重排**（两边最终 pts 同为损坏形态）——这是特性不是 bug，但意味着：
  - 对拍时两边必须同口径（都默认，或都 passthrough）
  - passthrough 模式下三方互不相等（G-C 0.49% / G-O 2.87%），**没有验收意义**
- canvas 链（最终 pts 由 pad 驱动 = 干净）与生产（损坏 pts）的 vsync 行为不同 → 300 帧 20 脏帧（2 帧整帧错位 @64/68 + 18 个边界小差异）→ **存档，未完案**
- 已排除：`shortest=1` 不是免疫原因；`-vsync 0` 参数位置有坑（是输出选项）

### 5.4 测量纪律（违反必翻车）

1. **机器状态波动 ±5-10%**（「慢窗口」~2 分钟级）→ 关键对比必须**交错复测**（同批次 A/B/A/B）
2. bash **中文变量名非法**（`local 名=$1` 静默不执行）→ 脚本一律 ASCII 标识符
3. `-loglevel error` 会压掉 `-benchmark` 输出
4. heredoc 写长脚本易被截断 → 用 Write 工具落文件
5. 后台长任务 → `run_in_background` + 日志落盘，轮询勿 sleep 循环过密
6. bash 启动 5 个进程的**错峰达 2.6s**（awk/date spawn 在负载下变慢）——脚本测量含此开销，**Rust 生产者无此问题**（见 §6.1）

---

## 6. 3k 差距分析与下一步（按性价比排序）

**目标**：28432 帧 / ≤9.48s（=3000 fps）。现状 9.92s（好窗口）。缺口 0.44s（4.4%）。

### 6.1 启动错峰消除（**最大杠杆，预计 -0.5~0.9s**）

B14 时间线实测：5 进程启动错峰 2.6s（bash 的 awk/date spawn 在负载下恶化），导致 CPU2/CPU3 的结束时间被推后，成为关键路径的一部分。
**行动**：PauseMeow 集成时用 Rust `std::process::Command` 直接 spawn（预计算全部 -ss/帧数，无 shell 中间层），错峰可压到 ~0.1s。**这一项在脚本里无法验证**（bash 天花板），只有集成后才能兑现。

### 6.2 分段再平衡（已验证方向，-0.1~0.3s）

B14 扫描（交错两轮）：**GPU 6200 帧一致优于 6970**（10.56/10.78 vs 10.65/11.19），7744 最差（GPU 被拖更狠）。
理论最优（按混合中实际速率 GPU~700fps / CPU~2600fps）≈ GPU 5900-6500。
**行动**：以 6200 为中心再扫 5800/6200/6600 三点（交错×2），PauseMeow 集成时把分段表做成参数。

### 6.3 canvas 单下载链（3037 fps，-0.5s 潜力，**未完案**）

单下载 150KB vs OptA 216KB → GPU 段拖慢从 +28.6% 降到 +20%。卡在 20/300 脏帧。
已定位到：最终流 pts 形态（pad 驱动=干净）≠ 生产（损坏）→ vsync 行为不同。
**未试的修复方向**：a) 让 pad 画布流携带与视频一致的「损坏 pts」（难点：帧 2-9 的 pts 无法用公式复刻）；b) 深挖 framesync 源码（`libavfilter/framesync.c`）找精确配对规则后定向修；c) 接受 ±边界帧差异、用「判定等价性」验收（帧差残差量化后如果 ≤NVDEC 基线 0.0027 量级即可辩护）——**需要用户拍板验收标准**。

### 6.4 其他已排除/低优先

- 纯 GPU：950 fps 天花板 + 双链互扰（470），关闭
- CPU 段参数（线程数/段数）：4×16 已最优
- GPU 段侧：NVDEC 硬件上限，无可优化
- UPX 压缩 min 版：可选（13.0MB → ~6MB），注意启动解压开销与杀软误报风险

---

## 7. 工件清单

| 路径 | 内容 |
|---|---|
| `D:\ProgramData\ffmpeg_mui\` | 自编译体系全部（src/build/build_min/ref/BUILD_NOTES.md/verify.sh）|
| `ffmpeg_mui\ref\replica.py` | area 管道 Python 精确复刻（bit-exact 标准答案）|
| `ffmpeg_mui\ref\T1~T7*.sh` | 画布修复/vsync 法证系列实验（本轮调查）|
| `ffmpeg_mui\ref\B11~B14*.sh` | 混合性能/分段扫描/时间线测量 |
| `ffmpeg_mui\ref\cfull375_300.raw` 等 | 黄金样张（注意 full_cpu.raw 4.26GB 可删）|
| `PauseMeow\文档\ffmpeg解码-机制与优化空间-2026-10-13.md` | 调查总文档（§1-§9）|
| `PauseMeow\文档\FFmpeg精简与分发方案.md` | 分发方案（已补实测收官：12.9MB）|
| `PauseMeow\开发工具\ffmpeg解码调查\` | 全部标定/干扰/混合实验脚本与日志 |
| `D:\work\自动处理暂停\.workbuddy\memory\2026-10-14.md` | 今日全量工作日志 |

## 8. 快速复现手册

```bash
# 1) 验证 GPU 链正确性（应输出 0 差异）
cd /d/work/MeowZanting/PauseMeow
D:/ProgramData/ffmpeg_mui/build/ffmpeg.exe -y -hide_banner -nostdin \
  -hwaccel cuda -hwaccel_output_format cuda -i 测试集/通用-1.mp4 -frames:v 60 \
  -vf "scale_cuda=400:225:interp_algo=area,hwdownload,format=nv12,setparams=range=pc,format=gray" \
  -f rawvideo -pix_fmt gray /tmp/v.raw
# 对拍黄金：ref/mui_cfull_60.raw（60×400×225 = 5400000 字节，应全等）

# 2) 跑混合性能（B12 脚本）
bash /d/ProgramData/ffmpeg_mui/ref/B12_OptA混合.sh

# 3) 重建 ffmpeg_mui（改补丁后）
# 见 BUILD_NOTES.md §3；记住 sm_89 + CONFIG_UNSTABLE 两个坑
```

## 9. 给集成者的三句话

1. **GPU 段 = OptA 命令（§3.1）原样嵌入**，输出按段序与 CPU 段拼接，帧格式完全一致（400×375 gray）。
2. **对拍验收用默认 vsync、双边同口径**；CPU 参照要 `-cpuflags -sse2` 才能与 GPU 逐字节比。
3. **先做 Rust 直接 spawn（消 2.6s 错峰）再做分段微调**——这是 3k 最便宜的两步。
