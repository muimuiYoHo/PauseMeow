#!/bin/bash
# B99b：4 路并行对画质的影响核查
# 问题：并行拆段（4 段独立编码 + concat -c copy）vs 单条连续编码，画质是否变化？
# 方法：同一 300s 切片 —— A 单条连续编码；B 4 段独立编码（复刻生产：每段从 0 解码 +
#       帧号 trim + 同 preset/码率/线程）+ concat。各自 vs 源做 SSIM/PSNR，
#       再对 4 个接缝做 40 帧窗口核查（与对照窗口比）。
set -u
cd /d/work/MeowZanting/PauseMeow || exit 1
MUI=target/release/喵干活的依赖/ffmpeg_mui.exe
MUIA=/d/work/MeowZanting/PauseMeow/target/release/喵干活的依赖/ffmpeg_mui.exe
CAT=/d/work/MeowZanting/cat-ffmpeg/ffmpeg.exe
V=测试集/通用-1.mp4
T=开发工具/解码内耗时分析/run/b99b
mkdir -p "$T"
ENC="-c:v libx264 -b:v 4118k -maxrate 8236k -bufsize 16472k -pix_fmt yuv420p -preset faster"

echo "=== A. 单条连续编码（300s 切片，faster，threads 14）==="
a=$(date +%s.%N)
"$MUI" -y -hide_banner -loglevel error -nostdin -t 300 -i "$V" -an $ENC -threads 14 -f mp4 "$T/qA_serial.mp4" 2>/dev/null
b=$(date +%s.%N)
awk -v a=$a -v b=$b 'BEGIN{printf "  %5.1f s\n", b-a}'

echo ""
echo "=== B. 4 段独立编码 + concat（每段从 0 解码 + 帧号 trim）==="
a=$(date +%s.%N)
pids=""
for i in 0 1 2 3; do
  S=$((i * 2250)); E=$((S + 2250))
  "$MUI" -y -hide_banner -loglevel error -nostdin -t 300 -i "$V" -an -vf "trim=start_frame=$S:end_frame=$E,setpts=PTS-STARTPTS" $ENC -threads 14 -f matroska "$T/qB_p$i.mkv" 2>/dev/null &
  pids="$pids $!"
done
for p in $pids; do wait "$p" || echo "  !! 某段失败"; done
b=$(date +%s.%N)
awk -v a=$a -v b=$b 'BEGIN{printf "  %5.1f s（4 段并行）\n", b-a}'
for i in 0 1 2 3; do printf "file 'qB_p%s.mkv'\n" "$i"; done > "$T/qB_list.txt"
(cd "$T" && "$MUIA" -y -hide_banner -loglevel error -nostdin -f concat -safe 0 -i qB_list.txt -c copy qB_parallel.mkv)
echo "  qA 帧数: $("$CAT" -hide_banner -nostdin -i "$T/qA_serial.mp4" -map 0:v -c copy -f null - 2>&1 | tail -1 | grep -oE 'frame=[ ]*[0-9]+' | tr -d ' ')"
echo "  qB 帧数: $("$CAT" -hide_banner -nostdin -i "$T/qB_parallel.mkv" -map 0:v -c copy -f null - 2>&1 | tail -1 | grep -oE 'frame=[ ]*[0-9]+' | tr -d ' ')"
echo "  qA 字节: $(stat -c%s "$T/qA_serial.mp4")  qB 字节: $(stat -c%s "$T/qB_parallel.mkv")"

echo ""
echo "=== C. 质量对照（各 vs 源前 300s；再 qA vs qB 直接对比）==="
for q in qA_serial.mp4 qB_parallel.mkv; do
  s=$("$CAT" -hide_banner -nostdin -t 300 -i "$V" -i "$T/$q" -lavfi "[0:v][1:v]ssim" -f null - 2>&1 | grep -oE "All:[0-9.]+ \([0-9.]+\)" | tail -1)
  r=$("$CAT" -hide_banner -nostdin -t 300 -i "$V" -i "$T/$q" -lavfi "[0:v][1:v]psnr" -f null - 2>&1 | grep -oE "average:[0-9.]+" | tail -1)
  echo "  [$q] vs 源: SSIM $s · PSNR $r"
done
s=$("$CAT" -hide_banner -nostdin -i "$T/qA_serial.mp4" -i "$T/qB_parallel.mkv" -lavfi "[0:v][1:v]ssim" -f null - 2>&1 | grep -oE "All:[0-9.]+ \([0-9.]+\)" | tail -1)
r=$("$CAT" -hide_banner -nostdin -i "$T/qA_serial.mp4" -i "$T/qB_parallel.mkv" -lavfi "[0:v][1:v]psnr" -f null - 2>&1 | grep -oE "average:[0-9.]+" | tail -1)
echo "  [qA vs qB 直接对比] SSIM $s · PSNR $r"

echo ""
echo "=== D. 接缝窗口（qA vs qB 直比；两者对源开头怪癖帧的处理一致 → 帧号对齐）==="
echo "  接缝位置（帧号）：2248 / 4498 / 6748"
win() { # $1=起 $2=止 $3=标签
  local s
  s=$("$CAT" -hide_banner -nostdin -i "$T/qA_serial.mp4" -i "$T/qB_parallel.mkv" -filter_complex "[0:v]trim=start_frame=$1:end_frame=$2,setpts=PTS-STARTPTS[a];[1:v]trim=start_frame=$1:end_frame=$2,setpts=PTS-STARTPTS[b];[a][b]ssim" -f null - 2>&1 | grep -oE "All:[0-9.]+ \([0-9.]+\)" | tail -1)
  echo "  $3 窗口[$1,$2): $s"
}
win 1028 1068 "对照① "
win 3980 4020 "对照② "
win 2228 2268 "接缝1 "
win 4478 4518 "接缝2 "
win 6728 6768 "接缝3 "

echo ""
echo "==== B99b 完成 ===="
