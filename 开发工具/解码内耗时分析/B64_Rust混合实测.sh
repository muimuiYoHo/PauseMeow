#!/bin/bash
# B64: Rust 混合实测 —— 性能交错 A/B（×2 轮）+ 正确性（同基线 CPU vs 混合）
cd /d/work/MeowZanting/PauseMeow || exit 1
EXE=./target/release/zanting-miao.exe
V="测试集/通用-1.mp4"
GPU="D:/ProgramData/ffmpeg_mui/build/ffmpeg.exe"
OUT=开发工具/解码内耗时分析/run

echo "########## 性能交错 ×2 轮 ##########"
for r in 1 2; do
  for m in base mix; do
    if [ $m = base ]; then
      echo "--- 轮$r 基准（4C/16T/SL，生产现状）---"
      t0=$(date +%s.%N)
      "$EXE" --bench "$V" --cthreads 32 --seg 4 2>&1 | grep -E "耗时|吞吐|暂停段|拟删除|确定误删" | sed 's/^/  /'
      t1=$(date +%s.%N)
    else
      echo "--- 轮$r 混合（--gpu-seg 1：3C/21T/无SL + 1G）---"
      t0=$(date +%s.%N)
      ZT_GPUFFMPEG="$GPU" "$EXE" --bench "$V" --cthreads 32 --seg 4 --gpu-seg 1 2>&1 | grep -E "耗时|吞吐|暂停段|拟删除|确定误删|GPU 链|基线" | sed 's/^/  /'
      t1=$(date +%s.%N)
    fi
    awk "BEGIN{printf \"  墙钟: %.2f s\n\", $t1-$t0}"
    sleep 5
  done
done

echo "########## 正确性（同基线：CPU 非 SL vs 混合）##########"
"$EXE" --bench "$V" --cthreads 32 --seg 4 --noskip > "$OUT/b64_cpu_noskip.out" 2>&1
cp rust_bench.csv "$OUT/b64_cpu_noskip.csv"
ZT_GPUFFMPEG="$GPU" "$EXE" --bench "$V" --cthreads 32 --seg 4 --gpu-seg 1 > "$OUT/b64_mix.out" 2>&1
cp rust_bench.csv "$OUT/b64_mix.csv"
echo "== CPU 非 SL 判定 =="
grep -E "暂停段|拟删除|确定误删|帧数" "$OUT/b64_cpu_noskip.out" | sed 's/^/  /'
echo "== 混合判定 =="
grep -E "暂停段|拟删除|确定误删|帧数" "$OUT/b64_mix.out" | sed 's/^/  /'
echo "== CSV 对比 =="
if cmp "$OUT/b64_cpu_noskip.csv" "$OUT/b64_mix.csv"; then
  echo "  ✓✓✓ CSV 逐字节一致（同基线 CPU vs 混合）"
else
  echo "  ✗ CSV 有差异：" && cmp "$OUT/b64_cpu_noskip.csv" "$OUT/b64_mix.csv" | head -3
  wc -l "$OUT/b64_cpu_noskip.csv" "$OUT/b64_mix.csv"
fi
