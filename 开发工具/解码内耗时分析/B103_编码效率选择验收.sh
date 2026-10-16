#!/bin/bash
# B103：编码效率选择验收（关键帧直通 / 无损重编码）—— 2026-10-16 用户设计
# 素材：通用-1 [9000,9300) 帧小样（qp0 制作）；分析结果 = 整段保留、单区间 [0,300)
#  ① 默认档（关键帧直通）→ 应走零重编码复制：视频流**逐包 md5 一致**
#  ② --lossless（无损重编码）→ 应逐像素一致（对拍 inf）
set -u
cd /d/work/MeowZanting/PauseMeow || exit 1
BIN=./target/release/zanting-miao.exe
CAT=/d/work/MeowZanting/cat-ffmpeg/ffmpeg.exe
T=开发工具/解码内耗时分析/run/b103
mkdir -p "$T"
S="$T/小样.mp4"

echo "=== ① 默认档：关键帧直通 ==="
rm -f "$T/out_snap.mp4"
"$BIN" --export "$S" --out out_snap.mp4 > "$T/log_snap.log" 2>&1
echo "  退出码 $?"
grep -E "导出完成|关键帧直通|吸附|无损重编码" "$T/log_snap.log" | grep -v "^\s*\[" | head -6
echo -n "  逐包 md5 对比（源 vs 产物，视频流）: "
if diff <("$CAT" -hide_banner -nostdin -i "$S" -map 0:v -f framemd5 - 2>/dev/null | grep -v "^#" | awk -F', ' '{print $NF}') \
        <("$CAT" -hide_banner -nostdin -i "$T/out_snap.mp4" -map 0:v -f framemd5 - 2>/dev/null | grep -v "^#" | awk -F', ' '{print $NF}') > /dev/null; then
  echo "逐位一致 ✓"
else
  echo "✗ 有差异（或未走直通）"
fi

echo ""
echo "=== ② --lossless：无损重编码 ==="
rm -f "$T/out_lossless.mp4"
"$BIN" --export "$S" --out out_lossless.mp4 --lossless > "$T/log_lossless.log" 2>&1
echo "  退出码 $?"
grep -E "导出完成|无损重编码|关键帧直通" "$T/log_lossless.log" | grep -v "^\s*\[" | head -6
echo -n "  产物帧数: "
"$CAT" -hide_banner -nostdin -i "$T/out_lossless.mp4" -map 0:v -c copy -f null - 2>&1 | tail -1 | grep -oE "frame=[ ]*[0-9]+"
echo -n "  对拍（源[0,300) vs 产物[0,300)，逐像素）: "
"$CAT" -hide_banner -nostdin -i "$S" -i "$T/out_lossless.mp4" -filter_complex "[0:v]trim=start_frame=0:end_frame=300,settb=1/30,setpts=N[a];[1:v]trim=start_frame=0:end_frame=300,settb=1/30,setpts=N[b];[a][b]psnr" -f null - 2>&1 | grep -oE "average:[a-z0-9.]+" | tail -1
echo ""
echo "==== B103 完成 ===="
