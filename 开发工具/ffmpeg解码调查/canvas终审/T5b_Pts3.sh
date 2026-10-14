#!/bin/bash
# T5b: pts forensics for frames 50-66 (dump to files, filter with python)
MUI=/d/ProgramData/ffmpeg_mui/build/ffmpeg.exe
V="/d/work/MeowZanting/PauseMeow/测试集/通用-1.mp4"
R=/d/ProgramData/ffmpeg_mui/ref
cd /d/work/MeowZanting/PauseMeow || exit 1

$MUI -y -hide_banner -nostdin -i "$V" -frames:v 72 -vf "showinfo" -f null - 2>&1 | grep "Parsed_showinfo" | grep -oE "n: *[0-9]+ pts: *[0-9]+ pts_time:[0-9.]+" > $R/t5_1_decoder.txt

$MUI -y -hide_banner -nostdin -hwaccel cuda -hwaccel_output_format cuda -i "$V" -frames:v 72 -vf "setpts=N/(30*TB),hwdownload,format=nv12,extractplanes=y,showinfo" -f null - 2>&1 | grep "Parsed_showinfo" | grep -oE "n: *[0-9]+ pts: *[0-9]+ pts_time:[0-9.]+" > $R/t5_2_setpts.txt

$MUI -y -hide_banner -nostdin -f lavfi -i "color=black:s=400x375:r=30" -hwaccel cuda -hwaccel_output_format cuda -i "$V" -frames:v 72 -filter_complex "[0:v]lutyuv=y=0:u=128:v=128,format=nv12,hwupload_cuda[pad];[1:v]setpts=N/(30*TB),split[a][b];[a]scale_cuda=400:225:interp_algo=area[asc];[b]scale_cuda=1920:1080:interp_algo=area[bsc];[pad][asc]overlay_cuda=x=0:y=0[p1];[p1][bsc]overlay_cuda=x=-1560:y=225:shortest=1,hwdownload,format=nv12,setparams=range=pc,format=gray,showinfo[outv]" -map "[outv]" -f rawvideo -pix_fmt gray NUL 2>&1 | grep "Parsed_showinfo" | grep -oE "n: *[0-9]+ pts: *[0-9]+ pts_time:[0-9.]+" > $R/t5_3_final.txt

$MUI -y -hide_banner -nostdin -hwaccel cuda -hwaccel_output_format cuda -i "$V" -frames:v 72 -filter_complex "[0:v]lutyuv=y=0:u=128:v=128,format=nv12,hwupload_cuda[pad];[1:v]setpts=N/(30*TB),split[a][b];[a]scale_cuda=400:225:interp_algo=area[asc];[asc]hwdownload,format=nv12,extractplanes=y,showinfo[o]" -map "[o]" -f null - 2>&1 | grep "Parsed_showinfo" | grep -oE "n: *[0-9]+ pts: *[0-9]+ pts_time:[0-9.]+" > $R/t5_4_asc.txt

echo "dumped. analyzing:"
D:/ProgramData/py3.12.10/python.exe -c "
import re
R = 'D:/ProgramData/ffmpeg_mui/ref/'
for name, f in [('1 decoder', 't5_1_decoder.txt'), ('2 setpts ', 't5_2_setpts.txt'), ('3 final  ', 't5_3_final.txt'), ('4 asc    ', 't5_4_asc.txt')]:
    lines = open(R+f).read().splitlines()
    out = []
    for l in lines:
        m = re.search(r'n:\s*(\d+)\s+pts:\s*(\d+)\s+pts_time:([0-9.]+)', l)
        if m:
            n = int(m.group(1))
            if 50 <= n <= 66:
                out.append(f'{n}:{m.group(3).rstrip(\"0\").rstrip(\".\")}')
    print('===', name, '===')
    print('  ', ' '.join(out))
"
