#!/bin/bash
# 混合诊断 v3：NVDEC 段 + 4×CPU8 段并行，各自 stderr 落盘对比单跑基线
set -u
cd /d/work/MeowZanting/PauseMeow
FF=D:/work/MeowZanting/cat-ffmpeg/ffmpeg.exe
V="测试集/通用-1.mp4"
CUR='split[a][b];[a]format=yuv420p,scale=400:225:flags=area,format=gray[a1];[b]format=yuv420p,crop=360:150:1560:0,format=gray[b1];[b1]pad=400:150:0:0[b2];[a1][b2]vstack'
D=/tmp/diag3
rm -rf "$D"; mkdir -p "$D"

t0=$(date +%s.%N)
$FF -hide_banner -nostdin -hwaccel cuda -i "$V" -frames:v 8288 -vf "$CUR" -f rawvideo -pix_fmt gray NUL -benchmark 2> "$D/nvdec.err" &
for start in 8280 13318 18356 23394; do
  ss=$(awk "BEGIN{printf \"%.6f\", $start/30}")
  cnt=5046
  left=$(( 28432 - start )); if [ "$left" -lt 5046 ]; then cnt=$(( left + 8 )); fi
  $FF -hide_banner -nostdin -skip_loop_filter all -threads 8 -ss "$ss" -i "$V" -frames:v "$cnt" -vf "$CUR" -f rawvideo -pix_fmt gray NUL -benchmark 2> "$D/cpu_${start}.err" &
done
wait
t1=$(date +%s.%N)
echo "总墙钟: $(awk "BEGIN{printf \"%.2f\", $t1 - $t0}")s"
echo "=== 各段 rtime ==="
for f in "$D"/*.err; do
  echo -n "$(basename "$f"): "
  grep "bench: utime" "$f" || echo "(无 bench)"
done
