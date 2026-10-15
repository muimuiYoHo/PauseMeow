#!/bin/bash
# B57: range 常数修复后的 canvasgrab 终验（两段 × 全链逐字节）
# ⚠️ 已过时（2026-10-15 晚）：canvasgrab 已重对齐 ffmpeg_mui（19078/-39084288），
#    本脚本的 cat-acc 金标不再是验收目标 —— 现役验收见 B83（金标 = mui CPU 全链）。
cd /d/work/MeowZanting/PauseMeow || exit 1
MUI=/d/ProgramData/ffmpeg_mui/build/ffmpeg.exe
V="测试集/通用-1.mp4"
OUT=开发工具/解码内耗时分析/run
PY=/d/ProgramData/py3.12.10/python.exe

echo "== R1: -ss 0 前 300 帧 =="
"$MUI" -y -hide_banner -loglevel error -nostdin -hwaccel cuda -hwaccel_output_format cuda -i "$V" -frames:v 300 -vf canvasgrab -f rawvideo -pix_fmt gray "$OUT/cg300_fix.raw"
if cmp "$OUT/cg300_fix.raw" "$OUT/golden300_acc.raw"; then
  echo "  ✓✓✓ R1 全链逐字节一致！！（canvasgrab == cat accurate_rnd 金标）"
else
  echo "  ✗ R1 仍有差异："
  "$PY" 开发工具/解码内耗时分析/diff计数.py "$OUT/cg300_fix.raw" "$OUT/golden300_acc.raw" 150000 | head -6
fi

echo "== R2: -ss 236.433333 的 300 帧 =="
"$MUI" -y -hide_banner -loglevel error -nostdin -hwaccel cuda -hwaccel_output_format cuda -ss 236.433333 -i "$V" -frames:v 300 -vf canvasgrab -f rawvideo -pix_fmt gray "$OUT/cg236_fix.raw"
if cmp "$OUT/cg236_fix.raw" "$OUT/golden236_acc.raw"; then
  echo "  ✓✓✓ R2 全链逐字节一致！！（含 seek）"
else
  echo "  ✗ R2 仍有差异："
  "$PY" 开发工具/解码内耗时分析/diff计数.py "$OUT/cg236_fix.raw" "$OUT/golden236_acc.raw" 150000 | head -6
fi

echo "== 速度烟雾（6200 帧独跑，确保修复没伤性能）=="
T0=$(date +%s.%N)
"$MUI" -y -hide_banner -nostats -benchmark -nostdin -hwaccel cuda -hwaccel_output_format cuda -i "$V" -frames:v 6200 -vf canvasgrab -f rawvideo -pix_fmt gray NUL > /dev/null 2>"$OUT/b57_speed.log"
T1=$(date +%s.%N)
awk "BEGIN{printf \"  canvasgrab 独跑 6200 帧 %6.2f s（%.0f fps）\n\", $T1-$T0, 6200/($T1-$T0)}"
