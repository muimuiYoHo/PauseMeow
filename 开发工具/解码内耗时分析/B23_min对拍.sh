#!/bin/bash
# B23: min 构建（13.6MB, ffmpeg 9.0.2）vs cat-ffmpeg（87.6MB, 7.1）
# ① 同段 300 帧（带 seek）逐字节对拍；② 预热 -version spawn 成本各 6 次
cd /d/work/MeowZanting/PauseMeow || exit 1
MIN=/d/ProgramData/ffmpeg_mui/build_min/ffmpeg.exe
CAT=/d/work/MeowZanting/cat-ffmpeg/ffmpeg.exe
OUT="开发工具/解码内耗时分析/run"
mkdir -p "$OUT"
VF='split[a][b];[a]format=yuv420p,scale=400:225:flags=area,format=gray[a1];[b]format=yuv420p,crop=360:150:1560:0,format=gray[b1];[b1]pad=400:150:0:0[b2];[a1][b2]vstack'

echo "== ① 300 帧对拍（段1 同 -ss）=="
"$CAT" -hide_banner -loglevel error -nostdin -skip_loop_filter all -threads 16 -ss 236.433333 -i "测试集/通用-1.mp4" -frames:v 300 -vf "$VF" -f rawvideo -pix_fmt gray "$OUT/cat300.raw"
"$MIN" -hide_banner -loglevel error -nostdin -skip_loop_filter all -threads 16 -ss 236.433333 -i "测试集/通用-1.mp4" -frames:v 300 -vf "$VF" -f rawvideo -pix_fmt gray "$OUT/min300.raw"
ls -la "$OUT"/cat300.raw "$OUT"/min300.raw
if cmp "$OUT/cat300.raw" "$OUT/min300.raw"; then
  echo "✓ 300 帧逐字节一致"
else
  echo "✗ 有差异（上面 cmp 给了第一个差异位置）"
fi

echo "== ② 预热 -version spawn 成本（各 6 次，bash 口径）=="
for tag in cat min; do
  if [ "$tag" = cat ]; then BIN=$CAT; else BIN=$MIN; fi
  for i in 1 2 3 4 5 6; do
    t0=$(date +%s.%N)
    "$BIN" -hide_banner -version > /dev/null 2>&1
    t1=$(date +%s.%N)
    awk "BEGIN{printf \"  %s -version %.3f s\n\", \"$tag\", $t1-$t0}"
  done
done
