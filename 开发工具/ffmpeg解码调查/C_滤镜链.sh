#!/bin/bash
# C 验证：滤镜链成本逐级分解 + filter_threads 扫描（全 -f null · N=32 · 全片）
# 目的：找出合并链滤镜部分的真实成本大头，判断有无剪枝/调参空间
set -u
cd /d/work/MeowZanting/PauseMeow
FF=D:/work/MeowZanting/cat-ffmpeg/ffmpeg.exe
V="测试集/通用-1.mp4"
LOG="开发工具/ffmpeg解码调查/C_滤镜链_log.txt"
say() { echo "$@" | tee -a "$LOG"; }

run() { # $1=tag $2=vf（空=无滤镜）其余=附加全局选项（如 -filter_threads 8）
  local tag=$1 vf=$2; shift 2
  local bench
  if [ -z "$vf" ]; then
    bench=$($FF -hide_banner -nostdin -skip_loop_filter all -threads 32 "$@" -i "$V" -f null - -benchmark 2>&1 | grep "bench: utime")
  else
    bench=$($FF -hide_banner -nostdin -skip_loop_filter all -threads 32 "$@" -i "$V" -vf "$vf" -f null - -benchmark 2>&1 | grep "bench: utime")
  fi
  say "${tag} | ${bench}"
}

L1='format=yuv420p,scale=400:225:flags=area'
L2='format=yuv420p,scale=400:225:flags=area,format=gray'
L3='format=yuv420p,crop=360:150:1560:0,format=gray,pad=400:150:0:0'
CUR='split[a][b];[a]format=yuv420p,scale=400:225:flags=area,format=gray[a1];[b]format=yuv420p,crop=360:150:1560:0,format=gray[b1];[b1]pad=400:150:0:0[b2];[a1][b2]vstack'

say "======== C 滤镜链 $(date '+%m-%d %H:%M:%S') ========"
say "--- 环节分解（N=32 · -f null · 全片 28432 帧）---"
run "L0 裸解码     " ""; sleep 6
run "L1 scale      " "$L1"; sleep 6
run "L2 scale+gray " "$L2"; sleep 6
run "L3 HUD 路     " "$L3"; sleep 6
run "L4 全链       " "$CUR"; sleep 6
say "--- filter_threads 扫描（L4 全链）---"
run "L4 ft=1       " "$CUR" -filter_threads 1; sleep 6
run "L4 ft=4       " "$CUR" -filter_threads 4; sleep 6
run "L4 ft=8       " "$CUR" -filter_threads 8; sleep 6
run "L4 ft=16      " "$CUR" -filter_threads 16; sleep 6
say "======== 结束 $(date '+%H:%M:%S') ========"
