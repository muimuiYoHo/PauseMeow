#!/bin/bash
# B84c：帧 12150~12549 窗口 cat vs mui 全链对拍 —— 分离 a 区 / b 区差异
# 背景：btn 列在帧 12187/12190 有 ±0.0003 微差，核查 b 区像素是否本身有差
set -u
cd /d/work/MeowZanting/PauseMeow || exit 1
MUI=/d/ProgramData/ffmpeg_mui/build_min/ffmpeg.exe
CAT=/d/work/MeowZanting/cat-ffmpeg/ffmpeg.exe
V="测试集/通用-1.mp4"
OUT=开发工具/解码内耗时分析/run
VF='split[a][b];[a]format=yuv420p,scale=400:225:flags=area+accurate_rnd,format=gray[a1];[b]format=yuv420p,crop=360:150:1560:0,format=gray[b1];[b1]pad=400:150:0:0[b2];[a1][b2]vstack'

"$CAT" -y -hide_banner -loglevel error -nostdin -threads 16 -ss 405.0 -i "$V" -frames:v 400 -vf "$VF" -f rawvideo -pix_fmt gray "$OUT/b84c_cat.raw"
"$MUI" -y -hide_banner -loglevel error -nostdin -threads 16 -ss 405.0 -i "$V" -frames:v 400 -vf "$VF" -f rawvideo -pix_fmt gray "$OUT/b84c_mui.raw"

/d/ProgramData/py3.12.10/python.exe - <<'PYEOF'
import numpy as np
R = '开发工具/解码内耗时分析/run/'
c = np.fromfile(R + 'b84c_cat.raw', np.uint8).reshape(-1, 150000)
m = np.fromfile(R + 'b84c_mui.raw', np.uint8).reshape(-1, 150000)
print('帧数:', len(c), len(m))
d = c != m
pa = d[:, :90000].sum(axis=1)    # a 区
pb = d[:, 90000:].sum(axis=1)    # b 区（HUD）
nz = np.nonzero(pa + pb)[0]
print('有差异的帧数:', len(nz), '/', len(c))
print('含 b 区差异的帧数:', int((pb > 0).sum()))
print('首批差异帧（local idx）:', nz[:16].tolist())
for i in nz[:12]:
    print('  local %d: a区差异 %d, b区差异 %d' % (i, pa[i], pb[i]))
# 12187/12190 的 local idx ≈ 36~40（-ss 405.0 起）
print('--- local 36~40（对应全局 ~12186~12190）---')
for i in range(36, 41):
    if i < len(c):
        print('  local %d: a区差异 %d, b区差异 %d' % (i, pa[i], pb[i]))
PYEOF
