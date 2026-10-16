#!/bin/bash
# B99e：fast 档干净标定（补齐 preset 阶梯：medium / fast / faster / veryfast）
set -u
cd /d/work/MeowZanting/PauseMeow || exit 1
CAT=/d/work/MeowZanting/cat-ffmpeg/ffmpeg.exe
V=测试集/通用-1.mp4
T=开发工具/解码内耗时分析/run/b99d
ENC="-c:v libx264 -b:v 4118k -maxrate 8236k -bufsize 16472k -pix_fmt yuv420p"
a=$(date +%s.%N); "$CAT" -y -hide_banner -loglevel error -nostdin -t 300 -i "$V" -an $ENC -preset fast -threads 14 -f mp4 "$T/qF_fast.mp4"; b=$(date +%s.%N)
awk -v a=$a -v b=$b 'BEGIN{printf "  fast 编码: %5.1f s\n", b-a}'
s=$("$CAT" -hide_banner -nostdin -i "$V" -i "$T/qF_fast.mp4" -filter_complex "[0:v]trim=start_frame=100:end_frame=8890,settb=1/30,setpts=N[a];[1:v]trim=start_frame=98:end_frame=8888,settb=1/30,setpts=N[b];[a][b]ssim" -f null - 2>&1 | grep -oE "All:[0-9.]+" | tail -1)
r=$("$CAT" -hide_banner -nostdin -i "$V" -i "$T/qF_fast.mp4" -filter_complex "[0:v]trim=start_frame=100:end_frame=8890,settb=1/30,setpts=N[a];[1:v]trim=start_frame=98:end_frame=8888,settb=1/30,setpts=N[b];[a][b]psnr" -f null - 2>&1 | grep -oE "average:[0-9.]+" | tail -1)
echo "  [fast] $s · $r"
echo "==== B99e 完成 ===="
