#!/bin/bash
# B29: 混合并发干扰隔离 —— GPU 链（OptA 6200 帧）在 CPU 负载 {0,2,4} 条链下的速度
# 目的：B20「对抗性拖拽（混合-13%）」 vs 好窗口「+12~14%」 的矛盾 → 干净的干扰系数曲线
# 组件（全 CLI，无 Rust）：GPU 链 = ffmpeg_mui OptA；CPU 链 = 生产同款（skip_lf+16T+合并链→NUL）
# 判读：eff_gpu = G_solo墙 / G_loaded墙；eff_cpu = C_solo墙 / C_loaded墙
cd /d/work/MeowZanting/PauseMeow || exit 1
MUI=/d/ProgramData/ffmpeg_mui/build/ffmpeg.exe
V="测试集/通用-1.mp4"
FC='[0:v]format=nv12,hwupload_cuda[pad];[1:v]split[a][b];[a]scale_cuda=400:225:interp_algo=area,hwdownload,format=nv12,setparams=range=pc,format=gray[a1];[pad][b]overlay_cuda=x=-1560:y=0:shortest=1,hwdownload,format=nv12,format=gray[b1];[b1]pad=400:150:0:0[b2];[a1][b2]vstack[outv]'
CUR='split[a][b];[a]format=yuv420p,scale=400:225:flags=area,format=gray[a1];[b]format=yuv420p,crop=360:150:1560:0,format=gray[b1];[b1]pad=400:150:0:0[b2];[a1][b2]vstack'
OUT=开发工具/解码内耗时分析/run
mkdir -p "$OUT"

launch_cpu() { # 后台起 $1 条全片链（生产同款）
  local n=$1 per k ss nf
  per=$(( 28432 / n ))
  for k in $(seq 0 $((n-1))); do
    if [ "$k" = "0" ]; then ss="0"; else ss=$(awk "BEGIN{printf \"%.6f\", $k*$per/30}"); fi
    if [ "$k" = "$((n-1))" ]; then nf=$(( 28432 - k*per + 8 )); else nf=$per; fi
    "$MUI" -y -hide_banner -loglevel error -nostdin -skip_loop_filter all -threads 16 -ss "$ss" -i "$V" -frames:v "$nf" -vf "$CUR" -f rawvideo -pix_fmt gray NUL > /dev/null 2>&1 &
  done
}

gpu_chain() { # $1=帧数 $2=日志（后台由调用方 &）
  "$MUI" -y -hide_banner -nostats -benchmark -nostdin -f lavfi -i "color=black:s=360x150:r=30" -hwaccel cuda -hwaccel_output_format cuda -i "$V" -frames:v "$1" -filter_complex "$FC" -map "[outv]" -f rawvideo -pix_fmt gray NUL > /dev/null 2>"$2"
}

bench_of() { grep -h "bench: utime" "$1" 2>/dev/null | tail -1 | sed 's/^/      /'; }

echo "======== B29 干扰隔离（每场景 ×2 轮）========"
for r in 1 2; do
  echo "──────── 轮 $r ────────"

  T0=$(date +%s.%N); launch_cpu 4; wait; T1=$(date +%s.%N)
  awk "BEGIN{printf \"  [C4_solo ] CPU×4 全片墙钟 %6.2f s（%.0f fps 合计）\n\", $T1-$T0, 28432/($T1-$T0)}"

  T0=$(date +%s.%N); gpu_chain 6200 "$OUT/b29_gpu_solo_r$r.log"; T1=$(date +%s.%N)
  awk "BEGIN{printf \"  [G_solo  ] GPU 6200 帧独跑墙钟 %6.2f s（%.0f fps）\n\", $T1-$T0, 6200/($T1-$T0)}"
  bench_of "$OUT/b29_gpu_solo_r$r.log"

  T0=$(date +%s.%N); launch_cpu 2; gpu_chain 6200 "$OUT/b29_gpu_c2_r$r.log" & GP=$!
  wait $GP; TG=$(date +%s.%N); wait; TC=$(date +%s.%N)
  awk "BEGIN{printf \"  [G+C2    ] GPU 墙钟 %6.2f s（%.0f fps）· CPU×2 批次墙钟 %6.2f s\n\", $TG-$T0, 6200/($TG-$T0), $TC-$T0}"
  bench_of "$OUT/b29_gpu_c2_r$r.log"

  T0=$(date +%s.%N); launch_cpu 4; gpu_chain 6200 "$OUT/b29_gpu_c4_r$r.log" & GP=$!
  wait $GP; TG=$(date +%s.%N); wait; TC=$(date +%s.%N)
  awk "BEGIN{printf \"  [G+C4    ] GPU 墙钟 %6.2f s（%.0f fps）· CPU×4 批次墙钟 %6.2f s\n\", $TG-$T0, 6200/($TG-$T0), $TC-$T0}"
  bench_of "$OUT/b29_gpu_c4_r$r.log"

  sleep 6
done
echo "======== 完成 ========"
