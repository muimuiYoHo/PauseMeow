#!/bin/bash
# B15: fast-launch + balance scan around N_gpu=5300 (OptA chain)
MUI=/d/ProgramData/ffmpeg_mui/build/ffmpeg.exe
V="/d/work/MeowZanting/PauseMeow/测试集/通用-1.mp4"
FC='[0:v]format=nv12,hwupload_cuda[pad];[1:v]split[a][b];[a]scale_cuda=400:225:interp_algo=area,hwdownload,format=nv12,setparams=range=pc,format=gray[a1];[pad][b]overlay_cuda=x=-1560:y=0:shortest=1,hwdownload,format=nv12,format=gray[b1];[b1]pad=400:150:0:0[b2];[a1][b2]vstack[outv]'
CUR='split[a][b];[a]format=yuv420p,scale=400:225:flags=area,format=gray[a1];[b]format=yuv420p,crop=360:150:1560:0,format=gray[b1];[b1]pad=400:150:0:0[b2];[a1][b2]vstack'
cd /d/work/MeowZanting/PauseMeow || exit 1

run_one() {
  local label=$1 g=$2 cool=$3
  [ "$cool" -gt 0 ] && sleep "$cool"
  local per=$(( (28432 - g) / 4 ))
  # precompute ss values (idle time, before T0)
  local ss0 ss1 ss2 ss3
  ss0=$(awk "BEGIN{printf \"%.6f\", ($g)/30}")
  ss1=$(awk "BEGIN{printf \"%.6f\", ($g+$per)/30}")
  ss2=$(awk "BEGIN{printf \"%.6f\", ($g+2*$per)/30}")
  ss3=$(awk "BEGIN{printf \"%.6f\", ($g+3*$per)/30}")
  local c0=$per c1=$per c2=$per c3=$(( 28432 - g - 3*per + 8 ))
  T0=$(date +%s.%N)
  # GPU first (its CUDA init starts immediately)
  $MUI -y -hide_banner -nostdin -f lavfi -i "color=black:s=360x150:r=30" -hwaccel cuda -hwaccel_output_format cuda -i "$V" -frames:v $(( g + 8 )) -filter_complex "$FC" -map "[outv]" -f rawvideo -pix_fmt gray NUL >/dev/null 2>&1 &
  # CPU segments (bare launches, tight loop)
  $MUI -y -hide_banner -nostdin -skip_loop_filter all -threads 16 -ss "$ss0" -i "$V" -frames:v "$c0" -vf "$CUR" -f rawvideo -pix_fmt gray NUL >/dev/null 2>&1 &
  $MUI -y -hide_banner -nostdin -skip_loop_filter all -threads 16 -ss "$ss1" -i "$V" -frames:v "$c1" -vf "$CUR" -f rawvideo -pix_fmt gray NUL >/dev/null 2>&1 &
  $MUI -y -hide_banner -nostdin -skip_loop_filter all -threads 16 -ss "$ss2" -i "$V" -frames:v "$c2" -vf "$CUR" -f rawvideo -pix_fmt gray NUL >/dev/null 2>&1 &
  $MUI -y -hide_banner -nostdin -skip_loop_filter all -threads 16 -ss "$ss3" -i "$V" -frames:v "$c3" -vf "$CUR" -f rawvideo -pix_fmt gray NUL >/dev/null 2>&1 &
  wait
  Tw=$(date +%s.%N)
  awk "BEGIN{printf \"  %s: G=%d per=%d | TOTAL +%.2f s -> %.0f fps\n\", \"$label\", $g, $per, $Tw-$T0, 28432/($Tw-$T0)}"
}

echo "===== B15 fast-launch balance scan ====="
run_one D1 4700 0
run_one E1 5300 8
run_one F1 5900 8
run_one D2 4700 8
run_one E2 5300 8
run_one F2 5900 8
