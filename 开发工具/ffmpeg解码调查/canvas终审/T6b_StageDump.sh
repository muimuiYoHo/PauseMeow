#!/bin/bash
# T6b: stage-by-stage content dump (fixed: nullsink for unused pads, S1 via scale)
MUI=/d/ProgramData/ffmpeg_mui/build/ffmpeg.exe
V="/d/work/MeowZanting/PauseMeow/测试集/通用-1.mp4"
R=/d/ProgramData/ffmpeg_mui/ref
cd /d/work/MeowZanting/PauseMeow || exit 1

echo "===== S1: post-setpts decoder stream (scaled to 400x225, C math) ====="
$MUI -y -hide_banner -nostdin -cpuflags 0 -hwaccel cuda -hwaccel_output_format cuda -i "$V" -frames:v 60 -vf "setpts=N/(30*TB),hwdownload,format=nv12,scale=400:225:flags=area,format=gray" -f rawvideo -pix_fmt gray $R/s1_dec.raw 2>&1 | tail -1

echo "===== S2: [asc] stream (scale output before overlay1) ====="
$MUI -y -hide_banner -nostdin -cpuflags 0 -f lavfi -i "color=black:s=400x375:r=30" -hwaccel cuda -hwaccel_output_format cuda -i "$V" -frames:v 60 -filter_complex "[1:v]setpts=N/(30*TB),split[a][b];[b]nullsink;[a]scale_cuda=400:225:interp_algo=area[asc];[asc]hwdownload,format=nv12,extractplanes=y[d]" -map "[d]" -f rawvideo -pix_fmt gray $R/s2_asc.raw 2>&1 | tail -1

echo "===== S3: [p1] stream (after overlay1, a-region Y) ====="
$MUI -y -hide_banner -nostdin -f lavfi -i "color=black:s=400x375:r=30" -hwaccel cuda -hwaccel_output_format cuda -i "$V" -frames:v 60 -filter_complex "[0:v]lutyuv=y=0:u=128:v=128,format=nv12,hwupload_cuda[pad];[1:v]setpts=N/(30*TB),split[a][b];[b]nullsink;[a]scale_cuda=400:225:interp_algo=area[asc];[pad][asc]overlay_cuda=x=0:y=0[p1];[p1]hwdownload,format=nv12,extractplanes=y[d]" -map "[d]" -f rawvideo -pix_fmt gray $R/s3_p1.raw 2>&1 | tail -1

echo "===== mapping analysis ====="
D:/ProgramData/py3.12.10/python.exe -c "
import numpy as np
R = 'D:/ProgramData/ffmpeg_mui/ref/'
truth = np.fromfile(R+'truthA_80.raw', np.uint8).reshape(80,225,400)

def mapit(series, label):
    print('===', label, '===')
    for f in range(52, 62):
        if f >= len(series): break
        best, bd = None, 10**9
        for g in range(80):
            d = int((series[f] != truth[g]).sum())
            if d < bd: bd, best = d, g
        print(f'  [{f:2d}] -> decode[{best:2d}] (d={bd})')

for name, f, sl in [('S1 post-setpts', 's1_dec.raw', None),
                    ('S2 asc', 's2_asc.raw', None),
                    ('S3 p1(a-region)', 's3_p1.raw', 'a')]:
    x = np.fromfile(R+f, np.uint8)
    if f == 's3_p1.raw' and x.size == 60*375*400:
        x = x.reshape(60,375,400)[:,:225,:]
    elif x.size == 60*225*400:
        x = x.reshape(60,225,400)
    else:
        print('===', name, ': unexpected size', x.size); continue
    mapit(x, name)
"
