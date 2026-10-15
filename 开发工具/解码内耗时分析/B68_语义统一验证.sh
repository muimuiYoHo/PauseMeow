#!/bin/bash
# B68：语义统一（accurate_rnd）后的「混合 vs 纯 CPU」逐字节对照
#
# 背景（2026-10-15 下午）：FRAMEHASH 诊断发现混合模式段 4（GPU）首帧
#   [02×10,03,03,03,04,04,04] vs CPU 段 4 首帧 [02×10,03,03,03,03,04,04]
# ——CPU 链还是老链 flags=area（vscale 走 MMX 近似），GPU 链 canvasgrab 是
# 精确数学（7.1 语义）。修复：VF_SMALL / VF_合并 / 仅解码CUDA 链统一加 accurate_rnd。
# 本脚本重验：新链下混合 CSV 应与纯 CPU CSV 逐字节一致。
cd /d/work/MeowZanting/PauseMeow || exit 1
BIN=./target/release/zanting-miao.exe
GPU="D:/ProgramData/ffmpeg_mui/build/ffmpeg.exe"
V="测试集/通用-1.mp4"
OUT=开发工具/解码内耗时分析/run

echo "########## 1) 纯 CPU 基线（新链 acc，非 SL）##########"
$BIN --bench "$V" --cthreads 32 --seg 4 --noskip > "$OUT/b68_cpu.out" 2>&1
cp rust_bench.csv "$OUT/b68_cpu.csv"
grep -E "耗时|吞吐|暂停|误删" "$OUT/b68_cpu.out" | head -8 | sed 's/^/  /'

echo
echo "########## 2) 混合 3C+1G（新链）##########"
ZT_GPUFFMPEG="$GPU" $BIN --bench "$V" --cthreads 32 --seg 4 --gpu-seg 1 --noskip > "$OUT/b68_mix.out" 2>&1
cp rust_bench.csv "$OUT/b68_mix.csv"
grep -E "耗时|吞吐|暂停|误删" "$OUT/b68_mix.out" | head -8 | sed 's/^/  /'
echo "  -- 混合日志 --"
grep -E "GPU 混合|段版：" "$OUT/b68_mix.out" | head -6 | sed 's/^/  /'

echo
echo "########## 3) CSV 逐字节对照 ##########"
if cmp -s "$OUT/b68_cpu.csv" "$OUT/b68_mix.csv"; then
  echo "  ✓✓✓ 逐字节一致！！！（语义统一生效）"
else
  echo "  ✗ 仍有差异（见下）:"
  cmp "$OUT/b68_cpu.csv" "$OUT/b68_mix.csv" | head -3
fi

echo
echo "########## 4) 新链 vs 老链语义差（量化升级幅度，预期 ±1 级）##########"
if [ -f "$OUT/b64_cpu_noskip.csv" ]; then
  /d/ProgramData/py3.12.10/python.exe - <<'PYEOF'
import numpy as np
R = 'D:/work/MeowZanting/PauseMeow/开发工具/解码内耗时分析/run/'
a = np.loadtxt(R + 'b64_cpu_noskip.csv', delimiter=',', skiprows=1)  # 老链
b = np.loadtxt(R + 'b68_cpu.csv', delimiter=',', skiprows=1)         # 新链
dd = a != b
rows = np.where(dd.any(axis=1))[0]
print('  老链 vs 新链：差异行 %d / %d（%.2f%%）' % (len(rows), len(a), 100.0*len(rows)/len(a)))
if len(rows):
    d2 = np.abs(a[rows] - b[rows])
    print('  值差 max=%.4f mean=%.5f（diff 列，符号级 ±1 像素差放大后）' % (float(d2.max()), float(d2.mean())))
PYEOF
else
  echo "  （无老链基线 b64_cpu_noskip.csv，跳过）"
fi
