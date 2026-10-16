#!/bin/bash
# B98：CPU 编码（libx264）优化实测 —— 瓶颈分解 + 候选方案
# 素材：通用-1.mp4（300s 切片为主；E6 全片对照；E5 并发对照）
# E1 基准(medium+VBV) / E2 无VBV / E3 preset 扫描 / E4 线程 / E5 并发 / E6 全片 + E1复测
set -u
cd /d/work/MeowZanting/PauseMeow || exit 1
MUI=target/release/喵干活的依赖/ffmpeg_mui.exe
CAT=/d/work/MeowZanting/cat-ffmpeg/ffmpeg.exe
V=测试集/通用-1.mp4
T=开发工具/解码内耗时分析/run/b98
mkdir -p "$T"
SRC=$($CAT -hide_banner -i "$V" 2>&1 | grep "Video:" | grep -oE "[0-9]+ kb/s" | head -1 | grep -oE "[0-9]+")
SP=$((SRC * 2))
BU=$((SRC * 4))
echo "源视频轨码率: ${SRC} kb/s（maxrate ${SP}k / bufsize ${BU}k）"
echo ""

enc() { # enc 输出 秒数(0=全片) 线程(空=auto) [附加参数...]
  local out=$1 dur=$2 th=$3; shift 3
  local seg=(); [ "$dur" != "0" ] && seg=(-ss 0 -t "$dur")
  local thr=(); [ -n "$th" ] && thr=(-threads "$th")
  "$MUI" -y -hide_banner -loglevel error -nostdin "${seg[@]}" -i "$V" -an \
    -c:v libx264 -b:v "${SRC}k" -maxrate "${SP}k" -bufsize "${BU}k" -pix_fmt yuv420p \
    "${thr[@]}" "$@" -f mp4 "$out" 2>/dev/null
}

timeit() { # timeit 标签 帧数 产物 命令...
  local tag=$1 n=$2 out=$3; shift 3
  local a=$(date +%s.%N); "$@"; local b=$(date +%s.%N)
  awk -v a=$a -v b=$b -v t="$tag" -v n=$n 'BEGIN{printf "  %-32s %7.1f s  (%.0f fps)\n", t, b-a, n/(b-a)}'
  [ -f "$out" ] && du -h "$out" | awk '{printf "      产物 %s\n", $1}'
  rm -f "$out"
}

echo "=== E1 基准：当前参数（medium + VBV；线程 auto）300s 切片 ==="
timeit "E1 medium+VBV auto线程" 9000 "$T/e1.mp4" enc "$T/e1.mp4" 300 ""

echo ""; echo "=== E2 去掉 VBV（只 -b:v）==="
a=$(date +%s.%N)
"$MUI" -y -hide_banner -loglevel error -nostdin -ss 0 -t 300 -i "$V" -an \
  -c:v libx264 -b:v "${SRC}k" -pix_fmt yuv420p -f mp4 "$T/e2.mp4" 2>/dev/null
b=$(date +%s.%N)
awk -v a=$a -v b=$b 'BEGIN{printf "  %-32s %7.1f s  (%.0f fps)\n", "E2 无VBV（只-b:v）", b-a, 9000/(b-a)}'
rm -f "$T/e2.mp4"

echo ""; echo "=== E3 preset 扫描（带 VBV）==="
for p in fast faster veryfast; do
  timeit "E3 preset $p" 9000 "$T/e3.mp4" enc "$T/e3.mp4" 300 "" -preset "$p"
done

echo ""; echo "=== E4 线程（medium+VBV）==="
timeit "E4 -threads 28" 9000 "$T/e4.mp4" enc "$T/e4.mp4" 300 28
timeit "E4 -threads 14" 9000 "$T/e4b.mp4" enc "$T/e4b.mp4" 300 14

echo ""; echo "=== E5 并发：两个 150s 半片并行 vs 串行 300s ==="
a=$(date +%s.%N)
"$MUI" -y -hide_banner -loglevel error -nostdin -ss 0 -t 150 -i "$V" -an -c:v libx264 -b:v "${SRC}k" -maxrate "${SP}k" -bufsize "${BU}k" -pix_fmt yuv420p -threads 14 -f mp4 "$T/p1.mp4" 2>/dev/null &
P1=$!
"$MUI" -y -hide_banner -loglevel error -nostdin -ss 300 -t 150 -i "$V" -an -c:v libx264 -b:v "${SRC}k" -maxrate "${SP}k" -bufsize "${BU}k" -pix_fmt yuv420p -threads 14 -f mp4 "$T/p2.mp4" 2>/dev/null &
P2=$!
wait $P1 $P2
b=$(date +%s.%N)
awk -v a=$a -v b=$b 'BEGIN{printf "  %-32s %7.1f s  (%.0f fps)\n", "E5 2×150s 并行 @14+14线程", b-a, 9000/(b-a)}'
rm -f "$T/p1.mp4" "$T/p2.mp4"
a=$(date +%s.%N)
"$MUI" -y -hide_banner -loglevel error -nostdin -ss 0 -t 150 -i "$V" -an -c:v libx264 -b:v "${SRC}k" -maxrate "${SP}k" -bufsize "${BU}k" -pix_fmt yuv420p -threads 28 -f mp4 "$T/p1.mp4" 2>/dev/null &
P1=$!
"$MUI" -y -hide_banner -loglevel error -nostdin -ss 300 -t 150 -i "$V" -an -c:v libx264 -b:v "${SRC}k" -maxrate "${SP}k" -bufsize "${BU}k" -pix_fmt yuv420p -threads 28 -f mp4 "$T/p2.mp4" 2>/dev/null &
P2=$!
wait $P1 $P2
b=$(date +%s.%N)
awk -v a=$a -v b=$b 'BEGIN{printf "  %-32s %7.1f s  (%.0f fps)\n", "E5b 2×150s 并行 @28+28线程", b-a, 9000/(b-a)}'
rm -f "$T/p1.mp4" "$T/p2.mp4"

echo ""; echo "=== E6 全片 encode-only（28432 帧；对照导出 141.5s）==="
timeit "E6 全片 medium+VBV" 28432 "$T/e6.mp4" enc "$T/e6.mp4" 0 ""

echo ""; echo "=== E1' 复测（漂移检查）==="
timeit "E1' medium+VBV auto线程" 9000 "$T/e1b.mp4" enc "$T/e1b.mp4" 300 ""

echo ""; echo "==== B98 完成 ===="
