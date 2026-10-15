#!/bin/bash
# B81：混合模式（mui 主引擎 + canvasgrab GPU 段）字节差异复现 —— 「对齐前」测量
# 背景：canvasgrab 的 range 常数当年对齐的是 cat（7.1），而 mui 主引擎的 CPU 链
#       是 9.0.2 语义 → 混合模式下 CPU 段与 GPU 段之间残留 ±1 级差异。
# 本脚本：复现该差异（CSV 存证 + 确定性 + 引擎诊断），供对齐后对比。
set -u
cd /d/work/MeowZanting/PauseMeow || exit 1
OUT=开发工具/解码内耗时分析/run
V="测试集/通用-1.mp4"

echo "=== 轮1（CSV 存证）==="
./target/release/zanting-miao.exe --bench "$V" --cthreads 32 --seg 4 --gpu-seg 1 > /tmp/b81_r1.out 2>&1
grep -E "耗时      :|吞吐|暂停段|拟删除|确定误删" /tmp/b81_r1.out
cp rust_bench.csv "$OUT/b81_mix1.csv"
sleep 2

echo
echo "=== 轮2（确定性复测）==="
./target/release/zanting-miao.exe --bench "$V" --cthreads 32 --seg 4 --gpu-seg 1 > /tmp/b81_r2.out 2>&1
grep -E "耗时      :|吞吐|暂停段|拟删除|确定误删" /tmp/b81_r2.out
cp rust_bench.csv "$OUT/b81_mix2.csv"
if cmp -s "$OUT/b81_mix1.csv" "$OUT/b81_mix2.csv"; then
  echo "  ✓ 两轮 CSV 逐字节一致（确定性）"
else
  echo "  ✗ 两轮 CSV 不同！"
fi
sleep 2

echo
echo "=== 轮3（引擎诊断 ZT_SEGDIAG）==="
ZT_SEGDIAG=1 ./target/release/zanting-miao.exe --bench "$V" --cthreads 32 --seg 4 --gpu-seg 1 > /tmp/b81_diag.out 2> /tmp/b81_diag.err

echo "--- SPAWN 段0（应为 mui CPU 链）---"
grep "SPAWN" /tmp/b81_diag.err | head -1
echo "--- SPAWN 段3（应为 canvasgrab）---"
grep "SPAWN" /tmp/b81_diag.err | tail -1
echo "=== B81 完成 ==="
