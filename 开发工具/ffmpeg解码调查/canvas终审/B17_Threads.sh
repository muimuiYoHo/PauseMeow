#!/bin/bash
# B17: CPU thread-count variants (less memory contention for GPU?)
MUI=/d/ProgramData/ffmpeg_mui/build/ffmpeg.exe
V="/d/work/MeowZanting/PauseMeow/测试集/通用-1.mp4"
FC='[0:v]format=nv12,hwupload_cuda[pad];[1:v]split[a][b];[a]scale_cuda=400:225:interp_algo=area,hwdownload,format=nv12,setparams=range=pc,format=gray[a1];[pad][b]overlay_cuda=x=-1560:y=0:shortest=1,hwdownload,format=nv12,format=gray[b1];[b1]pad=400:150:0:0[b2];[a1][b2]vstack[outv]'
CUR='split[a][b];[a]format=yuv420p,scale=400:225:flags=area,format=gray[a1];[b]format=yuv420p,crop=360:150:1560:0,format=gray[b1];[b1]pad=400:150:0:0[b2];[a1][b2]vstack'
cd /d/work/MeowZanting/PauseMeow || exit 1

run_one() {
  local label=$1 g=$2 nthr=$3 nseg=$4 cool=$5
  [ "$cool" -gt 0 ] && sleep "$cool"
  local per=$(( (28432 - g) / nseg ))
  local sss=()
  local i
  for i in $(seq 0 $(( nseg - 1 ))); do
    sss[$i]=$(awk "BEGIN{printf \"%.6f\", ($g+$i*$per)/30}")
  done
  T0=$(date +%s.%N)
  $MUI -y -hide_banner -nostdin -f lavfi -i "color=black:s=360x150:r=30" -hwaccel cuda -hwaccel_output_format cuda -i "$V" -frames:v $(( g + 8 )) -filter_complex "$FC" -map "[outv]" -f rawvideo -pix_fmt gray NUL >/dev/null 2>&1 &
  for i in $(seq 0 $(( nseg - 1 ))); do
    local start=$(( g + i * per ))
    local cnt=$per
    local left=$(( 28432 - start )); if [ "$left" -lt "$per" ]; then cnt=$(( left + 8 )); fi
    $MUI -y -hide_banner -nostdin -skip_loop_filter all -threads "$nthr" -ss "${sss[$i]}" -i "$V" -frames:v "$cnt" -vf "$CUR" -f rawvideo -pix_fmt gray NUL >/dev/null 2>&1 &
  done
  wait
  Tw=$(date +%s.%N)
  awk "BEGIN{printf \"  %s: G=%d cpu=%dx%d | TOTAL +%.2f s -> %.0f fps\n\", \"$label\", $g, $nseg, $nthr, $Tw-$T0, 28432/($Tw-$T0)}"
}

echo "===== B17 CPU thread variants ====="
run_one R1 5300 12 4 0
run_one R2 6200 12 4 8
run_one S1 5000 12 5 8
run_one S2 5000 16 5 8
run_one R1b 5300 12 4 8
run_one R2b 6200 12 4 8
run_one S1b 5000 12 5 8
run_one S2b 5000 16 5 8
