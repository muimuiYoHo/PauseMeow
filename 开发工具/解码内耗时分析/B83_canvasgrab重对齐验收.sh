#!/bin/bash
# B83：canvasgrab 重对齐 ffmpeg_mui（9.0.2 参数化常数）后的验收
# 验收目标：canvasgrab（GPU）== mui CPU 全链（两段 × 300 帧，逐字节）
# 对照：旧金标（cat-acc）应「有已知差异」——证明常数生效
set -u
cd /d/work/MeowZanting/PauseMeow || exit 1
MUI=/d/ProgramData/ffmpeg_mui/build_min/ffmpeg.exe
V="测试集/通用-1.mp4"
OUT=开发工具/解码内耗时分析/run
PY=/d/ProgramData/py3.12.10/python.exe
VF='split[a][b];[a]format=yuv420p,scale=400:225:flags=area+accurate_rnd,format=gray[a1];[b]format=yuv420p,crop=360:150:1560:0,format=gray[b1];[b1]pad=400:150:0:0[b2];[a1][b2]vstack'

for spec in "0 r1 300 golden300_mui" "236.433333 r2 300 golden236_mui"; do
  set -- $spec; SS=$1; TAG=$2; N=$3; G=$4
  "$MUI" -y -hide_banner -loglevel error -nostdin -threads 16 -ss "$SS" -i "$V" -frames:v "$N" -vf "$VF" -f rawvideo -pix_fmt gray "$OUT/${G}.raw"
  "$MUI" -y -hide_banner -loglevel error -nostdin -hwaccel cuda -hwaccel_output_format cuda -ss "$SS" -i "$V" -frames:v "$N" -vf canvasgrab -f rawvideo -pix_fmt gray "$OUT/cg_${TAG}_realign.raw"
  if cmp "$OUT/${G}.raw" "$OUT/cg_${TAG}_realign.raw"; then
    echo "  [$TAG] ✓✓✓ 逐字节一致（canvasgrab == mui CPU 全链）"
  else
    echo "  [$TAG] ✗ 有差异："
    "$PY" 开发工具/解码内耗时分析/diff计数.py "$OUT/${G}.raw" "$OUT/cg_${TAG}_realign.raw" 150000 | head -6
  fi
done

echo
echo "== 与 cat-acc 旧金标对照（预期「有差异」——证明常数已生效）=="
if cmp -s "$OUT/cg_r1_realign.raw" "$OUT/golden300_acc.raw"; then
  echo "  ⚠ 与 cat 旧金标仍逐字节一致（意外！核对常数/构建是否生效）"
else
  echo "  ✓ 与 cat 旧金标有差异（预期：已重对齐到 mui 语义）"
fi

echo
echo "== 速度烟雾（6200 帧独跑）=="
T0=$(date +%s.%N)
"$MUI" -y -hide_banner -nostats -benchmark -nostdin -hwaccel cuda -hwaccel_output_format cuda -i "$V" -frames:v 6200 -vf canvasgrab -f rawvideo -pix_fmt gray NUL > /dev/null 2>"$OUT/b83_speed.log"
T1=$(date +%s.%N)
awk "BEGIN{printf \"  canvasgrab 独跑 6200 帧 %6.2f s（%.0f fps）\n\", $T1-$T0, 6200/($T1-$T0)}"
