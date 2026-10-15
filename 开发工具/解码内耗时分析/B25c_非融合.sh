#!/bin/bash
# B25c: 强制非融合（scale 后先 format=yuv420p 声明再 gray）——
# 验证「差异只在 scale+gray 融为一体」的路径上
cd /d/work/MeowZanting/PauseMeow || exit 1
MIN=/d/ProgramData/ffmpeg_mui/build_min/ffmpeg.exe
CAT=/d/work/MeowZanting/cat-ffmpeg/ffmpeg.exe
OUT=开发工具/解码内耗时分析/run
YUV="$OUT/cat_dec10.yuv"
FUSED="scale=400:225:flags=area,format=gray"
UNFUSED="scale=400:225:flags=area,format=yuv420p,format=gray"

"$CAT" -y -hide_banner -loglevel error -nostdin -f rawvideo -pix_fmt yuv420p -s 1920x1080 -i "$YUV" -frames:v 10 -vf "$FUSED"   -f rawvideo -pix_fmt gray "$OUT/M_cat_fused.raw"
"$CAT" -y -hide_banner -loglevel error -nostdin -f rawvideo -pix_fmt yuv420p -s 1920x1080 -i "$YUV" -frames:v 10 -vf "$UNFUSED" -f rawvideo -pix_fmt gray "$OUT/M_cat_unfused.raw"
"$MIN" -y -hide_banner -loglevel error -nostdin -f rawvideo -pix_fmt yuv420p -s 1920x1080 -i "$YUV" -frames:v 10 -vf "$UNFUSED" -f rawvideo -pix_fmt gray "$OUT/M_min_unfused.raw"

echo "== ① cat 融合 vs cat 非融合（同构建，融合有无影响）=="
cmp "$OUT/M_cat_fused.raw" "$OUT/M_cat_unfused.raw" && echo "  相同（cat 的融合=非融合）" || echo "  有差异"
echo "== ② cat 非融合 vs min 非融合（非融合路径两构建）=="
cmp "$OUT/M_cat_unfused.raw" "$OUT/M_min_unfused.raw" && echo "  相同（非融合路径两构建一致）" || echo "  有差异"
