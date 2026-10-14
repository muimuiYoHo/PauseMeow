#!/bin/bash
# B16: staggered start - GPU gets a clean runway before CPU segments join
MUI=/d/ProgramData/ffmpeg_mui/build/ffmpeg.exe
V="/d/work/MeowZanting/PauseMeow/测试集/通用-1.mp4"
FC='[0:v]format=nv12,hwupload_cuda[pad];[1:v]split[a][b];[a]scale_cuda=400:225:interp_algo=area,hwdownload,format=nv12,setparams=range=pc,format=gray[a1];[pad][b]overlay_cuda=x=-1560:y=0:shortest=1,hwdownload,format=nv12,format=gray[b1];[b1]pad=400:150:0:0[b2];[a1][b2]vstack[outv]'
CUR='split[a][b];[a]format=yuv420p,scale=400:225:flags=area,format=gray[a1];[b]format=yuv420p,crop=360:150:1560:0,format=gray[b1];[b1]pad=400:150:0:0[b2];[a1][b2]vstack'
cd /d/work/MeowZanting/PauseMeow || exit 1

run_one() {
  local label=$1 g=$2 delay=$3 cool=$4
  [ "$cool" -gt 0 ] && sleep "$cool"
  local per=$(( (28432 - g) / 4 ))
  local ss0 ss1 ss2 ss3
  ss0=$(awk "BEGIN{printf \"%.6f\", ($g)/30}")
  ss1=$(awk "BEGIN{printf \"%.6f\", ($g+$per)/30}")
  ss2=$(awk "BEGIN{printf \"%.6f\", ($g+2*$per)/30}")
  ss3=$(awk "BEGIN{printf \"%.6f\", ($g+3*$per)/30}")
  local c0=$per c1=$per c2=$per c3=$(( 28432 - g - 3*per + 8 ))
  T0=$(date +%s.%N)
  $MUI -y -hide_banner -nostdin -f lavfi -i "color=black:s=360x150:r=30" -hwaccel cuda -hwaccel_output_format cuda -i "$V" -frames:v $(( g + 8 )) -filter_complex "$FC" -map "[outv]" -f rawvideo -pix_fmt gray NUL >/dev/null 2>&1 &
  sleep "$delay"
  $MUI -y -hide_banner -nostdin -skip_loop_filter all -threads 16 -ss "$ss0" -i "$V" -frames:v "$c0" -vf "$CUR" -f rawvideo -pix_fmt gray NUL >/dev/null 2>&1 &
  $MUI -y -hide_banner -nostdin -skip_loop_filter all -threads 16 -ss "$ss1" -i "$V" -frames:v "$c1" -vf "$CUR" -f rawvideo -pix_fmt gray NUL >/dev/null 2>&1 &
  $MUI -y -hide_banner -nostdin -skip_loop_filter all -threads 16 -ss "$ss2" -i "$V" -frames:v "$c2" -vf "$CUR" -f rawvideo -pix_fmt gray NUL >/dev/null 2>&1 &
  $MUI -y -hide_banner -nostdin -skip_loop_filter all -threads 16 -ss "$ss3" -i "$V" -frames:v "$c3" -vf "$CUR" -f rawvideo -pix_fmt gray NUL >/dev/null 2>&1 &
  wait
  Tw=$(date +%s.%N)
  awk "BEGIN{printf \"  %s: G=%d delay=%.1f | TOTAL +%.2f s -> %.0f fps\n\", \"$label\", $g, $delay, $Tw-$T0, 28432/($Tw-$T0)}"
}

echo "===== B16 staggered start (GPU runway) ====="
run_one P1 5300 1.2 0
run_one P2 6200 1.2 8
run_one Q1 5300 2.0 8
run_one Q2 6200 2.0 8
run_one P1b 5300 1.2 8
run_one P2b 6200 1.2 8
run_one Q1b 5300 2.0 8
run_one Q2b 6200 2.0 8
