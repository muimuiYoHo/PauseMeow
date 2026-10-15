#!/usr/bin/env bash
# B95：10bit「直接拒绝」落地前的现状调查
# ① min2 的 libx265 编 10bit：真编还是静默降 8bit（出文件 + 金标探测）
# ② min2 各主流容器写测试（8bit raw + libx264）——防「能力补漏」
# ③ min2 的 muxer 清单（视频容器为主）
set -u
cd /d/work/MeowZanting/PauseMeow || exit 1
M=/d/ProgramData/ffmpeg_mui/build_min2/ffmpeg.exe
CAT=/d/work/MeowZanting/cat-ffmpeg/ffmpeg.exe
T=开发工具/解码内耗时分析/run/b95
SRC=开发工具/解码内耗时分析/run/b92/t10.raw
mkdir -p "$T"

echo "=== ① x265 编 10bit → mkv，验产物位深 ==="
$M -y -hide_banner -loglevel error -nostdin -f rawvideo -pix_fmt yuv420p10le -s 320x240 -r 30 -i "$SRC" -frames:v 30 -c:v libx265 -an "$T/x265_10_silent.mkv" 2>&1 | head -2
echo "退出码 $?（0=编码跑通）"
$CAT -hide_banner -i "$T/x265_10_silent.mkv" 2>&1 | grep "Stream" | head -1 | sed 's/^/  产物: /'
echo "  （Main 10 = 真 10bit；Main = 被降成 8bit）"

echo ""
echo "=== ② min2 各容器写测试（8bit raw 30 帧 + libx264）==="
$CAT -y -hide_banner -loglevel error -nostdin -i 测试集/通用-1.mp4 -frames:v 5 -f rawvideo -pix_fmt yuv420p "$T/t8.raw" 2>/dev/null
echo "  素材: $(stat -c%s "$T/t8.raw" 2>/dev/null) 字节"
for ext in mp4 mov mkv avi flv webm ts; do
  rm -f "$T/mux.$ext"
  $M -y -hide_banner -loglevel error -nostdin -f rawvideo -pix_fmt yuv420p -s 1920x1080 -r 30 -i "$T/t8.raw" -frames:v 5 -c:v libx264 -an "$T/mux.$ext" 2>&1 | head -1
  if [ -f "$T/mux.$ext" ]; then echo "  $ext : OK ($(stat -c%s "$T/mux.$ext") 字节)"; else echo "  $ext : ✗ 失败"; fi
done
echo "  --- 显式 -f 再点名一次 ---"
rm -f "$T/e.mp4"; $M -y -hide_banner -loglevel error -nostdin -f rawvideo -pix_fmt yuv420p -s 1920x1080 -r 30 -i "$T/t8.raw" -frames:v 5 -c:v libx264 -an -f mp4 "$T/e.mp4" 2>&1 | head -1; [ -f "$T/e.mp4" ] && echo "  -f mp4 : OK" || echo "  -f mp4 : ✗"
rm -f "$T/e.mov"; $M -y -hide_banner -loglevel error -nostdin -f rawvideo -pix_fmt yuv420p -s 1920x1080 -r 30 -i "$T/t8.raw" -frames:v 5 -c:v libx264 -an -f mov "$T/e.mov" 2>&1 | head -1; [ -f "$T/e.mov" ] && echo "  -f mov : OK" || echo "  -f mov : ✗"

echo ""
echo "=== ③ min2 muxer 清单（视频容器相关）==="
$M -hide_banner -muxers 2>/dev/null | grep -iE "matroska|mp4|mov|ipod|webm|avi|flv|mpegts|mpeg1|rawvideo|null|segment|image2" | head -30

echo ""
echo "=== 对照：原版 build（9.0.2 完整）中同类 muxer ==="
/d/ProgramData/ffmpeg_mui/build/ffmpeg.exe -hide_banner -muxers 2>/dev/null | grep -iE "matroska|mp4|mov|ipod|webm|avi|flv|mpegts" | head -20
