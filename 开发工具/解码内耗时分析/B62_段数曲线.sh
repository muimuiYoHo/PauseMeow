#!/bin/bash
# B62: 纯 CPU 段数曲线（skip_lf 基线）——2/3/4 段 × 线程变体，交错 2 轮
#   帧划分：2 段=14216×2；3 段=9477×3；4 段=7108×4（skip_lf 全开，与生产一致）
cd /d/work/MeowZanting/PauseMeow || exit 1
CAT=/d/work/MeowZanting/cat-ffmpeg/ffmpeg.exe
V="测试集/通用-1.mp4"
VF_ACC='split[a][b];[a]format=yuv420p,scale=400:225:flags=area+accurate_rnd,format=gray[a1];[b]format=yuv420p,crop=360:150:1560:0,format=gray[b1];[b1]pad=400:150:0:0[b2];[a1][b2]vstack'

ss_of() { awk "BEGIN{printf \"%.6f\", $1/30.0}"; }
cpu段() { # 起点 帧数 线程
  "$CAT" -hide_banner -loglevel error -nostdin -skip_loop_filter all -threads "$3" -ss "$(ss_of $1)" -i "$V" -frames:v "$2" -vf "$VF_ACC" -f rawvideo -pix_fmt gray NUL
}
run_all() {
  local tag=$1; shift
  local t0=$(date +%s.%N)
  for t in "$@"; do set -- $t; cpu段 "$1" "$2" "$3" & done
  wait
  local t1=$(date +%s.%N)
  awk "BEGIN{printf \"  %s: %.2f s\n\", \"${tag}\", $t1-$t0}"
}

echo "########## 第 1 轮 ##########"
run_all "2C-SL/32T" "0 14216 32" "14216 14216 32"
run_all "3C-SL/21T" "0 9477 21" "9477 9477 21" "18954 9478 21"
run_all "3C-SL/16T" "0 9477 16" "9477 9477 16" "18954 9478 16"
run_all "4C-SL/16T" "0 7108 16" "7108 7108 16" "14216 7108 16" "21324 7108 16"

echo "########## 第 2 轮（逆序）##########"
run_all "4C-SL/16T" "0 7108 16" "7108 7108 16" "14216 7108 16" "21324 7108 16"
run_all "3C-SL/16T" "0 9477 16" "9477 9477 16" "18954 9478 16"
run_all "3C-SL/21T" "0 9477 21" "9477 9477 21" "18954 9478 21"
run_all "2C-SL/32T" "0 14216 32" "14216 14216 32"
