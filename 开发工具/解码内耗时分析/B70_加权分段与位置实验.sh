#!/bin/bash
# B70：引擎加权分段 + GPU 段位置实验（2026-10-15）
#
# 背景（B66 收尾细分）：总时 = max(各段读完时刻)（锚链嵌套 max 不累加）；
# GPU 段读速 ~970fps 不挑内容，CPU 段 760~840fps（内容相关）。
# 实验 1（权重扫描）：段界按引擎加权——GPU 段帧数 ×w、CPU 段 ×1（w=1 即等分）。
# 实验 2（位置扫描）：GPU 段放哪个位置最优（默认=末尾）。
#
# 用法：bash B70_加权分段与位置实验.sh [权重扫描|位置扫描]
cd /d/work/MeowZanting/PauseMeow || exit 1
BIN=./target/release/zanting-miao.exe
GPU="D:/ProgramData/ffmpeg_mui/build/ffmpeg.exe"
V="测试集/通用-1.mp4"
MODE="${1:-位置扫描}"

if [ "$MODE" = "权重扫描" ]; then
  for W in 1.0 1.17 1.3; do
    echo -n "  权重 $W: "
    ZT_GPUSEG_WEIGHT=$W ZT_GPUFFMPEG="$GPU" $BIN --bench "$V" --cthreads 32 --seg 4 --gpu-seg 1 2>&1 | grep "耗时      :" | sed 's/.*: //;s/（.*//'
    sleep 3
  done
else
  for K in 0 1 2 3; do
    echo -n "  GPU=段$((K+1)): "
    ZT_GPUSEG_IDX=$K ZT_GPUFFMPEG="$GPU" $BIN --bench "$V" --cthreads 32 --seg 4 --gpu-seg 1 2>&1 | grep "耗时      :" | sed 's/.*: //;s/（.*//'
    sleep 3
  done
fi
