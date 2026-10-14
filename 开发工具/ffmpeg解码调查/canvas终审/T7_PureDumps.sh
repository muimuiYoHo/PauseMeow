#!/bin/bash
# T7: DEFINITIVE diagnosis - all dumps with (passthrough, no resampling)
MUI=/d/ProgramData/ffmpeg_mui/build/ffmpeg.exe
V="/d/work/MeowZanting/PauseMeow/测试集/通用-1.mp4"
R=/d/ProgramData/ffmpeg_mui/ref
cd /d/work/MeowZanting/PauseMeow || exit 1

CANVAS_FC='[0:v]lutyuv=y=0:u=128:v=128,format=nv12,hwupload_cuda[pad];[1:v]setpts=N/(30*TB),split[a][b];[a]scale_cuda=400:225:interp_algo=area[asc];[b]scale_cuda=1920:1080:interp_algo=area[bsc];[pad][asc]overlay_cuda=x=0:y=0[p1];[p1][bsc]overlay_cuda=x=-1560:y=225:shortest=1,hwdownload,format=nv12,setparams=range=pc,format=gray[outv]'

echo "===== D: true decode order (1080p Y, -fps_mode passthrough) ====="
$MUI -y -hide_banner -nostdin -i "$V" -frames:v 80 -vf "extractplanes=y" -fps_mode passthrough -f rawvideo -pix_fmt gray $R/d_true.raw 2>&1 | tail -1

echo "===== B0: golden graph pure (-fps_mode passthrough) ====="
$MUI -y -hide_banner -nostdin -cpuflags 0 -i "$V" -frames:v 80 -vf "split[a][b];[a]format=yuv420p,scale=400:225:flags=area,format=gray[a1];[b]format=yuv420p,crop=360:150:1560:0,format=gray[b1];[b1]pad=400:150:0:0[b2];[a1][b2]vstack" -fps_mode passthrough -f rawvideo -pix_fmt gray $R/b0_pure.raw 2>&1 | tail -1

echo "===== C0: canvas T2-b graph pure (-fps_mode passthrough) ====="
$MUI -y -hide_banner -nostdin -f lavfi -i "color=black:s=400x375:r=30" -hwaccel cuda -hwaccel_output_format cuda -i "$V" -frames:v 80 -filter_complex "$CANVAS_FC" -map "[outv]" -fps_mode passthrough -f rawvideo -pix_fmt gray $R/c0_pure.raw 2>&1 | tail -1

echo "===== F: asc pure (-fps_mode passthrough) ====="
$MUI -y -hide_banner -nostdin -f lavfi -i "color=black:s=400x375:r=30" -hwaccel cuda -hwaccel_output_format cuda -i "$V" -frames:v 80 -filter_complex "[1:v]setpts=N/(30*TB),split[a][b];[b]nullsink;[a]scale_cuda=400:225:interp_algo=area[asc];[asc]hwdownload,format=nv12,extractplanes=y[d]" -map "[d]" -fps_mode passthrough -f rawvideo -pix_fmt gray $R/f_asc.raw 2>&1 | tail -1

echo "===== G: p1 pure (-fps_mode passthrough) ====="
$MUI -y -hide_banner -nostdin -f lavfi -i "color=black:s=400x375:r=30" -hwaccel cuda -hwaccel_output_format cuda -i "$V" -frames:v 80 -filter_complex "[0:v]lutyuv=y=0:u=128:v=128,format=nv12,hwupload_cuda[pad];[1:v]setpts=N/(30*TB),split[a][b];[b]nullsink;[a]scale_cuda=400:225:interp_algo=area[asc];[pad][asc]overlay_cuda=x=0:y=0[p1];[p1]hwdownload,format=nv12,extractplanes=y[d]" -map "[d]" -fps_mode passthrough -f rawvideo -pix_fmt gray $R/g_p1.raw 2>&1 | tail -1

echo "===== H: bsc pure (-fps_mode passthrough) ====="
$MUI -y -hide_banner -nostdin -hwaccel cuda -hwaccel_output_format cuda -i "$V" -frames:v 80 -filter_complex "[0:v]setpts=N/(30*TB),scale_cuda=1920:1080:interp_algo=area[bsc];[bsc]hwdownload,format=nv12,extractplanes=y[d]" -map "[d]" -fps_mode passthrough -f rawvideo -pix_fmt gray $R/h_bsc.raw 2>&1 | tail -1

echo "===== I: p2 (after overlay2) pure (-fps_mode passthrough) ====="
$MUI -y -hide_banner -nostdin -f lavfi -i "color=black:s=400x375:r=30" -hwaccel cuda -hwaccel_output_format cuda -i "$V" -frames:v 80 -filter_complex "[0:v]lutyuv=y=0:u=128:v=128,format=nv12,hwupload_cuda[pad];[1:v]setpts=N/(30*TB),split[a][b];[a]scale_cuda=400:225:interp_algo=area[asc];[b]scale_cuda=1920:1080:interp_algo=area[bsc];[pad][asc]overlay_cuda=x=0:y=0[p1];[p1][bsc]overlay_cuda=x=-1560:y=225:shortest=1,hwdownload,format=nv12,extractplanes=y[d]" -map "[d]" -fps_mode passthrough -f rawvideo -pix_fmt gray $R/i_p2.raw 2>&1 | tail -1

echo ""
echo "===== sizes ====="
for f in d_true b0_pure c0_pure f_asc g_p1 h_bsc i_p2; do
  echo "$f: $(stat -c%s $R/$f.raw 2>/dev/null)"
done
