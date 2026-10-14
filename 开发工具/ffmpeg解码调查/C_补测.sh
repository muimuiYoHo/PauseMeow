#!/bin/bash
# C 补测：环节分解（干净窗口版）—— L0 裸解码 / L1 scale / L4 全链，交错 2 轮
set -u
cd /d/work/MeowZanting/PauseMeow
FF=D:/work/MeowZanting/cat-ffmpeg/ffmpeg.exe
V="测试集/通用-1.mp4"
LOG="开发工具/ffmpeg解码调查/C_补测_log.txt"
L1='format=yuv420p,scale=400:225:flags=area'
CUR='split[a][b];[a]format=yuv420p,scale=400:225:flags=area,format=gray[a1];[b]format=yuv420p,crop=360:150:1560:0,format=gray[b1];[b1]pad=400:150:0:0[b2];[a1][b2]vstack'
say() { echo "$@" | tee -a "$LOG"; }

run() { # $1=tag $2=vf（空=裸解码）
  local tag=$1 vf=$2 bench
  if [ -z "$vf" ]; then
    bench=$($FF -hide_banner -nostdin -skip_loop_filter all -threads 32 -i "$V" -f null - -benchmark 2>&1 | grep "bench: utime")
  else
    bench=$($FF -hide_banner -nostdin -skip_loop_filter all -threads 32 -i "$V" -vf "$vf" -f null - -benchmark 2>&1 | grep "bench: utime")
  fi
  say "${tag} | ${bench}"
}

say "======== C 补测 $(date '+%m-%d %H:%M:%S') ========"
say "--- 轮 1 ---"
run "L0 裸解码" ""; sleep 6
run "L1 scale " "$L1"; sleep 6
run "L4 全链  " "$CUR"; sleep 6
say "--- 轮 2 ---"
run "L0 裸解码" ""; sleep 6
run "L1 scale " "$L1"; sleep 6
run "L4 全链  " "$CUR"; sleep 6
say "======== 结束 $(date '+%H:%M:%S') ========"
