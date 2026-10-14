#!/bin/bash
# A 方向复验：段版超订（4×8 vs 8×8 vs 4×16）—— 3 轮交错 · 以当前系统状态为支点
# 等价手法（无需改码）：每段线程 = cthreads / seg
set -u
cd /d/work/MeowZanting/PauseMeow
EXE=./target/release/zanting-miao.exe
V="测试集/通用-1.mp4"
LOG="开发工具/ffmpeg解码调查/超订复验_log.txt"
say() { echo "$@" | tee -a "$LOG"; }

一点() {
  local 名=$1 T=$2 S=$3
  local 行
  行=$($EXE --bench "$V" --cthreads "$T" --seg "$S" 2>&1 | grep -E "段版合并链 用时|吞吐" | tr '\n' ' ' | sed 's/  */ /g')
  say "${名} | ${行}"
}

say "======== 超订复验 $(date '+%m-%d %H:%M:%S') ========"
for r in 1 2 3; do
  say "--- 轮 $r ---"
  一点 "4×8 " 32 4 ; sleep 6
  一点 "8×8 " 64 8 ; sleep 6
  一点 "4×16" 64 4 ; sleep 6
done
say "======== 结束 $(date '+%m-%d %H:%M:%S') ========"
