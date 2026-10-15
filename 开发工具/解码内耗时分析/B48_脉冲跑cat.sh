#!/bin/bash
# B48: 脉冲输入跑 cat 融合链（also 非融合 对照）
cd /d/work/MeowZanting/PauseMeow || exit 1
CAT=/d/work/MeowZanting/cat-ffmpeg/ffmpeg.exe
OUT=开发工具/解码内耗时分析/run
PY=/d/ProgramData/py3.12.10/python.exe

"$PY" 开发工具/解码内耗时分析/B48_生成脉冲.py || exit 1

"$CAT" -hide_banner -loglevel error -nostdin -f rawvideo -pix_fmt yuv420p -s 1920x1080 -i "$OUT/pulse_in.yuv" -frames:v 8 \
  -vf "format=yuv420p,scale=400:225:flags=area,format=gray" -f rawvideo -pix_fmt gray "$OUT/pulse_cat_fused.raw"

"$CAT" -hide_banner -loglevel error -nostdin -f rawvideo -pix_fmt yuv420p -s 1920x1080 -i "$OUT/pulse_in.yuv" -frames:v 8 \
  -vf "format=yuv420p,scale=400:225:flags=area,format=yuv420p,format=gray" -f rawvideo -pix_fmt gray "$OUT/pulse_cat_unfused.raw"

ls -la "$OUT/pulse_cat_fused.raw" "$OUT/pulse_cat_unfused.raw"
echo "（预期 8 × 90000 = 720000 bytes）"
