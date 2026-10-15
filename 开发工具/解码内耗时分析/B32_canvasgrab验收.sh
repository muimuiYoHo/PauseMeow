#!/bin/bash
# B32: canvasgrab 验收
#  ① 滤镜注册检查
#  ② 逐字节：NVDEC（全滤波）链 == cat 全滤波链（注意：不能用 skip_lf 金标 —
#     NVDEC 不做 skip_loop_filter，两者像素基线不同）
#    R1: -ss 0 前 300 帧；R2: -ss 236.43 的 300 帧（顺带查 seek 一致性）
#  ③ 速度烟雾 6200 帧独跑（对照 B29/B30：OptA 850~868 / canvas 875~878）
cd /d/work/MeowZanting/PauseMeow || exit 1
MUI=/d/ProgramData/ffmpeg_mui/build/ffmpeg.exe
CAT=/d/work/MeowZanting/cat-ffmpeg/ffmpeg.exe
V="测试集/通用-1.mp4"
VF='split[a][b];[a]format=yuv420p,scale=400:225:flags=area,format=gray[a1];[b]format=yuv420p,crop=360:150:1560:0,format=gray[b1];[b1]pad=400:150:0:0[b2];[a1][b2]vstack'
OUT=开发工具/解码内耗时分析/run
PY=/d/ProgramData/py3.12.10/python.exe
mkdir -p "$OUT"

echo "== ① 滤镜注册检查 =="
"$MUI" -hide_banner -filters 2>/dev/null | grep canvasgrab || { echo "✗ canvasgrab 未注册"; exit 1; }

echo "== ② R1: -ss 0 前 300 帧 =="
"$CAT" -hide_banner -loglevel error -nostdin -threads 16 -i "$V" -frames:v 300 -vf "$VF" -f rawvideo -pix_fmt gray "$OUT/g0_nolfs.raw"
"$MUI" -y -hide_banner -loglevel error -nostdin -hwaccel cuda -hwaccel_output_format cuda -i "$V" -frames:v 300 -vf canvasgrab -f rawvideo -pix_fmt gray "$OUT/cg0_300.raw"
ls -la "$OUT/g0_nolfs.raw" "$OUT/cg0_300.raw"
if cmp "$OUT/cg0_300.raw" "$OUT/g0_nolfs.raw"; then
  echo "✓✓✓ R1 逐字节一致（canvasgrab == cat 全滤波链）"
else
  echo "✗ R1 有差异："
  "$PY" 开发工具/解码内耗时分析/diff计数.py "$OUT/cg0_300.raw" "$OUT/g0_nolfs.raw"
fi

echo "== ② R2: -ss 236.433333 的 300 帧（seek 一致性）=="
"$CAT" -hide_banner -loglevel error -nostdin -threads 16 -ss 236.433333 -i "$V" -frames:v 300 -vf "$VF" -f rawvideo -pix_fmt gray "$OUT/g236_nolfs.raw"
"$MUI" -y -hide_banner -loglevel error -nostdin -hwaccel cuda -hwaccel_output_format cuda -ss 236.433333 -i "$V" -frames:v 300 -vf canvasgrab -f rawvideo -pix_fmt gray "$OUT/cg236_300.raw"
if cmp "$OUT/cg236_300.raw" "$OUT/g236_nolfs.raw"; then
  echo "✓✓✓ R2 逐字节一致（含 seek）"
else
  echo "✗ R2 有差异："
  "$PY" 开发工具/解码内耗时分析/diff计数.py "$OUT/cg236_300.raw" "$OUT/g236_nolfs.raw"
fi

echo "== ② R3: 与 skip_lf 金标（golden300.raw）的预期差异量（应为一堆 ±小值，非错位）=="
if [ -f "$OUT/golden300.raw" ]; then
  "$PY" 开发工具/解码内耗时分析/diff计数.py "$OUT/cg236_300.raw" "$OUT/golden300.raw" | head -8
else
  echo "  （golden300.raw 不在，跳过）"
fi

echo "== ③ 速度烟雾（6200 帧独跑）=="
T0=$(date +%s.%N)
"$MUI" -y -hide_banner -nostats -benchmark -nostdin -hwaccel cuda -hwaccel_output_format cuda -i "$V" -frames:v 6200 -vf canvasgrab -f rawvideo -pix_fmt gray NUL > /dev/null 2>"$OUT/b32_speed.log"
T1=$(date +%s.%N)
awk "BEGIN{printf \"  canvasgrab 独跑 6200 帧 %6.2f s（%.0f fps）\n\", $T1-$T0, 6200/($T1-$T0)}"
grep "bench: utime" "$OUT/b32_speed.log" | tail -1
