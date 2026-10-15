#!/bin/bash
# B49: cat 融合链 300 帧 —— SIMD 全开 vs 全关（-cpuflags 0）的真实内容对拍
#   假说：cat 实际跑 SIMD 版 hscale/vscale；C 参考（我们的复刻路径）与其在亮内容上差 ±1
cd /d/work/MeowZanting/PauseMeow || exit 1
CAT=/d/work/MeowZanting/cat-ffmpeg/ffmpeg.exe
V="测试集/通用-1.mp4"
OUT=开发工具/解码内耗时分析/run
PY=/d/ProgramData/py3.12.10/python.exe
VF="format=yuv420p,scale=400:225:flags=area,format=gray"

echo "== 1) SIMD 全开（应复现 a_cat_fused.raw）=="
"$CAT" -hide_banner -loglevel error -nostdin -threads 16 -i "$V" -frames:v 300 -vf "$VF" -f rawvideo -pix_fmt gray "$OUT/a_cat_simd_on.raw"

echo "== 2) SIMD 全关（-cpuflags 0 → 纯 C 路径）=="
"$CAT" -hide_banner -loglevel error -nostdin -cpuflags 0 -threads 16 -i "$V" -frames:v 300 -vf "$VF" -f rawvideo -pix_fmt gray "$OUT/a_cat_simd_off.raw"

echo "== 3) 一致性检查：simd_on vs a_cat_fused（同命令历史素材）=="
cmp "$OUT/a_cat_simd_on.raw" "$OUT/a_cat_fused.raw" && echo "  ✓ 相同（素材稳定）" || echo "  ✗ 不同（!!）"

echo "== 4) 关键对比：simd_off vs simd_on =="
if cmp "$OUT/a_cat_simd_off.raw" "$OUT/a_cat_simd_on.raw"; then
  echo "  ✓✓ SIMD 开/关逐字节一致 → SIMD 不是元凶（真实内容也不变）"
else
  echo "  ✗ SIMD 开/关有差异！逐帧分布："
  "$PY" 开发工具/解码内耗时分析/diff计数.py "$OUT/a_cat_simd_off.raw" "$OUT/a_cat_simd_on.raw" 90000 | head -12
fi

echo "== 5) 三方一览（帧 56/60 差异数）=="
"$PY" -c "
import numpy as np
R = 'D:/work/MeowZanting/PauseMeow/开发工具/解码内耗时分析/run/'
def L(p): return np.fromfile(R+p, np.uint8).reshape(-1, 225, 400).astype(np.int64)
on = L('a_cat_simd_on.raw'); off = L('a_cat_simd_off.raw'); fused = L('a_cat_fused.raw')
for F in (0, 56, 60, 100, 299):
    print(f'帧{F:3d}: on-vs-off {int((on[F]!=off[F]).sum()):6d}   on-vs-fused {int((on[F]!=fused[F]).sum()):6d}')
" 2>&1
