#!/bin/bash
# B87：导出编码参数实验 —— GOP 探测 + preset/线程/硬编 对比（120s 切片 · SSIM）
set -u
cd /d/work/MeowZanting/PauseMeow || exit 1
CAT=/d/work/MeowZanting/cat-ffmpeg/ffmpeg.exe
V="测试集/通用-1.mp4"
W=/d/ffcmp
mkdir -p $W
SS=300; T=120
BASE=(-b:v 4118k -maxrate 8236k -bufsize 16472k)

echo "== ① GOP 探测（通用-1 关键帧分布）=="
"$CAT" -hide_banner -loglevel info -nostdin -skip_frame nokey -i "$V" -vf showinfo -f null - 2>"$W/b87_kf.log"
grep -oE "pts_time:[0-9.]+" "$W/b87_kf.log" | sed 's/pts_time://' > "$W/b87_kf.txt"
echo -n "  关键帧数: " && wc -l < "$W/b87_kf.txt"
python() { /d/ProgramData/py3.12.10/python.exe "$@"; }
python - <<'PYEOF'
t = [float(x) for x in open(r"D:/ffcmp/b87_kf.txt")]
d = [round(t[i+1]-t[i], 3) for i in range(len(t)-1)]
from collections import Counter
c = Counter(d)
print("  间隔分布（秒:个数）:", dict(sorted(c.items())[:8]))
print("  前 8 个关键帧:", [round(x, 3) for x in t[:8]])
PYEOF

echo
echo "== ② 编码参数实验（1080p30 · 120s 切片 · 照抄源码率 4118k）=="
run() {
  local tag=$1; shift
  local t0=$(date +%s.%N)
  "$CAT" -y -hide_banner -loglevel error -nostdin -ss $SS -i "$V" -t $T -an "$@" "$W/b87_${tag}.mp4"
  local t1=$(date +%s.%N)
  local ssim=$("$CAT" -hide_banner -nostats -ss $SS -t $T -i "$V" -i "$W/b87_${tag}.mp4" -lavfi "[0:v][1:v]ssim" -f null - 2>&1 | grep "SSIM" | tail -1 | sed 's/.*] //')
  local sz=$(stat -c%s "$W/b87_${tag}.mp4" 2>/dev/null || echo 0)
  awk -v sz=$sz "BEGIN{printf \"  %-12s 编码 %6.2fs · %6.1fMB | SSIM %s\n\", \"$tag\", $t1-$t0, sz/1048576, \"$ssim\"}"
}
run medium32  -c:v libx264 -preset medium   "${BASE[@]}" -threads 32
run fast32    -c:v libx264 -preset fast     "${BASE[@]}" -threads 32
run vfast32   -c:v libx264 -preset veryfast "${BASE[@]}" -threads 32
run medium16  -c:v libx264 -preset medium   "${BASE[@]}" -threads 16
run medium8   -c:v libx264 -preset medium   "${BASE[@]}" -threads 8
if "$CAT" -hide_banner -encoders 2>/dev/null | grep -q h264_nvenc; then
  run nvenc     -c:v h264_nvenc -tune hq -rc vbr "${BASE[@]}" -spatial-aq 1 -rc-lookahead 20
else
  echo "  nvenc: cat 无此编码器，跳过"
fi

echo
echo "== ③ 4 路并行模拟（4×30s · 每路 8 线程 · medium）=="
T0=$(date +%s.%N)
for i in 0 1 2 3; do
  ( "$CAT" -y -hide_banner -loglevel error -nostdin -ss $((SS + i * 30)) -i "$V" -t 30 -an -c:v libx264 -preset medium "${BASE[@]}" -threads 8 "$W/b87_p$i.mp4" ) &
done
wait
T1=$(date +%s.%N)
awk "BEGIN{printf \"  4×30s 并行（8T/路）墙钟: %.1f s\n\", $T1-$T0}"
echo "  （对照：120s 串行 medium32 / medium8 见上表）"
