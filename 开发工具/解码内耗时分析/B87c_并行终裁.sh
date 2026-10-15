#!/bin/bash
# B87c：并行的最终裁决 —— 交错 A/B ×2（串行 medium32 vs 4路×8T 并行）
set -u
cd /d/work/MeowZanting/PauseMeow || exit 1
CAT=/d/work/MeowZanting/cat-ffmpeg/ffmpeg.exe
V="测试集/通用-1.mp4"; W=/d/ffcmp; SS=300; T=120
BASE=(-b:v 4118k -maxrate 8236k -bufsize 16472k)

serial() {
  local t0=$(date +%s.%N)
  "$CAT" -y -hide_banner -loglevel error -nostdin -ss $SS -i "$V" -t $T -an -c:v libx264 -preset medium "${BASE[@]}" -threads 32 "$W/b87c_s$1.mp4"
  local t1=$(date +%s.%N)
  awk "BEGIN{printf \"  串行 medium32 : %.2f s\n\", $t1-$t0}"
}
par4() {
  local t0=$(date +%s.%N)
  for i in 0 1 2 3; do
    ( "$CAT" -y -hide_banner -loglevel error -nostdin -ss $((SS + i * 30)) -threads 8 -i "$V" -t 30 -an -c:v libx264 -preset medium "${BASE[@]}" -threads 8 "$W/b87c_p$1_$i.mp4" ) &
  done
  wait
  local t1=$(date +%s.%N)
  awk "BEGIN{printf \"  4路×8T 并行 : %.2f s\n\", $t1-$t0}"
}

for r in 1 2; do
  echo "== 轮 $r =="
  serial $r
  par4 $r
  sleep 2
done
echo "（4 条产物完整性：）"
ls -la $W/b87c_p1_*.mp4 $W/b87c_p2_*.mp4 2>/dev/null | awk '{print "  ", $5, $9}'
