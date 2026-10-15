#!/usr/bin/env bash
# B77：收纳目录发现链验收 —— ①新位置零配置混合 ②旧位置兼容 ③只留一个
set -u
cd /d/work/MeowZanting/PauseMeow || exit 1
DEPS="target/release/喵干活的依赖"
OUT=开发工具/解码内耗时分析/run
V="测试集/通用-1.mp4"
mkdir -p /d/ffcmp/b77

echo "=== 场景A：新位置（收纳目录）+ 零配置混合（不带任何 env）==="
ls -la "$DEPS/ffmpeg_mui.exe" | awk '{print "  文件:", $5, "字节", $9}'
./target/release/zanting-miao.exe --bench "$V" --cthreads 32 --seg 4 --gpu-seg 1 > /tmp/b77_a.out 2>&1
grep -E "GPU 混合|耗时      :|吞吐|暂停段|拟删除|确定误删" /tmp/b77_a.out | sed 's/^/  /'
cp rust_bench.csv "$OUT/b77_mix_a.csv"
if cmp -s "$OUT/b77_mix_a.csv" "$OUT/b68_cpu.csv"; then
  echo "  ✓ CSV == b68 基线（逐字节一致）"
else
  echo "  ✗ CSV 有差异！"
fi

echo
echo "=== 场景B：旧位置兼容（新位置移走 → 旧位置放回）==="
mv "$DEPS/ffmpeg_mui.exe" /d/ffcmp/b77/new.exe
cp /d/ffcmp/ffmpeg_mui_old.exe target/release/ffmpeg_mui.exe
ls -la target/release/ffmpeg_mui.exe | awk '{print "  旧位置文件:", $5, "字节"}'
sleep 3
./target/release/zanting-miao.exe --bench "$V" --cthreads 32 --seg 4 --gpu-seg 1 > /tmp/b77_b.out 2>&1
grep -E "GPU 混合|耗时      :|吞吐|暂停段|确定误删" /tmp/b77_b.out | sed 's/^/  /'
cp rust_bench.csv "$OUT/b77_mix_b.csv"
if cmp -s "$OUT/b77_mix_b.csv" "$OUT/b68_cpu.csv"; then
  echo "  ✓ CSV == b68 基线（旧位置发现链完好）"
else
  echo "  ✗ CSV 有差异！"
fi

echo
echo "=== 场景C：恢复「只留一个」（新位置放回；旧位置文件移去备份）==="
mv /d/ffcmp/b77/new.exe "$DEPS/ffmpeg_mui.exe"
mv target/release/ffmpeg_mui.exe /d/ffcmp/b77/old_removed.exe
echo "  收纳目录: $(ls "$DEPS" | tr '\n' ' ')"
echo "  exe 旁 ffmpeg_mui: $(ls target/release/ffmpeg_mui.exe 2>/dev/null || echo '（已无，符合「只留一个」）')"
