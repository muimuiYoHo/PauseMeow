#!/bin/bash
# B87b：并行反证二测 —— 线程双端限定 + 热漂对照
set -u
cd /d/work/MeowZanting/PauseMeow || exit 1
CAT=/d/work/MeowZanting/cat-ffmpeg/ffmpeg.exe
V="测试集/通用-1.mp4"; W=/d/ffcmp; SS=300; T=120
BASE=(-b:v 4118k -maxrate 8236k -bufsize 16472k)

echo "== ① 对照：120s medium32（B87 为 17.11s，检查热漂）=="
T0=$(date +%s.%N)
"$CAT" -y -hide_banner -loglevel error -nostdin -ss $SS -i "$V" -t $T -an -c:v libx264 -preset medium "${BASE[@]}" -threads 32 "$W/b87b_ctrl.mp4"
T1=$(date +%s.%N)
awk "BEGIN{printf \"  medium32: %.2f s\n\", $T1-$T0}"

echo "== ② 2×60s @ 16T 双端（解码+编码都限 16）=="
T0=$(date +%s.%N)
for i in 0 1; do
  ( "$CAT" -y -hide_banner -loglevel error -nostdin -ss $((SS + i * 60)) -threads 16 -i "$V" -t 60 -an -c:v libx264 -preset medium "${BASE[@]}" -threads 16 "$W/b87b_q$i.mp4" ) &
done
wait
T1=$(date +%s.%N)
awk "BEGIN{printf \"  2×60s@16T双端: %.2f s\n\", $T1-$T0}"

echo "== ③ 4×30s @ 8T 双端（解码+编码都限 8）=="
T0=$(date +%s.%N)
for i in 0 1 2 3; do
  ( "$CAT" -y -hide_banner -loglevel error -nostdin -ss $((SS + i * 30)) -threads 8 -i "$V" -t 30 -an -c:v libx264 -preset medium "${BASE[@]}" -threads 8 "$W/b87b_p$i.mp4" ) &
done
wait
T1=$(date +%s.%N)
awk "BEGIN{printf \"  4×30s@8T双端: %.2f s\n\", $T1-$T0}"
