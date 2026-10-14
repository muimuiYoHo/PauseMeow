#!/bin/bash
# B2 混合变体：4×8 CPU（每段 8 线程）+ NVDEC 段（按速度比分配 8280 帧）
# 理论：CPU 4×8 = 2349 fps · NVDEC = 965 fps → 8280/965 ≈ 8.6s ≈ (28432-8280)/(2349) …对表
# 对照 A：4×16 全 CPU（现状）
set -u
cd /d/work/MeowZanting/PauseMeow
FF=D:/work/MeowZanting/cat-ffmpeg/ffmpeg.exe
V="测试集/通用-1.mp4"
LOG="开发工具/ffmpeg解码调查/B2_混合变体_log.txt"
CUR='split[a][b];[a]format=yuv420p,scale=400:225:flags=area,format=gray[a1];[b]format=yuv420p,crop=360:150:1560:0,format=gray[b1];[b1]pad=400:150:0:0[b2];[a1][b2]vstack'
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
  say "A 现状(4×CPU16) | 墙钟 $(awk "BEGIN{printf \"%.2f\", $(date +%s.%N) - $t0}")s"
}

run_B2() { # NVDEC 8280 帧 + CPU 4×8（每段 5038 帧）
  local t0=$(date +%s.%N)
  $FF -hide_banner -nostdin -loglevel error -hwaccel cuda -i "$V" -frames:v 8288 -vf "$CUR" -f rawvideo -pix_fmt gray NUL &
  for start in 8280 13318 18356 23394; do
    local ss=$(awk "BEGIN{printf \"%.6f\", $start/30}")
    local cnt=5046
    local left=$(( 28432 - start )); if [ "$left" -lt 5046 ]; then cnt=$(( left + 8 )); fi
    $FF -hide_banner -nostdin -loglevel error -skip_loop_filter all -threads 8 -ss "$ss" -i "$V" -frames:v "$cnt" -vf "$CUR" -f rawvideo -pix_fmt gray NUL &
  done
  wait
  say "B2 混合(4×CPU8+NVDEC) | 墙钟 $(awk "BEGIN{printf \"%.2f\", $(date +%s.%N) - $t0}")s"
}

say "======== B2 混合变体 $(date '+%m-%d %H:%M:%S') ========"
run_A; sleep 8
run_B2; sleep 8
run_A; sleep 8
run_B2
say "======== 结束 $(date '+%H:%M:%S') ========"
