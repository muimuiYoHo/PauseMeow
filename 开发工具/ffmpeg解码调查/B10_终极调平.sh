#!/bin/bash
# B9 终极构图混合测试：单画布单下载链（7875 帧·27%）+ 4×CPU16（各 5139 帧）
# 若不拖：GPU 段 ~8.1s、CPU ~8.0s → 总 ~8.6s（-21%）；若拖：GPU 段 >9s
set -u
cd /d/work/MeowZanting/PauseMeow
FF=D:/work/MeowZanting/cat-ffmpeg/ffmpeg.exe
V="测试集/通用-1.mp4"
LOG="开发工具/ffmpeg解码调查/B10_终极调平_log.txt"
FC='[0:v]format=nv12,hwupload_cuda[pad];[1:v]split[a][b];[a]scale_cuda=400:225:interp_algo=bilinear[asc];[pad][asc]overlay_cuda=x=0:y=0[p1];[p1][b]overlay_cuda=x=-1560:y=225:shortest=1,hwdownload,format=nv12,format=gray[outv]'
CUR='split[a][b];[a]format=yuv420p,scale=400:225:flags=area,format=gray[a1];[b]format=yuv420p,crop=360:150:1560:0,format=gray[b1];[b1]pad=400:150:0:0[b2];[a1][b2]vstack'
D=/tmp/b9diag
rm -rf "$D"; mkdir -p "$D"
say() { echo "$@" | tee -a "$LOG"; }

run_A() {
  local t0=$(date +%s.%N)
  for i in 0 1 2 3; do
    local start=$(( i * 7108 )); local ss=$(awk "BEGIN{printf \"%.6f\", $start/30}")
    if [ "$i" = "0" ]; then
      $FF -hide_banner -nostdin -loglevel error -skip_loop_filter all -threads 16 -i "$V" -frames:v 7116 -vf "$CUR" -f rawvideo -pix_fmt gray NUL &
    else
      $FF -hide_banner -nostdin -loglevel error -skip_loop_filter all -threads 16 -ss "$ss" -i "$V" -frames:v 7116 -vf "$CUR" -f rawvideo -pix_fmt gray NUL &
    fi
  done
  wait
  say "A 现状(4×CPU16) | 墙钟 $(awk "BEGIN{printf \"%.2f\", $(date +%s.%N)-$t0}")s"
}

run_U() { # 终极构图 7875 帧 + 4×CPU16 各 5139 帧
  local t0=$(date +%s.%N)
  $FF -hide_banner -nostdin -f lavfi -i "color=black:s=400x375:r=30" -hwaccel cuda -hwaccel_output_format cuda -i "$V" -frames:v 6978 \
      -filter_complex "$FC" -map "[outv]" -f rawvideo -pix_fmt gray NUL -benchmark 2> "$D/gpu.err" &
  for start in 6970 12335 17700 23065; do
    local ss=$(awk "BEGIN{printf \"%.6f\", $start/30}")
    local cnt=5373
    local left=$(( 28432 - start )); if [ "$left" -lt 5147 ]; then cnt=$(( left + 8 )); fi
    $FF -hide_banner -nostdin -skip_loop_filter all -threads 16 -ss "$ss" -i "$V" -frames:v "$cnt" -vf "$CUR" -f rawvideo -pix_fmt gray NUL -benchmark 2> "$D/cpu_${start}.err" &
  done
  wait
  say "U 终极混合 | 墙钟 $(awk "BEGIN{printf \"%.2f\", $(date +%s.%N)-$t0}")s"
  say "  GPU段: $(grep 'bench: utime' "$D/gpu.err" || echo 无)"
  for f in "$D"/cpu_*.err; do say "  $(basename "$f"): $(grep 'bench: utime' "$f")"; done
}

say "======== B10 终极调平 $(date '+%m-%d %H:%M:%S') ========"
run_A; sleep 8
run_U; sleep 8
run_A; sleep 8
run_U
say "======== 结束 $(date '+%H:%M:%S') ========"
