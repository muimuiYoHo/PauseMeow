#!/bin/bash
# B30: canvas（单下载+2 overlay）在 CPU 负载 {0,2,4} 下的速度 —— 与 B29 的 OptA 对照
# 目的：更精简的链是否对「混合干扰」更免疫？（决定「专用 CUDA 内核」投不投）
# 口径与 B29 完全一致：GPU 6200 帧；CPU 链 = 生产同款（skip_lf+16T+合并链→NUL）
cd /d/work/MeowZanting/PauseMeow || exit 1
MUI=/d/ProgramData/ffmpeg_mui/build/ffmpeg.exe
V="测试集/通用-1.mp4"
FC_CANVAS='[0:v]format=nv12,hwupload_cuda[pad];[1:v]split[a][b];[a]scale_cuda=400:225:interp_algo=area[asc];[pad][asc]overlay_cuda=x=0:y=0[p1];[p1][b]overlay_cuda=x=-1560:y=225:shortest=1,hwdownload,format=nv12,format=gray[outv]'
CUR='split[a][b];[a]format=yuv420p,scale=400:225:flags=area,format=gray[a1];[b]format=yuv420p,crop=360:150:1560:0,format=gray[b1];[b1]pad=400:150:0:0[b2];[a1][b2]vstack'
OUT=开发工具/解码内耗时分析/run
mkdir -p "$OUT"

launch_cpu() {
  local n=$1 per k ss nf
  per=$(( 28432 / n ))
  for k in $(seq 0 $((n-1))); do
    if [ "$k" = "0" ]; then ss="0"; else ss=$(awk "BEGIN{printf \"%.6f\", $k*$per/30}"); fi
    if [ "$k" = "$((n-1))" ]; then nf=$(( 28432 - k*per + 8 )); else nf=$per; fi
    "$MUI" -y -hide_banner -loglevel error -nostdin -skip_loop_filter all -threads 16 -ss "$ss" -i "$V" -frames:v "$nf" -vf "$CUR" -f rawvideo -pix_fmt gray NUL > /dev/null 2>&1 &
  done
}

gpu_canvas() {
  "$MUI" -y -hide_banner -nostats -benchmark -nostdin -f lavfi -i "color=black:s=400x375:r=30" -hwaccel cuda -hwaccel_output_format cuda -i "$V" -frames:v "$1" -filter_complex "$FC_CANVAS" -map "[outv]" -f rawvideo -pix_fmt gray NUL > /dev/null 2>"$2"
}

bench_of() { grep -h "bench: utime" "$1" 2>/dev/null | tail -1 | sed 's/^/      /'; }

echo "======== B30 canvas 敏感性（×2 轮；OptA 对照见 B29：独跑 850~868 · C2 711~713 · C4 469~476）========"
for r in 1 2; do
  echo "──────── 轮 $r ────────"

  T0=$(date +%s.%N); gpu_canvas 6200 "$OUT/b30_canvas_solo_r$r.log"; T1=$(date +%s.%N)
  awk "BEGIN{printf \"  [CV_solo] canvas 独跑 6200 帧 %6.2f s（%.0f fps）\n\", $T1-$T0, 6200/($T1-$T0)}"
  bench_of "$OUT/b30_canvas_solo_r$r.log"

  T0=$(date +%s.%N); launch_cpu 2; gpu_canvas 6200 "$OUT/b30_canvas_c2_r$r.log" & GP=$!
  wait $GP; TG=$(date +%s.%N); wait; TC=$(date +%s.%N)
  awk "BEGIN{printf \"  [CV+C2  ] canvas %6.2f s（%.0f fps）· CPU×2 批次 %6.2f s\n\", $TG-$T0, 6200/($TG-$T0), $TC-$T0}"
  bench_of "$OUT/b30_canvas_c2_r$r.log"

  T0=$(date +%s.%N); launch_cpu 4; gpu_canvas 6200 "$OUT/b30_canvas_c4_r$r.log" & GP=$!
  wait $GP; TG=$(date +%s.%N); wait; TC=$(date +%s.%N)
  awk "BEGIN{printf \"  [CV+C4  ] canvas %6.2f s（%.0f fps）· CPU×4 批次 %6.2f s\n\", $TG-$T0, 6200/($TG-$T0), $TC-$T0}"
  bench_of "$OUT/b30_canvas_c4_r$r.log"

  sleep 6
done
echo "======== 完成 ========"
