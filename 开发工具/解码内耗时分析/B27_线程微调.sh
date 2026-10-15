#!/bin/bash
# B27: 段内线程微调 —— 超订系数 1.5×/2×/2.5×（ct24→12/段 · ct32→16/段 · ct40→20/段）
# 生产直测（--cthreads 走公式 N×2/段数），交错 ×2 轮；CSV vs 基线
cd /d/work/MeowZanting/PauseMeow || exit 1
OUT=开发工具/解码内耗时分析/run
mkdir -p "$OUT"

run_one() { # $1 标签 $2 cthreads
  echo "########## $1（--cthreads $2 → 每段 $(( $2 / 2 )) 线程）##########"
  ZT_TIMELINE=1 ./target/release/zanting-miao.exe --bench 测试集/通用-1.mp4 --cthreads "$2" --seg 4 > "$OUT/b27_$1.out" 2>&1
  grep -E "段拼接" "$OUT/b27_$1.out" | sed 's/^/  /'
  grep -E "耗时|吞吐|暂停段|确定误删" "$OUT/b27_$1.out" | sed 's/^/  /'
  grep "bench:" "$OUT/b27_$1.out" | sed 's/^/    /'
  cp rust_bench.csv "$OUT/b27_$1.csv"
  sleep 5
}

for r in 1 2; do
  run_one "ct24_r$r" 24
  run_one "ct32_r$r" 32
  run_one "ct40_r$r" 40
done

echo "== CSV 一致性（基线 = ab_cat1，已知正确）=="
for t in ct24_r1 ct24_r2 ct32_r1 ct32_r2 ct40_r1 ct40_r2; do
  if cmp -s "$OUT/ab_cat1.csv" "$OUT/b27_$t.csv"; then
    echo "  基线 vs $t: 逐字节一致"
  else
    echo "  基线 vs $t: 有差异！"
  fi
done
