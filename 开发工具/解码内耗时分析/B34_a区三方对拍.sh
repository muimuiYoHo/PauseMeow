#!/bin/bash
# B34: a 区三方对拍 —— cat 融合 / cat 非融合 / canvasgrab kernel / 库存 scale_cuda
# 全部 -ss 0、前 300 帧、软解全滤波（硬解已证逐字节一致）
cd /d/work/MeowZanting/PauseMeow || exit 1
MUI=/d/ProgramData/ffmpeg_mui/build/ffmpeg.exe
CAT=/d/work/MeowZanting/cat-ffmpeg/ffmpeg.exe
V="测试集/通用-1.mp4"
OUT=开发工具/解码内耗时分析/run
PY=/d/ProgramData/py3.12.10/python.exe
mkdir -p "$OUT"

echo "== 生成 4 路 a 区输出（300 帧，-ss 0）=="
"$CAT" -hide_banner -loglevel error -nostdin -threads 16 -i "$V" -frames:v 300 \
  -vf "format=yuv420p,scale=400:225:flags=area,format=gray" -f rawvideo -pix_fmt gray "$OUT/a_cat_fused.raw"
"$CAT" -hide_banner -loglevel error -nostdin -threads 16 -i "$V" -frames:v 300 \
  -vf "format=yuv420p,scale=400:225:flags=area,format=yuv420p,format=gray" -f rawvideo -pix_fmt gray "$OUT/a_cat_unfused.raw"
"$MUI" -y -hide_banner -loglevel error -nostdin -hwaccel cuda -hwaccel_output_format cuda -i "$V" -frames:v 300 \
  -vf "scale_cuda=400:225:interp_algo=area,hwdownload,format=nv12,setparams=range=pc,format=gray" -f rawvideo -pix_fmt gray "$OUT/a_stock_cuda.raw"
"$PY" 开发工具/解码内耗时分析/extract_a.py "$OUT/cg0_300.raw" "$OUT/a_canvasgrab.raw"

cmp0() { # $1 $2 $3描述
  if cmp -s "$1" "$2"; then echo "  ✓ $3: 相同"; else
    echo "  ✗ $3: 有差异（首差 $(cmp "$1" "$2" 2>&1 | sed 's/.*differ: //')）"
  fi
}

echo "== 对拍 =="
cmp0 "$OUT/a_cat_fused.raw" "$OUT/a_cat_unfused.raw" "cat 融合 vs cat 非融合（同构建内部）"
cmp0 "$OUT/a_stock_cuda.raw" "$OUT/a_cat_fused.raw" "库存 scale_cuda vs cat 融合"
cmp0 "$OUT/a_canvasgrab.raw" "$OUT/a_stock_cuda.raw" "canvasgrab vs 库存 scale_cuda"
cmp0 "$OUT/a_canvasgrab.raw" "$OUT/a_cat_fused.raw" "canvasgrab vs cat 融合"
cmp0 "$OUT/a_canvasgrab.raw" "$OUT/a_cat_unfused.raw" "canvasgrab vs cat 非融合"

echo "== 若仍与两者都不同：差异逐帧统计（canvasgrab vs cat 融合）=="
if ! cmp -s "$OUT/a_canvasgrab.raw" "$OUT/a_cat_fused.raw"; then
  "$PY" 开发工具/解码内耗时分析/diff计数.py "$OUT/a_canvasgrab.raw" "$OUT/a_cat_fused.raw" 90000 | head -10
fi
