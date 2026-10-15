#!/bin/bash
# B25: scale 差异定位 —— 同一输入过两个构建的 scale；-cpuflags -sse2 阶梯
# L2 = 同输入（cat 解的 10 帧 yuv420p）→ 两构建各自 scale
# L3 = 同上但都 -cpuflags -sse2（纯 C 路径）
cd /d/work/MeowZanting/PauseMeow || exit 1
MIN=/d/ProgramData/ffmpeg_mui/build_min/ffmpeg.exe
CAT=/d/work/MeowZanting/cat-ffmpeg/ffmpeg.exe
OUT=开发工具/解码内耗时分析/run
YUV="$OUT/cat_dec10.yuv"

"$CAT" -hide_banner -loglevel error -nostdin -skip_loop_filter all -threads 16 -ss 236.433333 -i "测试集/通用-1.mp4" -frames:v 10 -f rawvideo -pix_fmt yuv420p "$YUV"
ls -la "$YUV"

S() { # $1 二进制 $2 额外flags $3 输出
  "$1" -hide_banner -loglevel error -nostdin $2 -f rawvideo -pix_fmt yuv420p -s 1920x1080 -i "$YUV" -frames:v 10 -vf "scale=400:225:flags=area,format=gray" -f rawvideo -pix_fmt gray "$3"
}

S "$CAT" "" "$OUT/L2_cat.raw"
S "$MIN" "" "$OUT/L2_min.raw"
S "$CAT" "-cpuflags -sse2" "$OUT/L3_cat_sse2.raw"
S "$MIN" "-cpuflags -sse2" "$OUT/L3_min_sse2.raw"

echo "== L2: cat(正常) vs min(正常) =="
cmp "$OUT/L2_cat.raw" "$OUT/L2_min.raw" && echo "  相同" || echo "  有差异"
echo "== L2 内部一致性: cat 正常 vs cat sse2（同构建 SIMD↔C）=="
cmp "$OUT/L2_cat.raw" "$OUT/L3_cat_sse2.raw" && echo "  相同" || echo "  有差异"
echo "== L3: cat(sse2) vs min(sse2)（纯 C 对纯 C）=="
cmp "$OUT/L3_cat_sse2.raw" "$OUT/L3_min_sse2.raw" && echo "  相同" || echo "  有差异"

echo "== L2b: scale 直出 yuv420p（不接 format=gray）=="
"$CAT" -hide_banner -loglevel error -nostdin -f rawvideo -pix_fmt yuv420p -s 1920x1080 -i "$YUV" -frames:v 10 -vf "scale=400:225:flags=area" -f rawvideo -pix_fmt yuv420p "$OUT/L2b_cat.yuv420p"
"$MIN" -hide_banner -loglevel error -nostdin -f rawvideo -pix_fmt yuv420p -s 1920x1080 -i "$YUV" -frames:v 10 -vf "scale=400:225:flags=area" -f rawvideo -pix_fmt yuv420p "$OUT/L2b_min.yuv420p"
cmp "$OUT/L2b_cat.yuv420p" "$OUT/L2b_min.yuv420p" && echo "  相同（差异出在 gray 转换）" || echo "  有差异（差异在 scale 本体）"
