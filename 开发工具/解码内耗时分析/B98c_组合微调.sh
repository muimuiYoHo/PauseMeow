#!/bin/bash
# B98c：最终参数微调 —— faster/veryfast × 4 路并行（统一 9000 帧口径）+ x265 preset 抽验
set -u
cd /d/work/MeowZanting/PauseMeow || exit 1
MUI=target/release/喵干活的依赖/ffmpeg_mui.exe
CAT=/d/work/MeowZanting/cat-ffmpeg/ffmpeg.exe
V=测试集/通用-1.mp4
T=开发工具/解码内耗时分析/run/b98
mkdir -p "$T"
SP=8236
BU=16472
ENC="-c:v libx264 -b:v 4118k -maxrate ${SP}k -bufsize ${BU}k -pix_fmt yuv420p"

par4() { # par4 标签 preset 每线程
  local tag=$1 p=$2 th=$3
  local a=$(date +%s.%N)
  for i in 0 1 2 3; do
    "$MUI" -y -hide_banner -loglevel error -nostdin -ss $((i * 225)) -t 75 -i "$V" -an $ENC -preset "$p" -threads "$th" -f mp4 "$T/c_$i.mp4" 2>/dev/null &
  done
  wait
  local b=$(date +%s.%N)
  awk -v a=$a -v b=$b -v t="$tag" 'BEGIN{printf "  %-36s %7.1f s  (%.0f fps)\n", t, b-a, 9000/(b-a)}'
  rm -f "$T"/c_*.mp4
}

echo "=== A. 组合微调（4×75s = 9000 帧口径）==="
par4 "faster × 4路 @28×4" faster 28
par4 "faster × 4路 @14×4" faster 14
par4 "veryfast × 4路 @28×4" veryfast 28

echo ""
echo "=== B. x265 preset 抽验（30s 切片，900 帧）==="
for p in medium faster; do
  a=$(date +%s.%N)
  "$MUI" -y -hide_banner -loglevel error -nostdin -ss 0 -t 30 -i "$V" -an \
    -c:v libx265 -b:v 4118k -maxrate "${SP}k" -bufsize "${BU}k" -pix_fmt yuv420p -preset "$p" -f mp4 "$T/x265_$p.mp4" 2>/dev/null
  b=$(date +%s.%N)
  s=$("$CAT" -hide_banner -nostdin -t 30 -i "$V" -i "$T/x265_$p.mp4" -lavfi "[0:v][1:v]ssim" -f null - 2>&1 | grep -oE "All:[0-9.]+ \([0-9.]+\)" | tail -1)
  awk -v a=$a -v b=$b -v p="$p" -v s="$s" 'BEGIN{printf "  x265 %-8s %6.1f s  (%.0f fps)  SSIM %s\n", p, b-a, 900/(b-a), s}'
done
rm -f "$T"/x265_*.mp4

echo ""; echo "==== B98c 完成 ===="
