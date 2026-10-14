#!/bin/bash
# T2: canvas chain pts fix - CORRECT structure (with bsc 1:1 area kernel for b region range conversion)
MUI=/d/ProgramData/ffmpeg_mui/build/ffmpeg.exe
V="/d/work/MeowZanting/PauseMeow/测试集/通用-1.mp4"
R=/d/ProgramData/ffmpeg_mui/ref
cd /d/work/MeowZanting/PauseMeow || exit 1

# baseline: no fix (expect +2 shift)
echo "===== T2-0: baseline (no fix) ====="
$MUI -y -hide_banner -nostdin -f lavfi -i "color=black:s=400x375:r=30" -hwaccel cuda -hwaccel_output_format cuda -i "$V" -frames:v 60 -filter_complex "[0:v]lutyuv=y=0:u=128:v=128,format=nv12,hwupload_cuda[pad];[1:v]split[a][b];[a]scale_cuda=400:225:interp_algo=area[asc];[b]scale_cuda=1920:1080:interp_algo=area[bsc];[pad][asc]overlay_cuda=x=0:y=0[p1];[p1][bsc]overlay_cuda=x=-1560:y=225:shortest=1,hwdownload,format=nv12,setparams=range=pc,format=gray[outv]" -map "[outv]" -f rawvideo -pix_fmt gray $R/t2_0.raw 2>&1 | tail -1

# fix A: pad setpts -2 frames
echo "===== T2-a: pad pts -2 ====="
$MUI -y -hide_banner -nostdin -f lavfi -i "color=black:s=400x375:r=30" -hwaccel cuda -hwaccel_output_format cuda -i "$V" -frames:v 60 -filter_complex "[0:v]lutyuv=y=0:u=128:v=128,setpts=PTS-2*TB/30,format=nv12,hwupload_cuda[pad];[1:v]split[a][b];[a]scale_cuda=400:225:interp_algo=area[asc];[b]scale_cuda=1920:1080:interp_algo=area[bsc];[pad][asc]overlay_cuda=x=0:y=0[p1];[p1][bsc]overlay_cuda=x=-1560:y=225:shortest=1,hwdownload,format=nv12,setparams=range=pc,format=gray[outv]" -map "[outv]" -f rawvideo -pix_fmt gray $R/t2_a.raw 2>&1 | tail -1

# fix B: video branch setpts clean before split
echo "===== T2-b: video setpts=N/(30TB) ====="
$MUI -y -hide_banner -nostdin -f lavfi -i "color=black:s=400x375:r=30" -hwaccel cuda -hwaccel_output_format cuda -i "$V" -frames:v 60 -filter_complex "[0:v]lutyuv=y=0:u=128:v=128,format=nv12,hwupload_cuda[pad];[1:v]setpts=N/(30*TB),split[a][b];[a]scale_cuda=400:225:interp_algo=area[asc];[b]scale_cuda=1920:1080:interp_algo=area[bsc];[pad][asc]overlay_cuda=x=0:y=0[p1];[p1][bsc]overlay_cuda=x=-1560:y=225:shortest=1,hwdownload,format=nv12,setparams=range=pc,format=gray[outv]" -map "[outv]" -f rawvideo -pix_fmt gray $R/t2_b.raw 2>&1 | tail -1

echo "===== compare vs golden ====="
D:/ProgramData/py3.12.10/python.exe -c "
import numpy as np
R = 'D:/ProgramData/ffmpeg_mui/ref/'
cc = np.fromfile(R+'cfull375_80.raw', np.uint8).reshape(80,375,400)
for t in ['t2_0', 't2_a', 't2_b']:
    x = np.fromfile(R+t+'.raw', np.uint8)
    print('---', t, ':', x.size, 'bytes ---')
    if x.size == 60*375*400:
        x = x.reshape(60,375,400)
        dall = (x != cc[:60])
        pf = dall.sum(axis=(1,2))
        nz = [(f,int(v)) for f,v in enumerate(pf) if v]
        # region split for first dirty frame
        extra = ''
        if nz:
            f0 = nz[0][0]
            ar = int((x[f0,:225] != cc[f0,:225]).sum())
            br = int((x[f0,225:] != cc[f0,225:]).sum())
            extra = f' (frame{f0}: a={ar} b={br})'
        print('  total diff:', int(dall.sum()), 'dirty frames:', len(nz), nz[:6], extra)
        if not nz: print('  ***** bit-exact 60 frames!')
    else:
        print('  size mismatch')
"
