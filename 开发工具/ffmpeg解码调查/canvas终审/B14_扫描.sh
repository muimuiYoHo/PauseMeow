#!/bin/bash
# B14: 分段扫描 + 逐段时间线（ASCII 变量名纪律）
MUI=/d/ProgramData/ffmpeg_mui/build/ffmpeg.exe
V="/d/work/MeowZanting/PauseMeow/测试集/通用-1.mp4"
FC='[0:v]format=nv12,hwupload_cuda[pad];[1:v]split[a][b];[a]scale_cuda=400:225:interp_algo=area,hwdownload,format=nv12,setparams=range=pc,format=gray[a1];[pad][b]overlay_cuda=x=-1560:y=0:shortest=1,hwdownload,format=nv12,format=gray[b1];[b1]pad=400:150:0:0[b2];[a1][b2]vstack[outv]'
CUR='split[a][b];[a]format=yuv420p,scale=400:225:flags=area,format=gray[a1];[b]format=yuv420p,crop=360:150:1560:0,format=gray[b1];[b1]pad=400:150:0:0[b2];[a1][b2]vstack'
cd /d/work/MeowZanting/PauseMeow || exit 1

run_one() {
  local label=$1 g=$2 per=$3 cool=$4
  [ "$cool" -gt 0 ] && sleep "$cool"
  T0=$(date +%s.%N)
  echo "=== RUN $label: GPU=$g  frames | CPU per=$per ==="
  (
    Tf=$(date +%s.%N)
    $MUI -y -hide_banner -nostdin -f lavfi -i "color=black:s=360x150:r=30" -hwaccel cuda -hwaccel_output_format cuda -i "$V" -frames:v $(( g + 8 )) -filter_complex "$FC" -map "[outv]" -f rawvideo -pix_fmt gray NUL 2>/dev/null
    Te=$(date +%s.%N)
    awk "BEGIN{printf \"  GPU : start+%6.2f end+%6.2f wall %5.2f\n\", $Tf-$T0, $Te-$T0, $Te-$Tf}"
  ) &
  for i in 0 1 2 3; do
    start=$(( g + i * per ))
    ss=$(awk "BEGIN{printf \"%.6f\", $start/30}")
    cnt=$per
    left=$(( 28432 - start )); if [ "$left" -lt "$per" ]; then cnt=$(( left + 8 )); fi
    (
      Tf=$(date +%s.%N)
      $MUI -y -hide_banner -nostdin -skip_loop_filter all -threads 16 -ss "$ss" -i "$V" -frames:v "$cnt" -vf "$CUR" -f rawvideo -pix_fmt gray NUL 2>/dev/null
      Te=$(date +%s.%N)
      awk "BEGIN{printf \"  CPU$i: start+%6.2f end+%6.2f wall %5.2f\n\", $Tf-$T0, $Te-$T0, $Te-$Tf}"
    ) &
  done
  Tl=$(date +%s.%N)
  awk "BEGIN{printf \"  [launched all +%.2f]\n\", $Tl-$T0}"
  wait
  Tw=$(date +%s.%N)
  awk "BEGIN{printf \"  TOTAL +%.2f s -> %.0f fps\n\", $Tw-$T0, 28432/($Tw-$T0)}"
}

run_one A1 6970 5373 0
run_one B1 6200 5558 10
run_one C1 7744 5172 10
run_one A2 6970 5373 10
run_one B2 6200 5558 10
run_one C2 7744 5172 10
