#!/bin/bash
# B67: 段 4 真实 seek 点（-ss 710.533333 = (21334-18)/30）对拍 —— 200 帧全链
cd /d/work/MeowZanting/PauseMeow || exit 1
CAT=/d/work/MeowZanting/cat-ffmpeg/ffmpeg.exe
MUI=/d/ProgramData/ffmpeg_mui/build/ffmpeg.exe
V="测试集/通用-1.mp4"
OUT=开发工具/解码内耗时分析/run
VF_ACC='split[a][b];[a]format=yuv420p,scale=400:225:flags=area+accurate_rnd,format=gray[a1];[b]format=yuv420p,crop=360:150:1560:0,format=gray[b1];[b1]pad=400:150:0:0[b2];[a1][b2]vstack'

rm -f "$OUT/s4_cat.raw" "$OUT/s4_cg.raw"
"$CAT" -y -hide_banner -loglevel error -nostdin -threads 16 -ss 710.533333 -i "$V" -frames:v 200 -vf "$VF_ACC" -f rawvideo -pix_fmt gray "$OUT/s4_cat.raw"
"$MUI" -y -hide_banner -loglevel error -nostdin -hwaccel cuda -hwaccel_output_format cuda -ss 710.533333 -i "$V" -frames:v 200 -vf canvasgrab -f rawvideo -pix_fmt gray "$OUT/s4_cg.raw"
if cmp "$OUT/s4_cat.raw" "$OUT/s4_cg.raw"; then
  echo "  -ss 710.533333 : ✓ 一致（200 帧）"
else
  echo "  -ss 710.533333 : ✗ 有差异！！"
fi

# 附：解码层对拍（yuv420p 100 帧）
rm -f "$OUT/s4d_cat.yuv" "$OUT/s4d_cg.yuv"
"$CAT" -y -hide_banner -loglevel error -nostdin -threads 16 -ss 710.533333 -i "$V" -frames:v 100 -f rawvideo -pix_fmt yuv420p "$OUT/s4d_cat.yuv"
"$MUI" -y -hide_banner -loglevel error -nostdin -hwaccel cuda -hwaccel_output_format cuda -ss 710.533333 -i "$V" -frames:v 100 -vf hwdownload,format=nv12 -f rawvideo -pix_fmt yuv420p "$OUT/s4d_cg.yuv"
if cmp "$OUT/s4d_cat.yuv" "$OUT/s4d_cg.yuv"; then
  echo "  解码层 710.533333 : ✓ 一致（100 帧）"
else
  echo "  解码层 710.533333 : ✗ 有差异！！"
fi
