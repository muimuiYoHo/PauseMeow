#!/bin/bash
# B3 GPU 混合仿真（2026-10-14）：全 GPU 链段（7762 帧）+ CPU 4×16 段（各 5168 帧）
# 预期：GPU 7762/959 = 8.1s · CPU 20670/2556 = 8.09s —— 平衡点 ~8.1s（vs 现状 10.97s）
set -u
cd /d/work/MeowZanting/PauseMeow
FF=D:/work/MeowZanting/cat-ffmpeg/ffmpeg.exe
V="测试集/通用-1.mp4"
LOG="开发工具/ffmpeg解码调查/B3_GPU混合_log.txt"
CUR='split[a][b];[a]format=yuv420p,scale=400:225:flags=area,format=gray[a1];[b]format=yuv420p,crop=360:150:1560:0,format=gray[b1];[b1]pad=400:150:0:0[b2];[a1][b2]vstack'
CUR_GPU='split[a][b];[a]scale_cuda=400:225:interp_algo=bilinear,hwdownload,format=nv12,format=gray[a1];[b]hwdownload,format=nv12,crop=360:150:1560:0,format=gray[b1];[b1]pad=400:150:0:0[b2];[a1][b2]vstack'
say() { echo "$@" | tee -a "$LOG"; }

run_A() { # 现状 4×16 全 CPU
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

run_G() { # GPU 段 7762 帧 + CPU 4 段各 5168 帧
  local t0=$(date +%s.%N)
  $FF -hide_banner -nostdin -loglevel error -hwaccel cuda -hwaccel_output_format cuda -i "$V" -frames:v 7770 -vf "$CUR_GPU" -f rawvideo -pix_fmt gray NUL &
  for start in 7762 12930 18098 23266; do
    local ss=$(awk "BEGIN{printf \"%.6f\", $start/30}")
    local cnt=5176
    local left=$(( 28432 - start )); if [ "$left" -lt 5176 ]; then cnt=$(( left + 8 )); fi
    $FF -hide_banner -nostdin -loglevel error -skip_loop_filter all -threads 16 -ss "$ss" -i "$V" -frames:v "$cnt" -vf "$CUR" -f rawvideo -pix_fmt gray NUL &
  done
  wait
  say "G GPU混合(GPU段+4×CPU16) | 墙钟 $(awk "BEGIN{printf \"%.2f\", $(date +%s.%N)-$t0}")s"
}

say "======== B3 GPU 混合 $(date '+%m-%d %H:%M:%S') ========"
run_A; sleep 8
run_G; sleep 8
run_A; sleep 8
run_G
say "======== 结束 $(date '+%H:%M:%S') ========"
