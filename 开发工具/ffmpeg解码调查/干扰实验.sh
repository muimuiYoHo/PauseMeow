#!/bin/bash
# 干扰实验：裸解码 N=8 对「纯 CPU 压力」vs「内存带宽压力」的敏感度
# 基线 → burn（8线程CPU）→ copy（8线程带宽）→ 基线复测
set -u
cd /d/work/MeowZanting/PauseMeow
FF=D:/work/MeowZanting/cat-ffmpeg/ffmpeg.exe
PY=D:/ProgramData/py3.12.10/python.exe
V="测试集/通用-1.mp4"
LOG="开发工具/ffmpeg解码调查/干扰_log.txt"
say() { echo "$@" | tee -a "$LOG"; }

deco() {
  $FF -hide_banner -nostdin -skip_loop_filter all -threads 8 -i "$V" \
      -f null - -benchmark 2>&1 | grep "bench: utime"
}

say "======== 干扰实验 $(date '+%H:%M:%S') ========"
say "基线1 | $(deco)"; sleep 6
say "-- burn（8线程CPU 满负荷）--"
$PY 开发工具/ffmpeg解码调查/干扰.py burn 45 &
sleep 2
say "burn  | $(deco)"
wait; sleep 6
say "-- copy（8线程 64MB 拷贝打带宽）--"
$PY 开发工具/ffmpeg解码调查/干扰.py copy 45 &
sleep 2
say "copy  | $(deco)"
wait; sleep 6
say "基线2 | $(deco)"
say "======== 结束 $(date '+%H:%M:%S') ========"
