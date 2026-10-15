#!/bin/bash
# B59: 全片 framemd5 终极一致性 —— cat acc（C 语义） vs canvasgrab
#   混合架构的无缝性铁证：全片 28432 帧逐帧 md5 比对（跳过 PTS，只比 hash）
cd /d/work/MeowZanting/PauseMeow || exit 1
CAT=/d/work/MeowZanting/cat-ffmpeg/ffmpeg.exe
MUI=/d/ProgramData/ffmpeg_mui/build/ffmpeg.exe
V="测试集/通用-1.mp4"
OUT=开发工具/解码内耗时分析/run
VF_ACC='split[a][b];[a]format=yuv420p,scale=400:225:flags=area+accurate_rnd,format=gray[a1];[b]format=yuv420p,crop=360:150:1560:0,format=gray[b1];[b1]pad=400:150:0:0[b2];[a1][b2]vstack'

echo "== cat acc 全片 framemd5 =="
T0=$(date +%s.%N)
"$CAT" -hide_banner -loglevel error -nostdin -threads 32 -i "$V" -vf "$VF_ACC" -f framemd5 - > "$OUT/md5_cat_acc.txt" 2>&1
T1=$(date +%s.%N)
awk "BEGIN{printf \"  完成 %.1f s；行数 \" , $T1-$T0}"; wc -l < "$OUT/md5_cat_acc.txt"

echo "== canvasgrab 全片 framemd5 =="
T0=$(date +%s.%N)
"$MUI" -y -hide_banner -loglevel error -nostdin -hwaccel cuda -hwaccel_output_format cuda -i "$V" -vf canvasgrab -f framemd5 - > "$OUT/md5_cg.txt" 2>&1
T1=$(date +%s.%N)
awk "BEGIN{printf \"  完成 %.1f s；行数 \" , $T1-$T0}"; wc -l < "$OUT/md5_cg.txt"

echo "== 对比（只比 hash 列）=="
grep -v "^#" "$OUT/md5_cat_acc.txt" | awk '{print $NF}' > "$OUT/md5_cat_acc.h"
grep -v "^#" "$OUT/md5_cg.txt" | awk '{print $NF}' > "$OUT/md5_cg.h"
if cmp "$OUT/md5_cat_acc.h" "$OUT/md5_cg.h"; then
  echo "✓✓✓ 全片逐帧 md5 一致！！！（混合架构无缝性铁证）"
else
  echo "✗ 有差异："
  diff "$OUT/md5_cat_acc.h" "$OUT/md5_cg.h" | head -24
  echo "  差异行数: $(diff "$OUT/md5_cat_acc.h" "$OUT/md5_cg.h" | grep -c '^<')"
fi
