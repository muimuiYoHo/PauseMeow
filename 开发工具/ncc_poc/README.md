# NCC on GPU —— 可行性 PoC

**结论先说**：GPU 版 NCC 比 CPU 单线程快 **85.6×**（全量）/ **45~64×**（含传输的批量），
但**端到端只省约 2~3%** —— 因为解码占了全流程 89%，NCC 被它掩盖。

保留这个 PoC 是为了：① 真要用时不用重新踩编译坑；② 量化过，不是估算。

---

## 文件

| 文件 | 说明 |
|---|---|
| `ncc_bench.cu` | 基准程序：CPU 标量 vs CUDA kernel，含传输开销与多批大小 |
| `tpl_pause.gray` / `tpl_resume.gray` / `tpl_spd1.gray` / `tpl_spd2.gray` | 4 个模板的原始灰度（由 `assets/*.png` 导出） |
| `make_data.py` | 生成模板 + 抽帧的脚本（需要 Pillow） |

`frames.gray` 不进仓库（108 MB）—— 用 `make_data.py` 现生成。

---

## ⚠️ 编译：四个坑（都踩过）

### 1. 路径必须纯 ASCII

CUDA 工具链对非 ASCII 路径支持差（与 `rc.exe`/`link.exe` 同类问题，见交接文档 §0）。
**所以在 `/tmp`（`C:\Users\...\AppData\Local\Temp`）下编译，不要在 `开发工具/` 里编。**

### 2. `reg.exe` 被安全策略拉黑 → 工具找不到 SDK

`nvcc` 会查注册表定位 MSVC / Windows SDK，而本机**把 `reg.exe` 拉黑了**
（和 `build.rs` 当年用 `winres` 失败是同一个根因）。表现为：

```
fatal error C1083: 无法打开包括文件: "corecrt.h"
```

**解法**：手工给出 `INCLUDE` / `LIB`，绕开注册表查询。

### 3. Git Bash 会把 `/wd4819` 当路径转换

MSYS2 的路径转换会把 `/wd4819` 变成 `D:/Program Files/.../wd4819`，然后 cl 报
`cannot open source file "D:/Program"`。

**解法**：`export MSYS2_ARG_CONV_EXCL='*'`

### 4. nvcc 的前端不吃中文（标识符和注释都不行）

- 中文标识符 → `error: unrecognized token`
- **中文注释**（哪怕在 `//` 后面）→ `error: expected a declaration`

原因是 nvcc 前端按系统码页（936/GBK）读文件，UTF-8 中文被误解析。

**解法**：**这个 .cu 文件必须保持纯 ASCII**（标识符 + 注释都是）。
项目其他文件走中文命名没问题，就这个不行。

---

## 编译命令（Git Bash）

```bash
cd /tmp && mkdir -p nccpoc && cd nccpoc
cp "D:/work/MeowZanting/PauseMeow/开发工具/ncc_poc/ncc_bench.cu" .
cp "D:/work/MeowZanting/PauseMeow/开发工具/ncc_poc/tpl_"*.gray .
"D:/work/MeowZanting/cat-ffmpeg/ffmpeg.exe" -y -hide_banner -loglevel error \
  -i "D:/work/MeowZanting/明日方舟(282).mp4" -frames:v 2000 -an \
  -vf "crop=360:150:1560:0,format=gray" -f rawvideo -pix_fmt gray frames.gray

export MSYS2_ARG_CONV_EXCL='*'
MSVC="C:/Program Files (x86)/Microsoft Visual Studio/2022/BuildTools/VC/Tools/MSVC/14.44.35207"
SDK="C:/Program Files (x86)/Windows Kits/10"
CUDA="C:/Program Files/NVIDIA GPU Computing Toolkit/CUDA/v13.4"
export INCLUDE="$MSVC/include;$SDK/Include/10.0.26100.0/ucrt;$SDK/Include/10.0.26100.0/shared;$SDK/Include/10.0.26100.0/um;$CUDA/include"
export LIB="$MSVC/lib/x64;$SDK/Lib/10.0.26100.0/ucrt/x64;$SDK/Lib/10.0.26100.0/um/x64;$CUDA/lib/x64"

"/c/Program Files/NVIDIA GPU Computing Toolkit/CUDA/v13.4/bin/nvcc.exe" \
  -O3 -arch=sm_89 -ccbin "$MSVC/bin/Hostx64/x64" -Xcompiler /wd4819 \
  -o ncc_bench.exe ncc_bench.cu

./ncc_bench.exe 2000
```

> `-arch=sm_89` = RTX 4060 Laptop（Ada，compute 8.9）。
> 换卡要改这里（`nvidia-smi --query-gpu=compute_cap --format=csv`）。

---

## 实测结果（2000 帧 / 648,000 个 NCC 任务 / RTX 4060 Laptop）

```
CPU scalar (single thread)   0.752 ms/frame      ← 本 PoC；项目 AVX2 版是 2.14 ms/frame
                                （用项目值算，GPU 的倍率还要更高）

GPU batch   kernel    H2D      total    vs CPU 1-thread
   1        458.5     42.0     500.6     3.01x
   8         57.6     21.9      79.5    18.92x
  32         15.8     17.0      32.9    45.74x
 128         10.7     16.5      27.2    55.31x
 512          7.8     15.6      23.4    64.28x
全量          7.9      9.7      17.6    85.60x   H2D 带宽 11.17 GB/s

正确性：max diff 5.39e-05，0/8000 超阈 ✓
```

### 读法

- **kernel 本身极快**：全量 7.9 ms 算完 648,000 个任务（≈ 0.004 ms/帧）
- **批大小决定成败**：batch=1 时 3×（kernel 启动开销吃掉一切）；
  **batch ≥ 32 才划算**（45× 起）
- **H2D 不是瓶颈**：11.17 GB/s，全量 108 MB 只要 9.7 ms
- 小批量传输效率低（batch=512 时只有 1.77 GB/s）——同步开销摊不开

### 换算到真实场景（21032 实算帧）

| | 时间 | 占用 CPU |
|---|---|---|
| CPU（项目 AVX2，16 线程） | ≈ 45 CPU秒 ÷ 16 ≈ **2.8 s** | 16 核被占 ~2.8 s |
| GPU（batch=128） | **≈ 0.29 s + 传输 0.10 s** | **0 核**（只占 PCIe 与 GPU） |

省下的 ≈ 45 CPU秒 → 分摊到 53 s 的分析里，约等于**释放 0.85 个核（2.6%）**。

---

## 为什么不值得现在就做

1. **解码占全流程 89%**（53.2 s 里 47.6 s），NCC 全免费也只省 2~3%
2. 要落地得引入 `cudarc` + CUDA 运行时，**破坏「单 exe、零外部运行时」的气质**
   （当前只有 ffmpeg 一个外部依赖，且可以不带）
3. 收益 < 复杂度

## 什么时候就值得了

- **CPU 变弱时**：4~8 线程的低端机器上，NCC 会占全流程 10~20%
- **计算量变大时**：比如锚点从 4 个加到 20 个、或搜索半径从 ±4 放大
- **要跑批时**：一次导入多个视频，GPU 的固定开销被摊薄

> 测这类方案时，**把 CPU 限到 24 线程**（`-threads 24`）模拟中低端 CPU ——
> 否则 32 线程的 i9 会让 GPU 的优势显得比真实情况小。
