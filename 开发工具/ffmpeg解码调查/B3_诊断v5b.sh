#!/bin/bash
# B3 诊断 v5b：GPU 段 + 4×CPU12（降并发缓解竞争）—— 看 GPU 段恢复程度
set -u
cd /d/work/MeowZanting/PauseMeow
FF=D:/work/MeowZanting/cat-ffmpeg/ffmpeg.exe
V="测试集/通用-1.mp4"
CUR='split[a][b];[a]format=yuv420p,scale=400:225:flags=area,format=gray[a1];[b]format=yuv420p,crop=360:150:1560:0,format=gray[b1];[b1]pad=400:150:0:0[b2];[a1][b2]vstack'
CUR_GPU='split[a][b];[a]scale_cuda=400:225:interp_algo=bilinear,hwdownload,format=nv12,format=gray[a1];[b]hwdownload,format=nv12,crop=360:150:1560:0,format=gray[b1];[b1]pad=400:150:0:0[b2];[a1][b2]vstack'
D=/tmp/b3diag5b
rm -rf "$D"; mkdir -p "$D"

t0=$(date +%s.%N)
$FF -hide_banner -nostdin -hwaccel cuda -hwaccel_output_format cuda -i "$V" -frames:v 7116 -vf "$CUR_GPU" -f rawvideo -pix_fmt gray NUL -benchmark 2> "$D/gpu.err" &
for start in 7108 12439 17770 23101; do
  ss=$(awk "BEGIN{printf \"%.6f\", $start/30}")
  cnt=5339
  left=$(( 28432 - start )); if [ "$left" -lt 5339 ]; then cnt=$(( left + 8 )); fi
  $FF -hide_banner -nostdin -skip_loop_filter all -threads 12 -ss "$ss" -i "$V" -frames:v "$cnt" -vf "$CUR" -f rawvideo -pix_fmt gray NUL -benchmark 2> "$D/cpu_${start}.err" &
done
wait
t1=$(date +%s.%N)
echo "总墙钟: $(awk "BEGIN{printf \"%.2f\", $t1 - $t0}")s"
echo "=== 各段 rtime（GPU 单跑基线 7.4s=7108@959fps）==="
for f in "$D"/*.err; do
  echo -n "$(basename "$f"): "
  grep "bench: utime" "$f" || echo "(无 bench)"
done
