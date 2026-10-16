#!/bin/bash
# B99：CPU 导出优化验收（preset faster + 4 路并行）—— 正确性 + 性能
# 对照：B97 旧基线（medium 串行）141.3 / 141.6 s · 6.5× · 7.3%
set -u
cd /d/work/MeowZanting/PauseMeow || exit 1
BIN=./target/release/zanting-miao.exe
CAT=/d/work/MeowZanting/cat-ffmpeg/ffmpeg.exe
V=测试集/通用-1.mp4
T=开发工具/解码内耗时分析/run/b99
ROOT=D:/work/MeowZanting/PauseMeow
mkdir -p "$T"

for i in 1 2; do
  rm -f "$ROOT/$T/out$i.mp4"
  a=$(date +%s)
  "$BIN" --export "$V" --out "$ROOT/$T/out$i.mp4" --no-copy > "$T/log$i.log" 2>&1
  rc=$?
  b=$(date +%s)
  echo "==== 第 $i 轮（退出码 $rc；墙钟 $((b - a))s 含分析）===="
  grep -m1 "用时    :" "$T/log$i.log" | sed 's/^ *//'
  grep -m1 "× 实时" "$T/log$i.log" | sed 's/^/  /'
  grep -m1 "导出并行" "$T/log$i.log" | sed 's/^ *//'
  n=$("$CAT" -hide_banner -nostdin -i "$ROOT/$T/out$i.mp4" -map 0:v -c copy -f null - 2>&1 | tail -1 | grep -oE "frame=[ ]*[0-9]+" | grep -oE "[0-9]+")
  echo "  产物帧数: $n（期望 27594）"
  "$CAT" -hide_banner -i "$ROOT/$T/out$i.mp4" 2>&1 | grep -E "Duration|Stream" | head -3 | sed 's/^/  /'
  ls -la "$ROOT/$T/out$i.mp4" | awk '{printf "  体积: %.1f MB\n", $5/1048576}'
  echo ""
done

echo "==== 对照：B97 旧基线（同日不同会话，含漂移 ±8%）===="
echo "  CPU medium 串行: 141.3 / 141.6 s · 6.5× · 帧效率 7.3%"
echo "==== B99 完成 ===="
