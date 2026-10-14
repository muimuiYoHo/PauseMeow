#!/bin/bash
# B 混合通道仿真：现状（4×16 全 CPU）vs 混合（NVDEC 段 + 4×16 CPU 段）
# 帧分配按速度比：NVDEC ~7350 帧（26%）/ CPU 4 段各 5270 帧
# 各段用各自的生产真实配置（CPU 带 skip_lf；NVDEC 不能带）
set -u
cd /d/work/MeowZanting/PauseMeow
FF=D:/work/MeowZanting/cat-ffmpeg/ffmpeg.exe
V="测试集/通用-1.mp4"
LOG="开发工具/ffmpeg解码调查/B_混合仿真_log.txt"
CUR='split[a][b];[a]format=yuv420p,scale=400:225:flags=area,format=gray[a1];[b]format=yuv420p,crop=360:150:1560:0,format=gray[b1];[b1]pad=400:150:0:0[b2];[a1][b2]vstack'
say() { echo "$@" | tee -a "$LOG"; }

# A = 现状：4 段全 CPU（每段 16 线程，全片均分）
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
  local t1=$(date +%s.%N)
  say "A 现状(4×CPU16) | 墙钟 $(awk "BEGIN{printf \"%.2f\", $t1-$t0}")s"
}

# B = 混合：NVDEC 7350 帧 + CPU 4 段各 5270 帧（+8 余量）
run_B() {
  local t0=$(date +%s.%N)
  $FF -hide_banner -nostdin -loglevel error -hwaccel cuda -i "$V" -frames:v 7358 -vf "$CUR" -f rawvideo -pix_fmt gray NUL &
  local segs="7350 12620 17890 23160"
  for start in $segs; do
    local cnt=5278; local ss=$(awk "BEGIN{printf \"%.6f\", $start/30}")
    local left=$(( 28432 - start ))
    if [ "$left" -lt 5278 ]; then cnt=$(( left + 8 )); fi
    $FF -hide_banner -nostdin -loglevel error -skip_loop_filter all -threads 16 -ss "$ss" -i "$V" -frames:v "$cnt" -vf "$CUR" -f rawvideo -pix_fmt gray NUL &
  done
  wait
  local t1=$(date +%s.%N)
  say "B 混合(NVDEC+4×CPU16) | 墙钟 $(awk "BEGIN{printf \"%.2f\", $t1-$t0}")s"
}

say "======== B 混合仿真 $(date '+%m-%d %H:%M:%S') ========"
run_A; sleep 8
run_B; sleep 8
run_A; sleep 8
run_B
say "======== 结束 $(date '+%H:%M:%S') ========"
