#!/bin/bash
# B84：重对齐后的混合复测 —— 预期：混合 == 纯 mui 逐字节（CSV），判定不变
set -u
cd /d/work/MeowZanting/PauseMeow || exit 1
OUT=开发工具/解码内耗时分析/run
V="测试集/通用-1.mp4"

echo "=== 混合 ×2（重对齐后）==="
for R in 1 2; do
  ./target/release/zanting-miao.exe --bench "$V" --cthreads 32 --seg 4 --gpu-seg 1 > /tmp/b84_r$R.out 2>&1
  grep -E "耗时      :|吞吐|暂停段|拟删除|确定误删" /tmp/b84_r$R.out
  cp rust_bench.csv "$OUT/b84_mix$R.csv"
  sleep 2
done
cmp -s "$OUT/b84_mix1.csv" "$OUT/b84_mix2.csv" && echo "  两轮确定 ✓" || echo "  两轮不同！"

echo
echo "=== 混合 vs 纯 mui（b80_mui_noskip.csv）==="
if cmp -s "$OUT/b84_mix1.csv" "$OUT/b80_mui_noskip.csv"; then
  echo "  ✓✓✓ 逐字节一致（混合 == 纯 mui —— 跨段同源达成）"
else
  echo "  ✗ 有差异："
  /d/ProgramData/py3.12.10/python.exe - <<'PYEOF'
import numpy as np
R='开发工具/解码内耗时分析/run/'
a=np.loadtxt(R+'b80_mui_noskip.csv',delimiter=',',skiprows=1)
b=np.loadtxt(R+'b84_mix1.csv',delimiter=',',skiprows=1)
rows=np.where((a!=b).any(axis=1))[0]
print('  差异行:', len(rows), ' 范围(1based):', (int(rows.min())+2 if len(rows) else '-'), '~', (int(rows.max())+2 if len(rows) else '-'))
print('  列分布:', (a!=b).sum(axis=0).tolist())
PYEOF
fi

echo
echo "=== 纯 mui 回归（应 == b80_mui_noskip.csv）==="
./target/release/zanting-miao.exe --bench "$V" --cthreads 32 --seg 4 --noskip > /tmp/b84_pure.out 2>&1
grep -E "耗时      :|暂停段" /tmp/b84_pure.out
cp rust_bench.csv "$OUT/b84_pure.csv"
cmp -s "$OUT/b84_pure.csv" "$OUT/b80_mui_noskip.csv" && echo "  ✓ 纯 mui 路径未受影响（逐字节）" || echo "  ✗ 纯 mui 路径变化！"
