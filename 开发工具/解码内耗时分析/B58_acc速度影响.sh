#!/bin/bash
# B58: accurate_rnd 对生产链（cat CPU 链）的速度影响 —— 6200 帧单进程交错 ×2
cd /d/work/MeowZanting/PauseMeow || exit 1
CAT=/d/work/MeowZanting/cat-ffmpeg/ffmpeg.exe
V="测试集/通用-1.mp4"
OUT=开发工具/解码内耗时分析/run
VF_A='split[a][b];[a]format=yuv420p,scale=400:225:flags=area,format=gray[a1];[b]format=yuv420p,crop=360:150:1560:0,format=gray[b1];[b1]pad=400:150:0:0[b2];[a1][b2]vstack'
VF_B='split[a][b];[a]format=yuv420p,scale=400:225:flags=area+accurate_rnd,format=gray[a1];[b]format=yuv420p,crop=360:150:1560:0,format=gray[b1];[b1]pad=400:150:0:0[b2];[a1][b2]vstack'

for r in 1 2; do
  for m in A B; do
    if [ "$m" = "A" ]; then vf="$VF_A"; lag="默认(MMX)"; else vf="$VF_B"; lag="acc(C语义)"; fi
    t0=$(date +%s.%N)
    "$CAT" -hide_banner -loglevel error -nostdin -threads 16 -ss 236.433333 -i "$V" -frames:v 6200 -vf "$vf" -f rawvideo -pix_fmt gray NUL
    t1=$(date +%s.%N)
    awk "BEGIN{printf \"轮$r %s: %6.2f s（%.0f fps）\n\", \"$lag\", $t1-$t0, 6200/($t1-$t0)}"
  done
done
