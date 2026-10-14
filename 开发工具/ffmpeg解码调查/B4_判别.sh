#!/bin/bash
# B4 判别实验：瘦身版 GPU 段（仅 a 路 · 135KB/帧下载）+ 4×CPU16
# 若瘦身版在混合中不被拖（预期 8.05s@978fps）→「下载量」是互斥罪魁 → 改造 ffmpeg 有救
# 若仍被拖 50%+ → CUDA/NVDEC 路径整体互斥（与下载量无关）
set -u
cd /d/work/MeowZanting/PauseMeow
FF=D:/work/MeowZanting/cat-ffmpeg/ffmpeg.exe
V="测试集/通用-1.mp4"
CUR='split[a][b];[a]format=yuv420p,scale=400:225:flags=area,format=gray[a1];[b]format=yuv420p,crop=360:150:1560:0,format=gray[b1];[b1]pad=400:150:0:0[b2];[a1][b2]vstack'
D=/tmp/b4diag
rm -rf "$D"; mkdir -p "$D"

t0=$(date +%s.%N)
$FF -hide_banner -nostdin -hwaccel cuda -hwaccel_output_format cuda -i "$V" -frames:v 7883 \
    -vf "scale_cuda=400:225:interp_algo=bilinear,hwdownload,format=nv12,format=gray" \
    -f rawvideo -pix_fmt gray NUL -benchmark 2> "$D/gpu_slim.err" &
for start in 7875 13014 18153 23292; do
  ss=$(awk "BEGIN{printf \"%.6f\", $start/30}")
  cnt=5147
  left=$(( 28432 - start )); if [ "$left" -lt 5147 ]; then cnt=$(( left + 8 )); fi
  $FF -hide_banner -nostdin -skip_loop_filter all -threads 16 -ss "$ss" -i "$V" -frames:v "$cnt" \
      -vf "$CUR" -f rawvideo -pix_fmt gray NUL -benchmark 2> "$D/cpu_${start}.err" &
done
wait
t1=$(date +%s.%N)
echo "总墙钟: $(awk "BEGIN{printf \"%.2f\", $t1 - $t0}")s"
echo "=== 各段 rtime（瘦身 GPU 段单跑基线：7883 帧 @978fps ≈ 8.06s）==="
for f in "$D"/*.err; do
  echo -n "$(basename "$f"): "
  grep "bench: utime" "$f" || echo "(无 bench)"
done
