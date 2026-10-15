#!/bin/bash
# B63: 混合段数曲线 —— CPU 段线程按公式（cpu×2/段数 = 64/段数）
cd /d/work/MeowZanting/PauseMeow || exit 1
CAT=/d/work/MeowZanting/cat-ffmpeg/ffmpeg.exe
MUI=/d/ProgramData/ffmpeg_mui/build/ffmpeg.exe
V="测试集/通用-1.mp4"
VF_ACC='split[a][b];[a]format=yuv420p,scale=400:225:flags=area+accurate_rnd,format=gray[a1];[b]format=yuv420p,crop=360:150:1560:0,format=gray[b1];[b1]pad=400:150:0:0[b2];[a1][b2]vstack'

ss_of() { awk "BEGIN{printf \"%.6f\", $1/30.0}"; }
cpu段() {
  local sl=""; [ "$4" = "sl" ] && sl="-skip_loop_filter all"
  "$CAT" -hide_banner -loglevel error -nostdin $sl -threads "$3" -ss "$(ss_of $1)" -i "$V" -frames:v "$2" -vf "$VF_ACC" -f rawvideo -pix_fmt gray NUL
}
gpu段() { "$MUI" -y -hide_banner -loglevel error -nostdin -hwaccel cuda -hwaccel_output_format cuda -ss "$(ss_of $1)" -i "$V" -frames:v "$2" -vf canvasgrab -f rawvideo -pix_fmt gray NUL; }
run_all() {
  local tag=$1; shift
  local t0=$(date +%s.%N)
  for t in "$@"; do set -- $t; if [ "$1" = "cpu" ]; then cpu段 "$2" "$3" "$4" "$5" & else gpu段 "$2" "$3" & fi; done
  wait
  local t1=$(date +%s.%N)
  awk "BEGIN{printf \"  %s: %.2f s\n\", \"${tag}\", $t1-$t0}"
}

echo "## 第 1 轮 ##"
run_all "MIX-3段 2C21T+1G " "cpu 0 9477 21" "cpu 9477 9477 21" "gpu 18954 9478"
run_all "MIX-4段 3C21T+1G " "cpu 0 7108 21" "cpu 7108 7108 21" "cpu 14216 7108 21" "gpu 21324 7108"
run_all "MIX-5段 4C16T+1G " "cpu 0 5686 16" "cpu 5686 5686 16" "cpu 11372 5686 16" "cpu 17058 5686 16" "gpu 22744 5686"
run_all "CPU-3段21T-SL  " "cpu 0 9477 21 sl" "cpu 9477 9477 21 sl" "cpu 18954 9478 21 sl"

echo "## 第 2 轮（逆序）##"
run_all "CPU-3段21T-SL  " "cpu 0 9477 21 sl" "cpu 9477 9477 21 sl" "cpu 18954 9478 21 sl"
run_all "MIX-5段 4C16T+1G " "cpu 0 5686 16" "cpu 5686 5686 16" "cpu 11372 5686 16" "cpu 17058 5686 16" "gpu 22744 5686"
run_all "MIX-4段 3C21T+1G " "cpu 0 7108 21" "cpu 7108 7108 21" "cpu 14216 7108 21" "gpu 21324 7108"
run_all "MIX-3段 2C21T+1G " "cpu 0 9477 21" "cpu 9477 9477 21" "gpu 18954 9478"
