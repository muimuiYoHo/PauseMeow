#!/bin/bash
# B60: 混合段配置实测（全片级 CLI 模拟）—— 5 配置 × 2 轮
#   任务划分：4 任务 × 7108 帧（0/7108/14216/21324）或 5 任务 × 5686 帧
#   配置：
#     BASE-SL : 4 CPU 段（带 skip_lf）——生产基线的 CLI 参照
#     BASE    : 4 CPU 段（无 skip_lf）——混合基线（与 NVDEC 同像素基线）
#     MIX-3C1G: 3 CPU（无 SL）×7108 + 1 GPU×7108
#     MIX-4C1G: 4 CPU（无 SL）×5686 + 1 GPU×5686
#     ALL-G   : 4 GPU 段
cd /d/work/MeowZanting/PauseMeow || exit 1
CAT=/d/work/MeowZanting/cat-ffmpeg/ffmpeg.exe
MUI=/d/ProgramData/ffmpeg_mui/build/ffmpeg.exe
V="测试集/通用-1.mp4"
VF_ACC='split[a][b];[a]format=yuv420p,scale=400:225:flags=area+accurate_rnd,format=gray[a1];[b]format=yuv420p,crop=360:150:1560:0,format=gray[b1];[b1]pad=400:150:0:0[b2];[a1][b2]vstack'

ss_of() { awk "BEGIN{printf \"%.6f\", $1/30.0}"; }

cpu块() { # 起点 帧数 [skip_lf]
  local sl=""
  [ "$3" = "sl" ] && sl="-skip_loop_filter all"
  "$CAT" -hide_banner -loglevel error -nostdin $sl -threads 16 -ss "$(ss_of $1)" -i "$V" -frames:v "$2" -vf "$VF_ACC" -f rawvideo -pix_fmt gray NUL
}
gpu块() {
  "$MUI" -y -hide_banner -loglevel error -nostdin -hwaccel cuda -hwaccel_output_format cuda -ss "$(ss_of $1)" -i "$V" -frames:v "$2" -vf canvasgrab -f rawvideo -pix_fmt gray NUL
}

run_all() {
  local tag=$1; shift
  local t0=$(date +%s.%N)
  for t in "$@"; do
    set -- $t
    if [ "$1" = "cpu" ]; then cpu块 "$2" "$3" "$4" & else gpu块 "$2" "$3" & fi
  done
  wait
  local t1=$(date +%s.%N)
  awk "BEGIN{printf \"  %s: %.2f s\n\", \"${tag}\", $t1-$t0}"
}

CFG_BASE_SL=("cpu 0 7108 sl" "cpu 7108 7108 sl" "cpu 14216 7108 sl" "cpu 21324 7108 sl")
CFG_BASE=("cpu 0 7108" "cpu 7108 7108" "cpu 14216 7108" "cpu 21324 7108")
CFG_MIX31=("cpu 0 7108" "cpu 7108 7108" "cpu 14216 7108" "gpu 21324 7108")
CFG_MIX41=("cpu 0 5686" "cpu 5686 5686" "cpu 11372 5686" "cpu 17058 5686" "gpu 22744 5686")
CFG_ALLG=("gpu 0 7108" "gpu 7108 7108" "gpu 14216 7108" "gpu 21324 7108")

echo "########## 第 1 轮 ##########"
run_all "BASE-SL " "${CFG_BASE_SL[@]}"
run_all "BASE    " "${CFG_BASE[@]}"
run_all "MIX-3C1G" "${CFG_MIX31[@]}"
run_all "MIX-4C1G" "${CFG_MIX41[@]}"
run_all "ALL-G   " "${CFG_ALLG[@]}"

echo "########## 第 2 轮（逆序）##########"
run_all "ALL-G   " "${CFG_ALLG[@]}"
run_all "MIX-4C1G" "${CFG_MIX41[@]}"
run_all "MIX-3C1G" "${CFG_MIX31[@]}"
run_all "BASE    " "${CFG_BASE[@]}"
run_all "BASE-SL " "${CFG_BASE_SL[@]}"
