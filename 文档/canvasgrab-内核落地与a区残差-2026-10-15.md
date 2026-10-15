# canvasgrab 内核落地与 a 区残差（2026-10-15）

> **⚡ 更新（同日 13:15）：a 区残差已全案告破！！** 双层差异实锤：① cat 默认的 MMX
> vfilter 近似链（金标改用 accurate_rnd 语义即消）；② range 常数（7.1 硬编码 vs 9.0.2
> 参数化，canvasgrab A 区常数已修）。终验：全链逐字节（两段 × 300 帧）。
> **详见 `文档/a区残差全案告破-2026-10-15.md`。本文的取证资产（§2 全部手段）仍有效。**

> 目标：自写 CUDA combo 滤镜替代 overlay_cuda 版 canvas 链（framesync 不确定是 canvas 唯一死因），
> 拿到「确定性 + 单下载 + 875+ fps」的 GPU 混合段。**滤镜已落地、能跑、897 fps；逐字节验收
> 仅剩 a 区一个 ±1 舍入残差待挖。**

## 1. 已交付

| 项 | 状态 | 证据 |
|---|---|---|
| `vf_canvasgrab` 滤镜（ffmpeg_mui） | ✅ 可构建可运行 | 构建接线与用法见 `D:\ProgramData\ffmpeg_mui\BUILD_NOTES.md` §9 |
| 独跑速度（6200 帧） | ✅ **910 fps**（range 修复版） | B57（修复前 897） |
| 解码基线 | ✅ NVDEC == 软解全滤波**逐字节** | B33（300 帧，两侧各自确定性） |
| b 区（crop 360×150 + range LUT + pad） | ✅ 300 帧**逐字节** == cat | B32/B34 |
| 用法正确性 | ✅ canvasgrab == 库存 scale_cuda **逐字节** | B34（证明 kernel 用法与 OptA 一致） |
| a 区（area 缩放 + range） | ✅ **全链逐字节**（accurate_rnd 语义，两段 × 300 帧） | B57（残差告破，见新文档） |

## 2. a 区残差 —— 取证全记录

**现象**：vs cat 融合链差分：0~55 帧全干净、56 帧起 ±1 冒出（559/90000 → 9000/90000 封顶），
全部 a 区、b 区零差异、maxΔ=1、方向少双多。296/300 帧不干净。

**已排除**（全部有实验证据）：
1. **解码**：逐字节一致（B33）。
2. **SIMD vs C**：-cpuflags -sse2 全关后结果不变（B43）→ 非 SIMD 派遣。
3. **h/v 梯级 + 表**：仅缩放链（S，改走 yuv420p 输出）用模型复算 **256/256 值 0 失配**（B39c/B41）
   → hScale8To15、yuv2planeX_8、dither=64、系数表全部与模型一致。
4. **dither 图案**：纯色帧行内列分布均匀（无 x%8 图案）→ 非 ff_dither_8x8_128。
5. **融合路径结构**：O ≠ LUT8[S]（300 帧）；O ≠ G[S]（实测 G 表）；O ≠ 非融合 LUT[S]（对）——
   cat 融合路径**不是**「8-bit 域后套映射」结构。
6. **两版源码 diff**（7.1 vs 9.0.2）：hScale8To15 同、yuv2planeX_8_c 仅 (unsigned) 噪声、
   initFilter 语义同、dither 同、SIMD 一致；**range 函数换数学**：7.1 `(min(mid,30189)*19077-39057361)>>14`
   vs 9.0.2 `(mid*19078-39084288)>>14`(钳 32767) —— 但二者都试过，只解释 ~4/559。
7. **单级线性+移位族**：全 256 值区间约束求解**无解**（B40）；**两级嵌套舍入扫描**最优仍 22 失配（B44）。

**当前认知**：残差 = cat 7.1 融合（scale→gray 一体）路径里**某个还没定位的舍入相位差**，
效果 ±1 输出、随内容出现（亮部/细节处）。斜率/常数与 19078 系均对得上（纯色曲线 slope≈1.1644 ✓），
整体像「同一线性映射的舍入相位不同」。

**下一步攻击面（建议）**：
a. **直接仪器化**：用 `src/FFmpeg-n7.1` 源码树改入探针（打印 fused 路径实际调用的
   函数指针/h 中间值样本），编译小工具跑同一变换 → 一次定位；
b. 或对 cat-ffmpeg（gyan 87MB，或带符号）开 gdb 断点看 lumConvertRange 实际指向；
c. 拿到实际函数后按其数学改 `Subsample_Area_semiplanar8_semiplanar8` 的 range 行（一行之差）。

## 3. 复现与素材

- 脚本（本仓库 `开发工具/解码内耗时分析/`）：
  B32 验收 / B33 解码对拍 / B34 a 区三方对拍 / B35–B37 取证 / B38 结构验证 / B39–B44 曲线校准与求解
  （含 `extract_a.py`、`diff计数420.py`、`golden体检.py`）
- 关键素材（`run/`）：`full256_fused.raw`（256 纯色帧 O 曲线）、`solids*.raw`、
  `a_cat_fused.raw` / `a_canvasgrab.raw` / `a_stock_cuda.raw`（300 帧三方）、`s_scale_only.yuv420p`、
  `G_table.npy`（实测 8-bit 映射）
- ffmpeg_mui 二进制：`D:\ProgramData\ffmpeg_mui\build\ffmpeg.exe`（已含 canvasgrab）

## 4. 生产含义（暂记）

- 若 a 区残差攻下 → 混合进生产的前提齐了（确定性 + 单下载 + 897fps）→ 好窗口冲 9.4~9.6s。
- 若攻不下 → 退而评估「判定级等价」（±1 对帧差序列的实际影响，318 帧窗口上量化），
  与 skip_lf 先例（改像素但判定可控）同族决策。
