#!/bin/bash
# ffmpeg 解码标定实验 —— 2026-10-13 夜，PauseMeow 分析侧解码瓶颈调查
#
# 口径：全片 28432 帧 · 测试集/通用-1.mp4 · 与生产链完全同参
#       （-skip_loop_filter all + VF_合并 滤镜链 → rawvideo gray 150000B/帧）
# 目的：定位「单进程 32T 1756 fps < 4进程×8T 2285 fps」的原因，找定制优化空间
#
#   PASS1 单进程线程曲线（1→64）：单进程扩展极限
#   PASS2 多进程组合（P×T 网格，含超订）：最优配比
#   PASS3 裸解码 vs 带滤镜 vs 带输出：三层成本分离
#   PASS4 slice 线程与核显（d3d11va）探针
set -u
cd /d/work/MeowZanting/PauseMeow
FF=D:/work/MeowZanting/cat-ffmpeg/ffmpeg.exe
V="测试集/通用-1.mp4"
VF='split[a][b];[a]format=yuv420p,scale=400:225:flags=area,format=gray[a1];[b]format=yuv420p,crop=360:150:1560:0,format=gray[b1];[b1]pad=400:150:0:0[b2];[a1][b2]vstack'
D="开发工具/ffmpeg解码调查"
mkdir -p "$D"
LOG="$D/标定_log.txt"

say() { echo "$@" | tee -a "$LOG"; }

# 单进程：N 线程 · 带滤镜链 · 全片 → NUL
one() {
  local N=$1
  local t0=$(date +%s.%N)
  local bench
  bench=$($FF -hide_banner -nostdin -skip_loop_filter all -threads "$N" -i "$V" \
      -vf "$VF" -f rawvideo -pix_fmt gray NUL -benchmark 2>&1 | grep "bench: utime")
  local t1=$(date +%s.%N)
  local wall=$(awk "BEGIN{printf \"%.2f\", $t1 - $t0}")
  say "单进程 N=$N | ${bench:-（无 bench）} | 墙钟 ${wall}s | 吞吐 $(awk "BEGIN{printf \"%d\", 28432 / $wall}") fps"
}

# 多进程：P 进程 × T 线程 · 全片按帧切分（-ss）→ NUL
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

say "======== 开始 $(date '+%m-%d %H:%M:%S') · 逻辑核 $(nproc) ========"

# ─── PASS1 单进程线程曲线 ───
say "--- PASS1 单进程线程曲线（带滤镜链 · 全片）---"
sleep 5
one 8 ; sleep 15   # 热身 + 漂移基准 ①
for N in 1 2 4 16 24 32 48 64; do
  one "$N"; sleep 15
done
one 8 ; sleep 15   # 漂移基准 ②

# ─── PASS2 多进程组合 ───
say "--- PASS2 多进程组合（全片切分 · 与段版同法）---"
for C in "2 16" "3 10" "4 8" "4 12" "4 16" "6 5" "8 4" "8 8"; do
  multiproc $C; sleep 12
done

# ─── PASS3 裸解码 / 滤镜 / 输出 三层对照 ───
say "--- PASS3 三层对照（-f null = 丢弃输出）---"
for N in 4 8 16 32; do
  b1=$($FF -hide_banner -nostdin -skip_loop_filter all -threads "$N" -i "$V" \
      -f null - -benchmark 2>&1 | grep "bench: utime")
  say "裸解码   N=$N | ${b1:-（无）}"
  b2=$($FF -hide_banner -nostdin -skip_loop_filter all -threads "$N" -i "$V" -vf "$VF" \
      -f null - -benchmark 2>&1 | grep "bench: utime")
  say "解码+滤镜 N=$N | ${b2:-（无）}"
  sleep 12
done

# ─── PASS4 slice 与硬件探针 ───
say "--- PASS4 slice 线程与核显探针 ---"
b=$($FF -hide_banner -nostdin -skip_loop_filter all -thread_type slice -threads 8 -i "$V" \
    -f null - -benchmark 2>&1 | grep -E "bench: utime|rror" | head -2)
say "slice线程 N=8 | ${b:-（无）}"
sleep 10
b=$($FF -hide_banner -nostdin -hwaccel d3d11va -i "$V" -f null - -benchmark 2>&1 | grep -E "bench: utime|rror" | head -2)
say "d3d11va 裸解码 | ${b:-（无）}"
sleep 10
b=$($FF -hide_banner -nostdin -hwaccel d3d11va -i "$V" -vf "$VF" -f rawvideo -pix_fmt gray NUL -benchmark 2>&1 | grep -E "bench: utime|rror" | head -2)
say "d3d11va 全链 | ${b:-（无）}"

say "======== 结束 $(date '+%m-%d %H:%M:%S') ========"
