#!/bin/bash
# B33: 解码基线对拍 —— NVDEC(hwaccel cuda) vs 软解全滤波(-threads 16)，300 帧原始 yuv420p
# 目的：canvasgrab a 区第 56 帧起的 ±1 差异，到底是解码差还是 scale 数学差
cd /d/work/MeowZanting/PauseMeow || exit 1
MUI=/d/ProgramData/ffmpeg_mui/build/ffmpeg.exe
CAT=/d/work/MeowZanting/cat-ffmpeg/ffmpeg.exe
V="测试集/通用-1.mp4"
OUT=开发工具/解码内耗时分析/run
mkdir -p "$OUT"

echo "== 1) cat 软解×2（确定性）=="
"$CAT" -hide_banner -loglevel error -nostdin -threads 16 -i "$V" -frames:v 300 -f rawvideo -pix_fmt yuv420p "$OUT/dec_cat_a.yuv"
"$CAT" -hide_banner -loglevel error -nostdin -threads 16 -i "$V" -frames:v 300 -f rawvideo -pix_fmt yuv420p "$OUT/dec_cat_b.yuv"
cmp "$OUT/dec_cat_a.yuv" "$OUT/dec_cat_b.yuv" && echo "  cat 确定 ✓" || echo "  ✗ cat 两次不一致（!!）"

echo "== 2) MUI NVDEC×2（确定性）=="
"$MUI" -y -hide_banner -loglevel error -nostdin -hwaccel cuda -hwaccel_output_format cuda -i "$V" -frames:v 300 -vf hwdownload,format=nv12 -f rawvideo -pix_fmt yuv420p "$OUT/dec_mui_a.yuv"
"$MUI" -y -hide_banner -loglevel error -nostdin -hwaccel cuda -hwaccel_output_format cuda -i "$V" -frames:v 300 -vf hwdownload,format=nv12 -f rawvideo -pix_fmt yuv420p "$OUT/dec_mui_b.yuv"
cmp "$OUT/dec_mui_a.yuv" "$OUT/dec_mui_b.yuv" && echo "  mui 确定 ✓" || echo "  ✗ mui 两次不一致（!!）"

echo "== 3) 交叉对拍（NVDEC vs 软解全滤波）=="
if cmp "$OUT/dec_cat_a.yuv" "$OUT/dec_mui_a.yuv"; then
  echo "✓✓✓ 解码逐字节一致 → 差异 100% 在 scale/滤镜侧"
else
  echo "✗ 解码就不同 —— 逐帧/逐平面分布："
  /d/ProgramData/py3.12.10/python.exe 开发工具/解码内耗时分析/diff计数420.py "$OUT/dec_cat_a.yuv" "$OUT/dec_mui_a.yuv"
fi
