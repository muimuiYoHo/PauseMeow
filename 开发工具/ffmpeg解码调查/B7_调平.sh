#!/bin/bash
# B7 调平实验：GPU 段（6250 帧·22%）+ CPU 4×16（各 5546 帧）——按「被拖后速度」重新调平
# 预期：GPU 6250/721 ≈ 8.67s；CPU 22182/2556 ≈ 8.68s；总 ≈ 9.2s（vs 现状 10.71 = -14%）
set -u
cd /d/work/MeowZanting/PauseMeow
FF=D:/work/MeowZanting/cat-ffmpeg/ffmpeg.exe
V="测试集/通用-1.mp4"
LOG="开发工具/ffmpeg解码调查/B7_调平_log.txt"
FC='[0:v]format=nv12,hwupload_cuda[pad];[1:v]split[a][b];[a]scale_cuda=400:225:interp_algo=bilinear,hwdownload,format=nv12,format=gray[a1];[pad][b]overlay_cuda=x=-1560:y=0:shortest=1,hwdownload,format=nv12,format=gray[b1];[b1]pad=400:150:0:0[b2];[a1][b2]vstack[outv]'
CUR='split[a][b];[a]format=yuv420p,scale=400:225:flags=area,format=gray[a1];[b]format=yuv420p,crop=360:150:1560:0,format=gray[b1];[b1]pad=400:150:0:0[b2];[a1][b2]vstack'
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

run_G() { # GPU 段 5300 帧 + CPU 4 段各 5783 帧
  local t0=$(date +%s.%N)
  $FF -hide_banner -nostdin -loglevel error -f lavfi -i "color=black:s=360x150:r=30" -hwaccel cuda -hwaccel_output_format cuda -i "$V" -frames:v 5308 -filter_complex "$FC" -map "[outv]" -f rawvideo -pix_fmt gray NUL &
  for start in 5300 11083 16866 22649; do
    local ss=$(awk "BEGIN{printf \"%.6f\", $start/30}")
    local cnt=5791
    local left=$(( 28432 - start )); if [ "$left" -lt 5791 ]; then cnt=$(( left + 8 )); fi
    $FF -hide_banner -nostdin -loglevel error -skip_loop_filter all -threads 16 -ss "$ss" -i "$V" -frames:v "$cnt" -vf "$CUR" -f rawvideo -pix_fmt gray NUL &
  done
  wait
  say "G 调平混合(GPU5300+4×CPU16) | 墙钟 $(awk "BEGIN{printf \"%.2f\", $(date +%s.%N)-$t0}")s"
}

say "======== B7 调平 $(date '+%m-%d %H:%M:%S') ========"
run_A; sleep 8
run_G; sleep 8
run_A; sleep 8
run_G
say "======== 结束 $(date '+%H:%M:%S') ========"
