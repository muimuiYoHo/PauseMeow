#!/bin/bash
# B98b：CPU 编码优化二 —— 质量标定（SSIM/PSNR）+ 并行扩展 + 组合实测
# 前提：B98 已测出 —— 编码占导出 99%；preset 是主杠杆；2 路并行 28+28 超订 -23%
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

echo "=== A. 各 preset 编码 300s 切片（保留产物做质量对比）==="
for p in medium fast faster veryfast; do
  a=$(date +%s.%N)
  "$MUI" -y -hide_banner -loglevel error -nostdin -ss 0 -t 300 -i "$V" -an $ENC -preset "$p" -f mp4 "$T/q_$p.mp4" 2>/dev/null
  b=$(date +%s.%N)
  awk -v a=$a -v b=$b -v p="$p" 'BEGIN{printf "  %-8s %6.1f s  (%.0f fps)\n", p, b-a, 9000/(b-a)}'
done

echo ""
echo "=== B. 质量（产物 vs 源，前 300s）==="
for p in medium fast faster veryfast; do
  s=$("$CAT" -hide_banner -nostdin -t 300 -i "$V" -i "$T/q_$p.mp4" -lavfi "[0:v][1:v]ssim" -f null - 2>&1 | grep -oE "All:[0-9.]+ \([0-9.]+\)" | tail -1)
  r=$("$CAT" -hide_banner -nostdin -t 300 -i "$V" -i "$T/q_$p.mp4" -lavfi "[0:v][1:v]psnr" -f null - 2>&1 | grep -oE "average:[0-9.]+" | tail -1)
  echo "  [$p] SSIM $s · PSNR $r"
done

echo ""
echo "=== C. 并行扩展（3 路 / 4 路，各 28 线程）==="
a=$(date +%s.%N)
for i in 0 1 2; do
  "$MUI" -y -hide_banner -loglevel error -nostdin -ss $((i * 300)) -t 100 -i "$V" -an $ENC -threads 28 -f mp4 "$T/p3_$i.mp4" 2>/dev/null &
done
wait
b=$(date +%s.%N)
awk -v a=$a -v b=$b 'BEGIN{printf "  %-34s %7.1f s  (%.0f fps)\n", "C 3×100s @28×3", b-a, 9000/(b-a)}'
rm -f "$T"/p3_*.mp4

a=$(date +%s.%N)
for i in 0 1 2 3; do
  "$MUI" -y -hide_banner -loglevel error -nostdin -ss $((i * 300)) -t 75 -i "$V" -an $ENC -threads 28 -f mp4 "$T/p4_$i.mp4" 2>/dev/null &
done
wait
b=$(date +%s.%N)
awk -v a=$a -v b=$b 'BEGIN{printf "  %-34s %7.1f s  (%.0f fps)\n", "C 4×75s @28×4", b-a, 9000/(b-a)}'
rm -f "$T"/p4_*.mp4

echo ""
echo "=== D. 组合：preset × 2 路并行（28+28）==="
run2() {
  local a=$(date +%s.%N)
  "$MUI" -y -hide_banner -loglevel error -nostdin -ss 0 -t 150 -i "$V" -an $ENC -preset "$1" -threads 28 -f mp4 "$T/d1.mp4" 2>/dev/null &
  local p1=$!
  "$MUI" -y -hide_banner -loglevel error -nostdin -ss 300 -t 150 -i "$V" -an $ENC -preset "$1" -threads 28 -f mp4 "$T/d2.mp4" 2>/dev/null &
  local p2=$!
  wait $p1 $p2
  local b=$(date +%s.%N)
  awk -v a=$a -v b=$b -v t="$2" 'BEGIN{printf "  %-34s %7.1f s  (%.0f fps)\n", t, b-a, 9000/(b-a)}'
  rm -f "$T/d1.mp4" "$T/d2.mp4"
}
run2 faster "D faster × 2路并行@28+28"
run2 veryfast "D veryfast × 2路并行@28+28"

echo ""
echo "=== E. 清理质量标定产物 ==="
rm -f "$T"/q_*.mp4
echo "==== B98b 完成 ===="
