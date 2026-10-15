#!/bin/bash
# B86：导出基线测量（beta2 前）—— 默认重编码路径
# 现状：保留原关键帧=开·吸附=关 → 全片重编码（libx264 照抄源码率）
set -u
cd /d/work/MeowZanting/PauseMeow || exit 1
OUT=开发工具/解码内耗时分析/run
V="测试集/通用-1.mp4"

echo "===== 默认重编码路径（CPU · 跟随源 · MP4 · 音频复制流）====="
T0=$(date +%s.%N)
./target/release/zanting-miao.exe --export "$V" --out b2_cpu_seq.mp4 > "$OUT/b86_seq.log" 2>&1
RC=$?
T1=$(date +%s.%N)
echo "  退出码: $RC"
awk "BEGIN{printf \"  墙钟总: %.1f s\n\", $T1-$T0}"
echo "--- 日志尾部 ---"
tail -45 "$OUT/b86_seq.log"
echo "--- 产物 ---"
ls -la "测试集/b2_cpu_seq.mp4" 2>/dev/null || echo "  （无产物）"
