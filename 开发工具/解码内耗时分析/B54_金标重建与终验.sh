#!/bin/bash
# B54: 金标重建（accurate_rnd 语义）+ canvasgrab 终验
#   依据 B53：cat 默认 = MMX vfilter 近似链；accurate_rnd = C 精确数学（== 我们的复刻）
#   R1: -ss 0 前 300 帧；R2: -ss 236.433333 的 300 帧
cd /d/work/MeowZanting/PauseMeow || exit 1
CAT=/d/work/MeowZanting/cat-ffmpeg/ffmpeg.exe
MUI=/d/ProgramData/ffmpeg_mui/build/ffmpeg.exe
V="测试集/通用-1.mp4"
OUT=开发工具/解码内耗时分析/run
VF_ACC='split[a][b];[a]format=yuv420p,scale=400:225:flags=area+accurate_rnd,format=gray[a1];[b]format=yuv420p,crop=360:150:1560:0,format=gray[b1];[b1]pad=400:150:0:0[b2];[a1][b2]vstack'

echo "== R1: -ss 0 前 300 帧 =="
"$CAT" -hide_banner -loglevel error -nostdin -threads 16 -i "$V" -frames:v 300 -vf "$VF_ACC" -f rawvideo -pix_fmt gray "$OUT/golden300_acc.raw"
"$MUI" -y -hide_banner -loglevel error -nostdin -hwaccel cuda -hwaccel_output_format cuda -i "$V" -frames:v 300 -vf canvasgrab -f rawvideo -pix_fmt gray "$OUT/cg300_acc.raw"
if cmp "$OUT/cg300_acc.raw" "$OUT/golden300_acc.raw"; then
  echo "  ✓✓✓ R1 逐字节一致（canvasgrab == cat accurate_rnd 金标）"
else
  echo "  ✗ R1 有差异："
  /d/ProgramData/py3.12.10/python.exe 开发工具/解码内耗时分析/diff计数.py "$OUT/cg300_acc.raw" "$OUT/golden300_acc.raw" 90000 | head -8
fi

echo "== R2: -ss 236.433333 的 300 帧 =="
"$CAT" -hide_banner -loglevel error -nostdin -threads 16 -ss 236.433333 -i "$V" -frames:v 300 -vf "$VF_ACC" -f rawvideo -pix_fmt gray "$OUT/golden236_acc.raw"
"$MUI" -y -hide_banner -loglevel error -nostdin -hwaccel cuda -hwaccel_output_format cuda -ss 236.433333 -i "$V" -frames:v 300 -vf canvasgrab -f rawvideo -pix_fmt gray "$OUT/cg236_acc.raw"
if cmp "$OUT/cg236_acc.raw" "$OUT/golden236_acc.raw"; then
  echo "  ✓✓✓ R2 逐字节一致（含 seek）"
else
  echo "  ✗ R2 有差异："
  /d/ProgramData/py3.12.10/python.exe 开发工具/解码内耗时分析/diff计数.py "$OUT/cg236_acc.raw" "$OUT/golden236_acc.raw" 90000 | head -8
fi

echo "== 附：与旧金标（默认 MMX 链）的差异量（应 == 555/7207 那批）=="
/d/ProgramData/py3.12.10/python.exe 开发工具/解码内耗时分析/diff计数.py "$OUT/golden300_acc.raw" "$OUT/golden300.raw" 90000 2>/dev/null | head -4
