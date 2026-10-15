#!/bin/bash
# B26: 读算分离 A/B —— old.exe（串行读，BufReader）vs new.exe（reader 线程 + 有界队列）
# 交错 ×2 轮；检查正确性（CSV vs 基线 ab_cat1）
cd /d/work/MeowZanting/PauseMeow || exit 1
OUT=开发工具/解码内耗时分析/run
mkdir -p "$OUT"

run_one() { # $1 标签 $2 exe
  echo "########## $1 ##########"
  ZT_TIMELINE=1 "$2" --bench 测试集/通用-1.mp4 --cthreads 32 --seg 4 > "$OUT/b26_$1.out" 2>&1
  grep -E "段S=|bench:|耗时|吞吐|暂停段|确定误删" "$OUT/b26_$1.out" | sed 's/^/  /'
  cp rust_bench.csv "$OUT/b26_$1.csv"
  sleep 5
}

for r in 1 2; do
  run_one "old$r" ./target/release/zanting-miao.old.exe
  run_one "new$r" ./target/release/zanting-miao.exe
done

echo "== CSV 一致性（基线 = ab_cat1，已知正确）=="
for t in old1 old2 new1 new2; do
  if cmp -s "$OUT/ab_cat1.csv" "$OUT/b26_$t.csv"; then
    echo "  基线 vs $t: 逐字节一致"
  else
    echo "  基线 vs $t: 有差异！"
  fi
done
