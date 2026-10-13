#!/bin/bash
# 补充实验：关键组合交错重测（对抗时段波动）+ 内存带宽峰值 + d3d11va 溯源
# 2026-10-13 夜 · 承接 标定.sh
set -u
cd /d/work/MeowZanting/PauseMeow
FF=D:/work/MeowZanting/cat-ffmpeg/ffmpeg.exe
V="测试集/通用-1.mp4"
VF='split[a][b];[a]format=yuv420p,scale=400:225:flags=area,format=gray[a1];[b]format=yuv420p,crop=360:150:1560:0,format=gray[b1];[b1]pad=400:150:0:0[b2];[a1][b2]vstack'
LOG="开发工具/ffmpeg解码调查/补充_log.txt"
say() { echo "$@" | tee -a "$LOG"; }

multiproc() {
  local P=$1 T=$2
  local total=28432 seg=$(( 28432 / P ))
  local t0=$(date +%s.%N)
  for i in $(seq 0 $((P-1))); do
    local start=$((i * seg))
    local cnt=$((seg + 8))
    if [ "$i" -eq $((P-1)) ]; then cnt=$((total - start + 8)); fi
    local ss=$(awk "BEGIN{printf \"%.6f\", $start / 30}")
    if [ "$i" -eq 0 ]; then
      $FF -hide_banner -nostdin -loglevel error -skip_loop_filter all -threads "$T" -i "$V" \
          -frames:v "$cnt" -vf "$VF" -f rawvideo -pix_fmt gray NUL &
    else
      $FF -hide_banner -nostdin -loglevel error -skip_loop_filter all -threads "$T" -ss "$ss" -i "$V" \
          -frames:v "$cnt" -vf "$VF" -f rawvideo -pix_fmt gray NUL &
    fi
  done
  wait
  local t1=$(date +%s.%N)
  local wall=$(awk "BEGIN{printf \"%.2f\", $t1 - $t0}")
  say "多进程 P=$P × T=$T | 墙钟 ${wall}s | 吞吐 $(awk "BEGIN{printf \"%d\", 28432 / $wall}") fps"
}

say "======== 补充实验 $(date '+%m-%d %H:%M:%S') ========"
say "--- 交错重测 ×2 轮（拉丁方顺序）---"
for round in 1 2; do
  say "轮次 $round："
  multiproc 4 8 ; sleep 8
  multiproc 8 8 ; sleep 8
  multiproc 4 16; sleep 8
  multiproc 16 4; sleep 8
done

say "--- 内存带宽峰值（numpy）---"
D:/ProgramData/py3.12.10/python.exe - <<'PYEOF' 2>&1 | tee -a "$LOG"
import numpy as np, time, threading
n = 256 << 20  # 256 MB
a = np.ones(n, dtype=np.uint8)
b = np.empty_like(a)
np.copyto(b, a)
# 单线程拷贝（双向流量）
t0 = time.perf_counter(); r = 8
for _ in range(r): np.copyto(b, a)
t1 = time.perf_counter()
print(f"单线程拷贝（读+写双向）: {2*n*r/(t1-t0)/1e9:.1f} GB/s")
# 单线程只读（np.sum 全数组，近似读带宽）
t0 = time.perf_counter(); r = 8
for _ in range(r): a.sum()
t1 = time.perf_counter()
print(f"单线程只读（sum）: {n*r/(t1-t0)/1e9:.1f} GB/s")
# 多线程拷贝（8 线程分块）
def chunk_copy(ai, bi, lo, hi):
    for _ in range(6): bi[lo:hi] = ai[lo:hi]
threads = []
t0 = time.perf_counter()
step = n // 8
for k in range(8):
    th = threading.Thread(target=chunk_copy, args=(a, b, k*step, (k+1)*step))
    th.start(); threads.append(th)
for th in threads: th.join()
t1 = time.perf_counter()
print(f"8线程拷贝（读+写双向）: {2*n*6/(t1-t0)/1e9:.1f} GB/s")
PYEOF
sleep 5

say "--- d3d11va 设备溯源 ---"
say "可用硬件加速器: $($FF -hide_banner -hwaccels 2>&1 | tr '\n' ' ')"
b=$($FF -v verbose -hide_banner -nostdin -hwaccel d3d11va -i "$V" -frames:v 60 -f null - 2>&1 | grep -iE "adapter|device|d3d11|d3d|intel|nvidia|amd|render" | head -6)
say "d3d11va 设备信息：${b:-（无相关行）}"
say "======== 结束 $(date '+%m-%d %H:%M:%S') ========"
