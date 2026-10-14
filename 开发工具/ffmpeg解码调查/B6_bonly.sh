#!/bin/bash
# B6 分离实验：b-only 链（画布上传+overlay+hwdownload）——单跑 + 混合被拖度
# 目的：确定「overlay 链路」是否被拖的罪魁
set -u
cd /d/work/MeowZanting/PauseMeow
FF=D:/work/MeowZanting/cat-ffmpeg/ffmpeg.exe
V="测试集/通用-1.mp4"
LOG="开发工具/ffmpeg解码调查/B6_bonly_log.txt"
CUR='split[a][b];[a]format=yuv420p,scale=400:225:flags=area,format=gray[a1];[b]format=yuv420p,crop=360:150:1560:0,format=gray[b1];[b1]pad=400:150:0:0[b2];[a1][b2]vstack'
say() { echo "$@" | tee -a "$LOG"; }

# 单跑：b-only 全片
say "======== B6 b-only $(date '+%m-%d %H:%M:%S') ========"
say "--- 单跑全片 ---"
t0=$(date +%s.%N)
$FF -hide_banner -nostdin -f lavfi -i "color=black:s=360x150:r=30" -hwaccel cuda -hwaccel_output_format cuda -i "$V" \
    -filter_complex "[0:v]format=nv12,hwupload_cuda[pad];[pad][1:v]overlay_cuda=x=-1560:y=0:shortest=1,hwdownload,format=nv12,format=gray[outv]" \
    -map "[outv]" -f rawvideo -pix_fmt gray NUL -benchmark 2> /tmp/b6_solo.err
say "b-only 单跑 | $(grep 'bench: utime' /tmp/b6_solo.err) | 墙钟 $(awk "BEGIN{printf \"%.1f\", $(date +%s.%N)-$t0}")s"
sleep 8

# 混合：b-only 段（用 27% 帧 7700）+ 4×CPU16
D=/tmp/b6diag
rm -rf "$D"; mkdir -p "$D"
t0=$(date +%s.%N)
$FF -hide_banner -nostdin -f lavfi -i "color=black:s=360x150:r=30" -hwaccel cuda -hwaccel_output_format cuda -i "$V" -frames:v 7708 \
    -filter_complex "[0:v]format=nv12,hwupload_cuda[pad];[pad][1:v]overlay_cuda=x=-1560:y=0:shortest=1,hwdownload,format=nv12,format=gray[outv]" \
    -map "[outv]" -f rawvideo -pix_fmt gray NUL -benchmark 2> "$D/bonly.err" &
for start in 7700 12883 18066 23249; do
  ss=$(awk "BEGIN{printf \"%.6f\", $start/30}")
  cnt=5191
  left=$(( 28432 - start )); if [ "$left" -lt 5191 ]; then cnt=$(( left + 8 )); fi
  $FF -hide_banner -nostdin -skip_loop_filter all -threads 16 -ss "$ss" -i "$V" -frames:v "$cnt" -vf "$CUR" -f rawvideo -pix_fmt gray NUL -benchmark 2> "$D/cpu_${start}.err" &
done
wait
say "混合总墙钟: $(awk "BEGIN{printf \"%.2f\", $(date +%s.%N)-$t0}")s"
for f in "$D"/*.err; do
  say "$(basename "$f"): $(grep 'bench: utime' "$f")"
done
say "======== 结束 $(date '+%H:%M:%S') ========"
