#!/bin/bash
# B99f：无损（qp=0 / lossless）重编码的时间与体积实测 —— 回答「无损会增加多少时间」
# 对照基准：lossy faster 300s 切片 ≈43s / 149MB；当前全片导出 100.6s；直通全片 15.8s
set -u
cd /d/work/MeowZanting/PauseMeow || exit 1
CAT=/d/work/MeowZanting/cat-ffmpeg/ffmpeg.exe
V=测试集/通用-1.mp4
T=开发工具/解码内耗时分析/run/b99f
mkdir -p "$T"
REF=149458382   # lossy faster 300s 基准字节（qA_serial）

echo "=== x264 无损重编码（-qp 0，300s 切片，threads 14）==="
for p in veryfast faster; do
  a=$(date +%s.%N)
  "$CAT" -y -hide_banner -loglevel error -nostdin -t 300 -i "$V" -an -c:v libx264 -qp 0 -threads 14 -preset $p -f mp4 "$T/q0x264_$p.mp4" 2>"$T/err_x264_$p.txt"
  rc=$?
  b=$(date +%s.%N)
  sz=$(stat -c%s "$T/q0x264_$p.mp4" 2>/dev/null || echo 0)
  awk -v a=$a -v b=$b -v sz=$sz -v p=$p -v ref=$REF -v rc=$rc 'BEGIN{printf "  x264 qp0 %-8s: rc=%d %6.1f s · %.0f fps · %7.0f MB（lossy 的 %.1f 倍）\n", p, rc, b-a, 9000/(b-a), sz/1048576, sz/ref}'
done

echo ""
echo "=== x265 无损重编码（lossless=1，300s 切片）==="
a=$(date +%s.%N)
"$CAT" -y -hide_banner -loglevel error -nostdin -t 300 -i "$V" -an -c:v libx265 -x265-params lossless=1 -threads 14 -preset faster -f mp4 "$T/q0x265_faster.mp4" 2>"$T/err_x265.txt"
rc=$?
b=$(date +%s.%N)
sz=$(stat -c%s "$T/q0x265_faster.mp4" 2>/dev/null || echo 0)
awk -v a=$a -v b=$b -v sz=$sz -v rc=$rc -v ref=$REF 'BEGIN{printf "  x265 lossless faster : rc=%d %6.1f s · %.0f fps · %7.0f MB（lossy 的 %.1f 倍）\n", rc, b-a, 9000/(b-a), sz/1048576, sz/ref}'
[ -s "$T/err_x265.txt" ] && echo "  (stderr: $(head -c 200 "$T/err_x265.txt"))"

echo ""
echo "=== 可解码性抽查 ==="
for f in q0x264_faster.mp4 q0x264_veryfast.mp4 q0x265_faster.mp4; do
  [ -f "$T/$f" ] && echo "  $f: $("$CAT" -hide_banner -nostdin -i "$T/$f" -frames:v 2 -f null - 2>&1 | tail -1 | grep -oE 'frame=[ ]*[0-9]+' | head -1)"
done
echo "==== B99f 完成 ===="
