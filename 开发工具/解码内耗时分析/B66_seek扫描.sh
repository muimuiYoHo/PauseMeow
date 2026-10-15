#!/bin/bash
# B66: -ss 扫描（710.2 附近 6 点）—— 找「两解码器输出有差的 seek 点」
#   段 4 实际 -ss = (S-前缀)/30，S=21325 → 710.23333；未修解时目标帧 21307
cd /d/work/MeowZanting/PauseMeow || exit 1
CAT=/d/work/MeowZanting/cat-ffmpeg/ffmpeg.exe
MUI=/d/ProgramData/ffmpeg_mui/build/ffmpeg.exe
V="测试集/通用-1.mp4"
OUT=开发工具/解码内耗时分析/run
VF_ACC='split[a][b];[a]format=yuv420p,scale=400:225:flags=area+accurate_rnd,format=gray[a1];[b]format=yuv420p,crop=360:150:1560:0,format=gray[b1];[b1]pad=400:150:0:0[b2];[a1][b2]vstack'

for t in 709.9 710.16667 710.2 710.23333 710.26667 710.3; do
  rm -f "$OUT/t_cat.raw" "$OUT/t_cg.raw"
  "$CAT" -y -hide_banner -loglevel error -nostdin -threads 16 -ss "$t" -i "$V" -frames:v 800 -vf "$VF_ACC" -f rawvideo -pix_fmt gray "$OUT/t_cat.raw"
  "$MUI" -y -hide_banner -loglevel error -nostdin -hwaccel cuda -hwaccel_output_format cuda -ss "$t" -i "$V" -frames:v 800 -vf canvasgrab -f rawvideo -pix_fmt gray "$OUT/t_cg.raw"
  if cmp -s "$OUT/t_cat.raw" "$OUT/t_cg.raw"; then
    echo "  -ss $t : ✓ 一致"
  else
    echo "  -ss $t : ✗ 有差异  $(cmp "$OUT/t_cat.raw" "$OUT/t_cg.raw" 2>&1 | sed 's/.*differ: //')"
  fi
done
