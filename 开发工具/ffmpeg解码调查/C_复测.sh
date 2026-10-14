#!/bin/bash
# C 复测：filter_threads 默认 vs 4/8/16 交错三轮（-f null · N=32 · 全片）
set -u
cd /d/work/MeowZanting/PauseMeow
FF=D:/work/MeowZanting/cat-ffmpeg/ffmpeg.exe
V="测试集/通用-1.mp4"
LOG="开发工具/ffmpeg解码调查/C_复测_log.txt"
CUR='split[a][b];[a]format=yuv420p,scale=400:225:flags=area,format=gray[a1];[b]format=yuv420p,crop=360:150:1560:0,format=gray[b1];[b1]pad=400:150:0:0[b2];[a1][b2]vstack'
say() { echo "$@" | tee -a "$LOG"; }

run() { # $1=tag 其余=附加选项
  local tag=$1; shift
  local bench
  bench=$($FF -hide_banner -nostdin -skip_loop_filter all -threads 32 "$@" -i "$V" -vf "$CUR" -f null - -benchmark 2>&1 | grep "bench: utime")
  say "${tag} | ${bench}"
}

say "======== C 复测 $(date '+%m-%d %H:%M:%S') ========"
say "--- 轮 1 ---"
run "默认(auto)"          ; sleep 6
run "ft=8     " -filter_threads 8; sleep 6
say "--- 轮 2 ---"
run "默认(auto)"          ; sleep 6
run "ft=8     " -filter_threads 8; sleep 6
run "ft=4     " -filter_threads 4; sleep 6
say "--- 轮 3 ---"
run "默认(auto)"          ; sleep 6
run "ft=8     " -filter_threads 8; sleep 6
run "ft=16    " -filter_threads 16; sleep 6
say "======== 结束 $(date '+%H:%M:%S') ========"
