#!/bin/bash
# B5 决胜实验：瘦身全功能 GPU 段（双小下载 216KB/帧）+ 4×CPU16 混合
# 预期：GPU 段 7566 帧 @927fps ≈ 8.16s；CPU 段各 5217 帧 ≈ 8.16s；总 ≈ 8.7s（vs 现状 10.97s = -21%）
set -u
cd /d/work/MeowZanting/PauseMeow
FF=D:/work/MeowZanting/cat-ffmpeg/ffmpeg.exe
V="测试集/通用-1.mp4"
LOG="开发工具/ffmpeg解码调查/B5_瘦身混合_log.txt"
FC='[0:v]format=nv12,hwupload_cuda[pad];[1:v]split[a][b];[a]scale_cuda=400:225:interp_algo=bilinear,hwdownload,format=nv12,format=gray[a1];[pad][b]overlay_cuda=x=-1560:y=0:shortest=1,hwdownload,format=nv12,format=gray[b1];[b1]pad=400:150:0:0[b2];[a1][b2]vstack[outv]'
CUR='split[a][b];[a]format=yuv420p,scale=400:225:flags=area,format=gray[a1];[b]format=yuv420p,crop=360:150:1560:0,format=gray[b1];[b1]pad=400:150:0:0[b2];[a1][b2]vstack'
say() { echo "$@" | tee -a "$LOG"; }

run_A() { # 现状 4×16 全 CPU 全片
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

run_S() { # 瘦身 GPU 段 7566 帧 + CPU 4 段各 5217 帧
  local t0=$(date +%s.%N)
  $FF -hide_banner -nostdin -loglevel error -f lavfi -i "color=black:s=360x150:r=30" -hwaccel cuda -hwaccel_output_format cuda -i "$V" -frames:v 7574 -filter_complex "$FC" -map "[outv]" -f rawvideo -pix_fmt gray NUL &
  for start in 7566 12783 18000 23217; do
    local ss=$(awk "BEGIN{printf \"%.6f\", $start/30}")
    local cnt=5225
    local left=$(( 28432 - start )); if [ "$left" -lt 5225 ]; then cnt=$(( left + 8 )); fi
    $FF -hide_banner -nostdin -loglevel error -skip_loop_filter all -threads 16 -ss "$ss" -i "$V" -frames:v "$cnt" -vf "$CUR" -f rawvideo -pix_fmt gray NUL &
  done
  wait
  say "S 瘦身混合(GPU段+4×CPU16) | 墙钟 $(awk "BEGIN{printf \"%.2f\", $(date +%s.%N)-$t0}")s"
}

say "======== B5 瘦身混合决胜 $(date '+%m-%d %H:%M:%S') ========"
run_A; sleep 8
run_S; sleep 8
run_A; sleep 8
run_S
say "======== 结束 $(date '+%H:%M:%S') ========"
