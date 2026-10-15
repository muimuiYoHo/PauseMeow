#!/bin/bash
# B31: 重建金标素材 —— cat 输出 300 帧合并帧（kernel 验收基线）+ 分区体检
cd /d/work/MeowZanting/PauseMeow || exit 1
CAT=/d/work/MeowZanting/cat-ffmpeg/ffmpeg.exe
VF='split[a][b];[a]format=yuv420p,scale=400:225:flags=area,format=gray[a1];[b]format=yuv420p,crop=360:150:1560:0,format=gray[b1];[b1]pad=400:150:0:0[b2];[a1][b2]vstack'
OUT=开发工具/解码内耗时分析/run
mkdir -p "$OUT"
"$CAT" -hide_banner -loglevel error -nostdin -skip_loop_filter all -threads 16 -ss 236.433333 -i "测试集/通用-1.mp4" -frames:v 300 -vf "$VF" -f rawvideo -pix_fmt gray "$OUT/golden300.raw"
ls -la "$OUT/golden300.raw"
/d/ProgramData/py3.12.10/python.exe 开发工具/解码内耗时分析/golden体检.py "$OUT/golden300.raw"
