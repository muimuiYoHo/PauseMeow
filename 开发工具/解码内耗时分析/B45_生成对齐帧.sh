#!/bin/bash
# B45-a: 生成 -ss 236.433333 段精选帧（与 a_cat_fused.raw 帧对齐）
#   帧 0/56/60/100/200/299 的 Y 平面（extractplanes=y, gray8 1920x1080）
#   预期大小 6 × 2073600 = 12441600
cd /d/work/MeowZanting/PauseMeow || exit 1
CAT=/d/work/MeowZanting/cat-ffmpeg/ffmpeg.exe
V="测试集/通用-1.mp4"
OUT=开发工具/解码内耗时分析/run

"$CAT" -hide_banner -loglevel error -nostdin -threads 16 -ss 236.433333 -i "$V" -frames:v 300 \
  -vf "select='eq(n\,0)+eq(n\,56)+eq(n\,60)+eq(n\,100)+eq(n\,200)+eq(n\,299)',extractplanes=y" \
  -vsync 0 -f rawvideo -pix_fmt gray "$OUT/dec236_selY.raw"
ls -la "$OUT/dec236_selY.raw"
echo "预期 12441600 bytes；实际 $(( $(stat -c%s "$OUT/dec236_selY.raw") ))"
