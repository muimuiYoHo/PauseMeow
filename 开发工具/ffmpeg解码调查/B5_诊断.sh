#!/bin/bash
# B5 诊断：瘦身混合逐段 benchmark —— 定位是 GPU 段还是 CPU 段被拖
set -u
cd /d/work/MeowZanting/PauseMeow
FF=D:/work/MeowZanting/cat-ffmpeg/ffmpeg.exe
V="测试集/通用-1.mp4"
FC='[0:v]format=nv12,hwupload_cuda[pad];[1:v]split[a][b];[a]scale_cuda=400:225:interp_algo=bilinear,hwdownload,format=nv12,format=gray[a1];[pad][b]overlay_cuda=x=-1560:y=0:shortest=1,hwdownload,format=nv12,format=gray[b1];[b1]pad=400:150:0:0[b2];[a1][b2]vstack[outv]'
CUR='split[a][b];[a]format=yuv420p,scale=400:225:flags=area,format=gray[a1];[b]format=yuv420p,crop=360:150:1560:0,format=gray[b1];[b1]pad=400:150:0:0[b2];[a1][b2]vstack'
D=/tmp/b5diag
rm -rf "$D"; mkdir -p "$D"

t0=$(date +%s.%N)
$FF -hide_banner -nostdin -f lavfi -i "color=black:s=360x150:r=30" -hwaccel cuda -hwaccel_output_format cuda -i "$V" -frames:v 7574 -filter_complex "$FC" -map "[outv]" -f rawvideo -pix_fmt gray NUL -benchmark 2> "$D/gpu_slim.err" &
for start in 7566 12783 18000 23217; do
  ss=$(awk "BEGIN{printf \"%.6f\", $start/30}")
  cnt=5225
  left=$(( 28432 - start )); if [ "$left" -lt 5225 ]; then cnt=$(( left + 8 )); fi
  $FF -hide_banner -nostdin -skip_loop_filter all -threads 16 -ss "$ss" -i "$V" -frames:v "$cnt" -vf "$CUR" -f rawvideo -pix_fmt gray NUL -benchmark 2> "$D/cpu_${start}.err" &
done
wait
t1=$(date +%s.%N)
echo "总墙钟: $(awk "BEGIN{printf \"%.2f\", $t1 - $t0}")s"
echo "=== 各段 rtime（GPU 段单跑基线 7566 帧@927fps ≈ 8.16s）==="
for f in "$D"/*.err; do
  echo -n "$(basename "$f"): "
  grep "bench: utime" "$f" || echo "(无 bench)"
done
