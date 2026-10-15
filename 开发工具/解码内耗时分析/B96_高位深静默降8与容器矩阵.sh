#!/bin/bash
# B96：高位深「静默降 8」与导出链可用性 验收（v4 mui）
# ⓪ 应用 E2E：10bit 直通（默认路径）→ 无损复制、Main 10 放行
# ① 命令级记录：x264 报错 / x265 静默降位（应用层已拦）/ hevc_nvenc 真 10bit（放行依据）
# ② 应用 E2E：10bit + CPU（H265/H264，--no-copy 强制重编码）→ 静默降 8bit、导出成功
# ③ 应用 E2E：10bit + GPU HEVC（--no-copy）→ 静默降 8bit、导出成功
# ④ 应用 E2E：8bit 源全链（mui-only，--no-copy 强制重编码）→ mp4（音频复制链 + -/filter_complex 语法）
# ⑤ 容器写矩阵 + 滤镜图脚本语法（-/filter_complex；-filter_complex_script 在 9.0 已删）
set -u
cd /d/work/MeowZanting/PauseMeow || exit 1
M=${MUI:-/d/ProgramData/ffmpeg_mui/build_min2/ffmpeg.exe}
CAT=/d/work/MeowZanting/cat-ffmpeg/ffmpeg.exe
BIN=./target/release/zanting-miao.exe
T=开发工具/解码内耗时分析/run/b96
ROOT=D:/work/MeowZanting/PauseMeow
RAW10=开发工具/解码内耗时分析/run/b92/t10.raw
VB=测试集/通用-1.mp4
mkdir -p "$T"
# 10bit E2E 素材（640×360 30s，hevc Main10；<360 宽会撞合并链 HUD 裁剪窗，见记忆）
if [ ! -f "$T/ten640s.mkv" ]; then
  "$CAT" -y -hide_banner -loglevel error -nostdin -f lavfi -i "testsrc2=d=30:s=640x360:r=30" -pix_fmt yuv420p10le -c:v libx265 -an "$T/ten640s.mkv"
fi

echo "########## ⓪ 应用 E2E：10bit 直通（默认）→ 无损复制 ##########"
rm -f "$ROOT/$T/e2e_copy.mp4"
"$BIN" --export "$T/ten640s.mkv" --out "$ROOT/$T/e2e_copy.mp4" > "$T/e2e_copy.log" 2>&1
grep -E "成功|消息" "$T/e2e_copy.log" | tail -2 | sed 's/^/  /'
if [ -f "$ROOT/$T/e2e_copy.mp4" ]; then
  "$CAT" -hide_banner -i "$ROOT/$T/e2e_copy.mp4" 2>&1 | grep "Stream" | head -1 | sed 's/^/  产物: /'
else echo "  ✗ 无产物"; fi

echo
echo "########## ① 命令级：8bit-only 编码器 × 10bit ##########"
out=$("$M" -y -hide_banner -loglevel error -nostdin -f rawvideo -pix_fmt yuv420p10le -s 320x240 -r 30 -i "$RAW10" -frames:v 5 -c:v libx264 -an -f null - 2>&1); rc=$?
echo "  libx264: 退出码 $rc（应非 0）"
echo "$out" | grep -o "not compiled with 10 bit depth support" | head -1 | sed 's/^/    报错: /'

rm -f "$T/c_x265.mkv"
out=$("$M" -y -hide_banner -loglevel error -nostdin -f rawvideo -pix_fmt yuv420p10le -s 320x240 -r 30 -i "$RAW10" -frames:v 30 -c:v libx265 -an "$T/c_x265.mkv" 2>&1); rc=$?
echo "  libx265: 退出码 $rc（0 = 静默降位跑通；应用侧已统一显式降位）"
"$CAT" -hide_banner -i "$T/c_x265.mkv" 2>&1 | grep "Stream" | head -1 | sed 's/^/    产物: /'

rm -f "$T/c_hevc.mkv"
out=$("$M" -y -hide_banner -loglevel error -nostdin -f rawvideo -pix_fmt yuv420p10le -s 320x240 -r 30 -i "$RAW10" -frames:v 30 -c:v hevc_nvenc -an "$T/c_hevc.mkv" 2>&1); rc=$?
echo "  hevc_nvenc: 退出码 $rc（0 = 可编；应用侧统一降 8bit 出口）"
"$CAT" -hide_banner -i "$T/c_hevc.mkv" 2>&1 | grep "Stream" | head -1 | sed 's/^/    产物: /'

echo
echo "########## ② 应用 E2E：10bit + CPU → 静默降 8bit 编码 ##########"
rm -f "$ROOT/$T/e2e_cpu_h265.mp4"
"$BIN" --export "$T/ten640s.mkv" --out "$ROOT/$T/e2e_cpu_h265.mp4" --codec 0 --format 2 --no-copy > "$T/e2e_cpu_h265.log" 2>&1
echo "  [CPU·H265] 退出码 $?"
grep -E "静默降" "$T/e2e_cpu_h265.log" | tail -1 | sed 's/^/    /'
if [ -f "$ROOT/$T/e2e_cpu_h265.mp4" ]; then
  "$CAT" -hide_banner -i "$ROOT/$T/e2e_cpu_h265.mp4" 2>&1 | grep "Stream" | head -1 | sed 's/^/    产物: /'
else echo "    ✗ 无产物"; fi

rm -f "$ROOT/$T/e2e_cpu_h264.mp4"
"$BIN" --export "$T/ten640s.mkv" --out "$ROOT/$T/e2e_cpu_h264.mp4" --codec 0 --format 1 --no-copy > "$T/e2e_cpu_h264.log" 2>&1
echo "  [CPU·H264] 退出码 $?"
grep -E "静默降" "$T/e2e_cpu_h264.log" | tail -1 | sed 's/^/    /'
if [ -f "$ROOT/$T/e2e_cpu_h264.mp4" ]; then
  "$CAT" -hide_banner -i "$ROOT/$T/e2e_cpu_h264.mp4" 2>&1 | grep "Stream" | head -1 | sed 's/^/    产物: /'
else echo "    ✗ 无产物"; fi

echo
echo "########## ③ 应用 E2E：10bit + GPU HEVC → 静默降 8bit 编码 ##########"
rm -f "$ROOT/$T/e2e_gpu.mp4"
"$BIN" --export "$T/ten640s.mkv" --out "$ROOT/$T/e2e_gpu.mp4" --codec 1 --format 2 --no-copy > "$T/e2e_gpu.log" 2>&1
echo "  退出码 $?"
grep -E "成功|消息" "$T/e2e_gpu.log" | tail -2 | sed 's/^/  /'
if [ -f "$ROOT/$T/e2e_gpu.mp4" ]; then
  "$CAT" -hide_banner -i "$ROOT/$T/e2e_gpu.mp4" 2>&1 | grep -E "Duration|Stream" | head -2 | sed 's/^/  产物: /'
else
  echo "  ✗ 无产物"
fi

echo
echo "########## ④ 应用 E2E：8bit 全链（mui-only）→ mp4 ##########"
SRC8=测试集/多格式/基础.mp4
[ -f "$SRC8" ] || SRC8=测试集/多格式/flv_h264.flv
EXT=${SRC8##*.}
cp -f "$SRC8" "$T/base8_in.$EXT"
rm -f "$ROOT/$T/e2e_8bit.mp4"
"$BIN" --export "$T/base8_in.$EXT" --out "$ROOT/$T/e2e_8bit.mp4" --no-copy > "$T/e2e_8bit.log" 2>&1
echo "  素材: $SRC8；退出码 $?"
grep -E "成功|消息" "$T/e2e_8bit.log" | tail -2 | sed 's/^/  /'
if [ -f "$ROOT/$T/e2e_8bit.mp4" ]; then
  "$CAT" -hide_banner -i "$ROOT/$T/e2e_8bit.mp4" 2>&1 | grep -E "Duration|Stream" | head -3 | sed 's/^/  产物: /'
else
  echo "  ✗ 无产物"
fi

echo
echo "########## ⑤ 容器写矩阵 + 滤镜脚本语法 ##########"
for ext in mp4 mkv mov; do
  rm -f "$T/w.$ext"
  out=$("$M" -y -hide_banner -loglevel error -nostdin -i "$VB" -frames:v 5 -c:v libx264 -an "$T/w.$ext" 2>&1); rc=$?
  if [ -f "$T/w.$ext" ]; then echo "  写 $ext : OK（$(stat -c%s "$T/w.$ext") 字节）"; else echo "  写 $ext : ✗ $out"; fi
done
rm -f "$T/w_fs.mp4"
"$M" -y -hide_banner -loglevel error -nostdin -i "$VB" -frames:v 5 -c:v libx264 -an -movflags +faststart "$T/w_fs.mp4" 2>&1 | head -1
[ -f "$T/w_fs.mp4" ] && echo "  faststart : OK" || echo "  faststart : ✗"
rm -f "$T/w_hevc.mp4"
"$M" -y -hide_banner -loglevel error -nostdin -i "$VB" -frames:v 5 -c:v libx265 -an "$T/w_hevc.mp4" 2>&1 | head -1
[ -f "$T/w_hevc.mp4" ] && echo "  HEVC-in-mp4 : OK" || echo "  HEVC-in-mp4 : ✗"

echo "  滤镜脚本语法："
printf '[0:v]trim=start_frame=0:end_frame=5,setpts=PTS-STARTPTS[v]' > "$T/fc.txt"
rm -f "$T/fc_out.mkv"
out=$("$M" -y -hide_banner -loglevel error -nostdin -i "$VB" -/filter_complex "$T/fc.txt" -map "[v]" -c:v libx264 -an "$T/fc_out.mkv" 2>&1); rc=$?
[ -f "$T/fc_out.mkv" ] && echo "    -/filter_complex : OK" || echo "    -/filter_complex : ✗ $out"
msg=$("$M" -hide_banner -filter_complex_script "$T/fc.txt" -f null - 2>&1 | head -1)
echo "    旧语法 -filter_complex_script（9.0 已删，应报 Unrecognized）:"
echo "      ${msg:0:70}"

echo
echo "########## ⑥ muxer 清单 ##########"
"$M" -hide_banner -muxers 2>/dev/null | grep -E " E  " | sed 's/^/  /'

echo
echo "########## B96 完成 ##########"
