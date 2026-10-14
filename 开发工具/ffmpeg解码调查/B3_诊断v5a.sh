#!/bin/bash
# B3 诊断 v5a：GPU 段高优先级 + CPU 段正常优先级 —— 看 GPU 段是否恢复
set -u
cd /d/work/MeowZanting/PauseMeow
FF=D:/work/MeowZanting/cat-ffmpeg/ffmpeg.exe
V="测试集/通用-1.mp4"
CUR='split[a][b];[a]format=yuv420p,scale=400:225:flags=area,format=gray[a1];[b]format=yuv420p,crop=360:150:1560:0,format=gray[b1];[b1]pad=400:150:0:0[b2];[a1][b2]vstack'
CUR_GPU='split[a][b];[a]scale_cuda=400:225:interp_algo=bilinear,hwdownload,format=nv12,format=gray[a1];[b]hwdownload,format=nv12,crop=360:150:1560:0,format=gray[b1];[b1]pad=400:150:0:0[b2];[a1][b2]vstack'
D=/tmp/b3diag5
rm -rf "$D"; mkdir -p "$D"

t0=$(date +%s.%N)
$FF -hide_banner -nostdin -hwaccel cuda -hwaccel_output_format cuda -i "$V" -frames:v 7770 -vf "$CUR_GPU" -f rawvideo -pix_fmt gray NUL -benchmark 2> "$D/gpu.err" &
sleep 2
# 此刻唯一的 ffmpeg = GPU 段 → 提升优先级
powershell -NoProfile -Command "(Get-Process ffmpeg -ErrorAction SilentlyContinue).PriorityClass = 'High'" >/dev/null 2>&1
echo "（GPU 段优先级已设置为 High）"
for start in 7762 12930 18098 23266; do
  ss=$(awk "BEGIN{printf \"%.6f\", $start/30}")
  cnt=5176
  left=$(( 28432 - start )); if [ "$left" -lt 5176 ]; then cnt=$(( left + 8 )); fi
  $FF -hide_banner -nostdin -skip_loop_filter all -threads 16 -ss "$ss" -i "$V" -frames:v "$cnt" -vf "$CUR" -f rawvideo -pix_fmt gray NUL -benchmark 2> "$D/cpu_${start}.err" &
done
wait
t1=$(date +%s.%N)
echo "总墙钟: $(awk "BEGIN{printf \"%.2f\", $t1 - $t0}")s"
echo "=== 各段 rtime（对照：v4 无优先级时 GPU 段 = 12.47s）==="
for f in "$D"/*.err; do
  echo -n "$(basename "$f"): "
  grep "bench: utime" "$f" || echo "(无 bench)"
done
