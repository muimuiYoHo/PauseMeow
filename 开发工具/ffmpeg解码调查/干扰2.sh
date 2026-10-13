#!/bin/bash
# 追加实验：① N=64 全链解码对带宽干扰的敏感度（N=64 有效并发仅 17 核，有充裕的空闲核）；
#           ② qsv（Intel 核显 QuickSync）探针
set -u
cd /d/work/MeowZanting/PauseMeow
FF=D:/work/MeowZanting/cat-ffmpeg/ffmpeg.exe
PY=D:/ProgramData/py3.12.10/python.exe
V="测试集/通用-1.mp4"
VF='split[a][b];[a]format=yuv420p,scale=400:225:flags=area,format=gray[a1];[b]format=yuv420p,crop=360:150:1560:0,format=gray[b1];[b1]pad=400:150:0:0[b2];[a1][b2]vstack'
LOG="开发工具/ffmpeg解码调查/干扰2_log.txt"
say() { echo "$@" | tee -a "$LOG"; }

hex() {  # N=64 全链解码 · 返回 bench 行
  $FF -hide_banner -nostdin -skip_loop_filter all -threads 64 -i "$V" \
      -vf "$VF" -f rawvideo -pix_fmt gray NUL -benchmark 2>&1 | grep "bench: utime"
}

say "======== 干扰2 $(date '+%H:%M:%S') ========"
say "基线1 N=64 | $(hex)"; sleep 5
say "-- copy 干扰（8线程带宽）+ N=64 --"
$PY 开发工具/ffmpeg解码调查/干扰.py copy 30 &
sleep 2
say "copy   N=64 | $(hex)"
wait; sleep 5
say "基线2 N=64 | $(hex)"
sleep 6
say "--- qsv 探针 ---"
b=$($FF -hide_banner -nostdin -hwaccel qsv -i "$V" -f null - -benchmark 2>&1 | grep -E "bench: utime|rror|Error" | head -3)
say "qsv 裸解码 | ${b:-（无输出）}"
say "======== 结束 $(date '+%H:%M:%S') ========"
