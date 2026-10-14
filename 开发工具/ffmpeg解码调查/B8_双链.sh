#!/bin/bash
# B8 双进程分离实验：a-only 进程 + b-only 进程（各自单链·不被拖）+ 4×CPU16
# 预期：双链 7875 帧 @980fps ≈ 8.0s（不拖）；CPU 20557/2556 ≈ 8.0s；总 ≈ 8.6s（-20%）
set -u
cd /d/work/MeowZanting/PauseMeow
FF=D:/work/MeowZanting/cat-ffmpeg/ffmpeg.exe
V="测试集/通用-1.mp4"
LOG="开发工具/ffmpeg解码调查/B8_双链_log.txt"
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

run_D() { # 双链：a-only 7875 帧 + b-only 7875 帧 + CPU 4 段各 5139 帧
  local t0=$(date +%s.%N)
  # a-only 链（单输入单链）
  $FF -hide_banner -nostdin -loglevel error -hwaccel cuda -hwaccel_output_format cuda -i "$V" -frames:v 7883 \
      -vf "scale_cuda=400:225:interp_algo=bilinear,hwdownload,format=nv12,format=gray" -f rawvideo -pix_fmt gray NUL &
  # b-only 链（画布+overlay）
  $FF -hide_banner -nostdin -loglevel error -f lavfi -i "color=black:s=360x150:r=30" -hwaccel cuda -hwaccel_output_format cuda -i "$V" -frames:v 7883 \
      -filter_complex "[0:v]format=nv12,hwupload_cuda[pad];[pad][1:v]overlay_cuda=x=-1560:y=0:shortest=1,hwdownload,format=nv12,format=gray[outv]" \
      -map "[outv]" -f rawvideo -pix_fmt gray NUL &
  # CPU 4 段
  for start in 7875 13014 18153 23292; do
    local ss=$(awk "BEGIN{printf \"%.6f\", $start/30}")
    local cnt=5147
    local left=$(( 28432 - start )); if [ "$left" -lt 5147 ]; then cnt=$(( left + 8 )); fi
    $FF -hide_banner -nostdin -loglevel error -skip_loop_filter all -threads 16 -ss "$ss" -i "$V" -frames:v "$cnt" -vf "$CUR" -f rawvideo -pix_fmt gray NUL &
  done
  wait
  say "D 双链(a+b分离+4×CPU16) | 墙钟 $(awk "BEGIN{printf \"%.2f\", $(date +%s.%N)-$t0}")s"
}

say "======== B8 双链 $(date '+%m-%d %H:%M:%S') ========"
run_A; sleep 8
run_D; sleep 8
run_A; sleep 8
run_D
say "======== 结束 $(date '+%H:%M:%S') ========"
