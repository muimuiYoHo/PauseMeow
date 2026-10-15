#!/bin/bash
# B72: min+canvasgrab（13.0MB 瘦身版）验收——两段逐字节 + 独跑速度
# 背景：build_min（--disable-everything 精确清单，CUDA 组件在列）接入 canvasgrab 后
# 体积 33.8MB → 13.0MB（-59.7%）。验收标准与 B57 相同：vs cat-acc 金标逐字节。
cd /d/work/MeowZanting/PauseMeow || exit 1
MUI=/d/ProgramData/ffmpeg_mui/build_min/ffmpeg.exe
V="测试集/通用-1.mp4"
OUT=开发工具/解码内耗时分析/run
PY=/d/ProgramData/py3.12.10/python.exe

echo "== R1: -ss 0 前 300 帧（vs cat-acc 金标）=="
"$MUI" -y -hide_banner -loglevel error -nostdin -hwaccel cuda -hwaccel_output_format cuda -i "$V" -frames:v 300 -vf canvasgrab -f rawvideo -pix_fmt gray "$OUT/minr1.raw"
if cmp "$OUT/minr1.raw" "$OUT/golden300_acc.raw"; then
  echo "  ✓✓✓ R1 全链逐字节一致！！"
else
  echo "  ✗ R1 有差异："
  "$PY" 开发工具/解码内耗时分析/diff计数.py "$OUT/minr1.raw" "$OUT/golden300_acc.raw" 150000 | head -6
fi

echo "== R2: -ss 236.433333 的 300 帧 =="
"$MUI" -y -hide_banner -loglevel error -nostdin -hwaccel cuda -hwaccel_output_format cuda -ss 236.433333 -i "$V" -frames:v 300 -vf canvasgrab -f rawvideo -pix_fmt gray "$OUT/minr2.raw"
if cmp "$OUT/minr2.raw" "$OUT/golden236_acc.raw"; then
  echo "  ✓✓✓ R2 全链逐字节一致！！（含 seek）"
else
  echo "  ✗ R2 有差异："
  "$PY" 开发工具/解码内耗时分析/diff计数.py "$OUT/minr2.raw" "$OUT/golden236_acc.raw" 150000 | head -6
fi

echo "== 独跑速度（6200 帧）=="
T0=$(date +%s.%N)
"$MUI" -y -hide_banner -nostats -benchmark -nostdin -hwaccel cuda -hwaccel_output_format cuda -i "$V" -frames:v 6200 -vf canvasgrab -f rawvideo -pix_fmt gray NUL > /dev/null 2>"$OUT/b72_speed.log"
T1=$(date +%s.%N)
awk "BEGIN{printf \"  canvasgrab 独跑 6200 帧 %6.2f s（%.0f fps）\n\", $T1-$T0, 6200/($T1-$T0)}"
