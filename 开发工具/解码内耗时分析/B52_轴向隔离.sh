#!/bin/bash
# B52: 轴向隔离 —— h-only（400:1080, v=1:1）与 v-only（1920:225, h=1:1）的 SIMD on/off
#   目的：把差异锁进 hscale 或 vscale（或 yuv2plane1 单行路径）
cd /d/work/MeowZanting/PauseMeow || exit 1
CAT=/d/work/MeowZanting/cat-ffmpeg/ffmpeg.exe
V="测试集/通用-1.mp4"
OUT=开发工具/解码内耗时分析/run
PY=/d/ProgramData/py3.12.10/python.exe

echo "== ① E-h: scale=400:1080（h 4.8 缩放 + v 1:1），前 60 帧 =="
VF1="format=yuv420p,scale=400:1080:flags=area,format=gray"
"$CAT" -hide_banner -loglevel error -nostdin -threads 16 -i "$V" -frames:v 60 -vf "$VF1" -f rawvideo -pix_fmt gray "$OUT/eh_on.raw"
"$CAT" -hide_banner -loglevel error -nostdin -cpuflags 0 -threads 16 -i "$V" -frames:v 60 -vf "$VF1" -f rawvideo -pix_fmt gray "$OUT/eh_off.raw"
"$PY" -c "
import numpy as np
R = 'D:/work/MeowZanting/PauseMeow/开发工具/解码内耗时分析/run/'
on = np.fromfile(R+'eh_on.raw', np.uint8).reshape(-1,1080,400).astype(np.int64)
off = np.fromfile(R+'eh_off.raw', np.uint8).reshape(-1,1080,400).astype(np.int64)
tot = 0
for F in range(60):
    n = int((on[F]!=off[F]).sum()); tot += n
    if n: print(f'  帧{F}: {n}')
print('  E-h 总差异:', tot)
"

echo "== ② E-v: scale=1920:225（h 1:1 + v 4.8 缩放），前 60 帧 =="
VF2="format=yuv420p,scale=1920:225:flags=area,format=gray"
"$CAT" -hide_banner -loglevel error -nostdin -threads 16 -i "$V" -frames:v 60 -vf "$VF2" -f rawvideo -pix_fmt gray "$OUT/ev_on.raw"
"$CAT" -hide_banner -loglevel error -nostdin -cpuflags 0 -threads 16 -i "$V" -frames:v 60 -vf "$VF2" -f rawvideo -pix_fmt gray "$OUT/ev_off.raw"
"$PY" -c "
import numpy as np
R = 'D:/work/MeowZanting/PauseMeow/开发工具/解码内耗时分析/run/'
on = np.fromfile(R+'ev_on.raw', np.uint8).reshape(-1,225,1920).astype(np.int64)
off = np.fromfile(R+'ev_off.raw', np.uint8).reshape(-1,225,1920).astype(np.int64)
tot = 0
for F in range(60):
    n = int((on[F]!=off[F]).sum()); tot += n
    if n: print(f'  帧{F}: {n}')
print('  E-v 总差异:', tot)
"
