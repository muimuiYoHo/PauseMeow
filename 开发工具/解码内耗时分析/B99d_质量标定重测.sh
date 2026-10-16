#!/bin/bash
# B99d：CPU 导出质量标定重测（帧号对齐的干净口径）
# 背景：B98b/B99b 时代的原始 pts 配对在内容有掉帧/跨容器（mkv vs mp4）时存在
#       约 2 帧的内容偏移（见 B99c v1 陷阱），绝对数值偏低 ~6dB；相对比较仍成立
#       但需要重标定。本脚本用 settb=1/30 + setpts=N 帧号配对重测：
#   ① 单帧独立抽查（含 raw 提取两段式复核）
#   ② 旧形状 vs 干净形状对照（解释 6dB 差异）
#   ③ preset medium/faster/veryfast + 并行(qB) 的干净聚合对比（faster 复用 qA）
set -u
cd /d/work/MeowZanting/PauseMeow || exit 1
CAT=/d/work/MeowZanting/cat-ffmpeg/ffmpeg.exe
PY=/c/Users/35845/.workbuddy/binaries/python/versions/3.13.12/python.exe
V=测试集/通用-1.mp4
Q=开发工具/解码内耗时分析/run/b99b
T=开发工具/解码内耗时分析/run/b99d
mkdir -p "$T"
ENC="-c:v libx264 -b:v 4118k -maxrate 8236k -bufsize 16472k -pix_fmt yuv420p"

echo "=== 1. 补编 medium 与 veryfast（300s；faster 复用 qA）==="
a=$(date +%s.%N); "$CAT" -y -hide_banner -loglevel error -nostdin -t 300 -i "$V" -an $ENC -preset medium -threads 14 -f mp4 "$T/qM_medium.mp4"; b=$(date +%s.%N)
awk -v a=$a -v b=$b 'BEGIN{printf "  medium  : %5.1f s\n", b-a}'
a=$(date +%s.%N); "$CAT" -y -hide_banner -loglevel error -nostdin -t 300 -i "$V" -an $ENC -preset veryfast -threads 14 -f mp4 "$T/qV_veryfast.mp4"; b=$(date +%s.%N)
awk -v a=$a -v b=$b 'BEGIN{printf "  veryfast: %5.1f s\n", b-a}'

echo ""
echo "=== 2. 单帧独立抽查（帧号选取，1v1 无配对歧义）==="
one() { # 左文件 左帧 右文件 右帧 标签
  echo "  $5: $("$CAT" -hide_banner -nostdin -i "$1" -i "$3" -filter_complex "[0:v]trim=start_frame=$2:end_frame=$(( $2 + 1 )),settb=1/30,setpts=N[a];[1:v]trim=start_frame=$4:end_frame=$(( $4 + 1 )),settb=1/30,setpts=N[b];[a][b]psnr" -f null - 2>&1 | grep -oE "average:[0-9.]+" | tail -1 | sed 's/average://')"
}
one "$V" 5000 "$Q/qA_serial.mp4" 4998 "S[5000] vs qA[4998] 对齐"
one "$V" 5000 "$Q/qA_serial.mp4" 5000 "S[5000] vs qA[5000] 错2帧对照"
one "$V" 2800 "$Q/qA_serial.mp4" 2798 "S[2800] vs qA[2798] 对齐"
one "$V" 2800 "$Q/qB_parallel.mkv" 2798 "S[2800] vs qB[2798] 对齐"

echo ""
echo "=== 2b. raw 两段式独立复核（S[5000] vs qA[4998]）==="
"$CAT" -y -hide_banner -loglevel error -nostdin -i "$V" -vf "trim=start_frame=5000:end_frame=5001" -frames:v 1 -pix_fmt yuv420p -f rawvideo "$T/f_src5000.raw"
"$CAT" -y -hide_banner -loglevel error -nostdin -i "$Q/qA_serial.mp4" -vf "trim=start_frame=4998:end_frame=4999" -frames:v 1 -pix_fmt yuv420p -f rawvideo "$T/f_qa4998.raw"
ls -la "$T"/f_*.raw | awk '{printf "  %s : %s 字节\n", $NF, $5}'
echo -n "  ffmpeg 独立复核: "
"$CAT" -hide_banner -nostdin -f rawvideo -pix_fmt yuv420p -s 1920x1080 -framerate 30 -i "$T/f_src5000.raw" -f rawvideo -pix_fmt yuv420p -s 1920x1080 -framerate 30 -i "$T/f_qa4998.raw" -lavfi "[0:v][1:v]psnr" -f null - 2>&1 | grep -oE "average:[0-9.]+" | tail -1
"$PY" - "$T/f_src5000.raw" "$T/f_qa4998.raw" <<'PYEOF'
import sys, math
a = open(sys.argv[1], "rb").read()
b = open(sys.argv[2], "rb").read()
n = min(len(a), len(b))
se = 0
for i in range(n):
    d = a[i] - b[i]
    se += d * d
mse = se / n
print("  python 独立复核: PSNR %.4f dB (MSE %.6f)" % (10 * math.log10(255 * 255 / mse), mse))
PYEOF

echo ""
echo "=== 3. 旧形状（B99b）vs 干净形状对照（前 600 帧）==="
echo -n "  旧形状（-t 20 原始 pts 配对）: "
"$CAT" -hide_banner -nostdin -t 20 -i "$V" -i "$Q/qA_serial.mp4" -lavfi "[0:v][1:v]psnr" -f null - 2>&1 | grep -oE "average:[0-9.]+" | tail -1
echo -n "  干净形状（帧号对齐 [100,700)）: "
"$CAT" -hide_banner -nostdin -i "$V" -i "$Q/qA_serial.mp4" -filter_complex "[0:v]trim=start_frame=100:end_frame=700,settb=1/30,setpts=N[a];[1:v]trim=start_frame=98:end_frame=698,settb=1/30,setpts=N[b];[a][b]psnr" -f null - 2>&1 | grep -oE "average:[0-9.]+" | tail -1

echo ""
echo "=== 4. 干净聚合对比（源[100,8890) vs 文件[98,8888)，8790 帧）==="
for spec in "$Q/qA_serial.mp4|faster（qA 串行）" "$T/qM_medium.mp4|medium" "$T/qV_veryfast.mp4|veryfast" "$Q/qB_parallel.mkv|并行（faster×4）"; do
  P="${spec%%|*}"; L="${spec##*|}"
  s=$("$CAT" -hide_banner -nostdin -i "$V" -i "$P" -filter_complex "[0:v]trim=start_frame=100:end_frame=8890,settb=1/30,setpts=N[a];[1:v]trim=start_frame=98:end_frame=8888,settb=1/30,setpts=N[b];[a][b]ssim" -f null - 2>&1 | grep -oE "All:[0-9.]+" | tail -1 | sed 's/All://')
  r=$("$CAT" -hide_banner -nostdin -i "$V" -i "$P" -filter_complex "[0:v]trim=start_frame=100:end_frame=8890,settb=1/30,setpts=N[a];[1:v]trim=start_frame=98:end_frame=8888,settb=1/30,setpts=N[b];[a][b]psnr" -f null - 2>&1 | grep -oE "average:[0-9.]+" | tail -1 | sed 's/average://')
  echo "  [$L] SSIM $s · PSNR $r"
done
echo ""
echo "==== B99d 完成 ===="
