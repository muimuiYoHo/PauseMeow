#!/bin/bash
# B69：三配置同窗口交错——SL（纯 CPU 默认）/ NOSL（纯 CPU 同基线）/ MIX（混合，禁 SL）
# 目的：(a) 量化 SL 的真实成本（同窗口，消窗口漂移）
#       (b) 混合相对「默认 SL 配置」与「同基线 NOSL」的净收益
cd /d/work/MeowZanting/PauseMeow || exit 1
BIN=./target/release/zanting-miao.exe
GPU="D:/ProgramData/ffmpeg_mui/build/ffmpeg.exe"
V="测试集/通用-1.mp4"
OUT=开发工具/解码内耗时分析/run

run() {
  local tag=$1; shift
  local t0=$(date +%s.%N)
  "$@" > "$OUT/b69_$tag.out" 2>&1
  local t1=$(date +%s.%N)
  local ms=$(grep -m1 "耗时      :" "$OUT/b69_$tag.out" | sed 's/.*: //')
  local fps=$(grep -m1 "吞吐" "$OUT/b69_$tag.out" | sed 's/.*: //')
  echo "  [$tag] $ms / $fps   墙钟 $(awk "BEGIN{printf \"%.2f s\", $t1-$t0}")"
}

for r in 1 2; do
  echo "===== 轮 $r ====="
  run "SL_r${r}"   "$BIN" --bench "$V" --cthreads 32 --seg 4
  run "NOSL_r${r}" "$BIN" --bench "$V" --cthreads 32 --seg 4 --noskip
  run "MIX_r${r}"  env ZT_GPUFFMPEG="$GPU" "$BIN" --bench "$V" --cthreads 32 --seg 4 --gpu-seg 1
  sleep 2
done

echo
echo "===== 判定一致性抽查（SL / NOSL / MIX 各轮）====="
for t in SL_r1 NOSL_r1 MIX_r1 SL_r2 NOSL_r2 MIX_r2; do
  echo "  [$t] $(grep -E '暂停段|确定误删' "$OUT/b69_$t.out" | tr '\n' ' ')"
done
