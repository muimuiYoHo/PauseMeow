#!/bin/bash
# B71：Rust 生产链段数曲线（纯 CPU）——「3 段发现」（2026-10-15 下午）
#
# 背景：B62（CLI 侧）曾示 3 段×21T（9.85s）快于 4 段；Rust 生产链从未测过 --seg 3。
# 补测（当前窗口，SL 默认，Rust 交错）：
#   2 段×32T 10341/10514 · 3 段×21T 10357/10276 · 4 段×16T 10618/10589
#   → 3 段（或 2 段）稳定优于 4 段 ~0.3s；机理 = 段数↓ → 进程竞争↓ → 每段更快。
# 正确性：3 段（非SL）CSV 与基线逐字节 ✓；判定 11段/838帧/误删0 ✓。
cd /d/work/MeowZanting/PauseMeow || exit 1
BIN=./target/release/zanting-miao.exe
V="测试集/通用-1.mp4"
for r in 1 2; do
  echo "===== 轮 $r ====="
  for SEG in 2 3 4; do
    echo -n "  ${SEG}段: "
    $BIN --bench "$V" --cthreads 32 --seg $SEG 2>&1 | grep "耗时      :" | sed 's/.*: //;s/（.*//'
    sleep 2
  done
done
echo "== 正确性（3 段 非SL CSV 对照）=="
$BIN --bench "$V" --cthreads 32 --seg 3 --noskip >/dev/null 2>&1
cp rust_bench.csv 开发工具/解码内耗时分析/run/b71_seg3_noskip.csv
cmp -s 开发工具/解码内耗时分析/run/b71_seg3_noskip.csv 开发工具/解码内耗时分析/run/b68_cpu.csv \
  && echo "  ✓ 逐字节一致" || echo "  ✗ 有差异"
