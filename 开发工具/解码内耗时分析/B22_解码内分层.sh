#!/bin/bash
# B22 解码内耗时分层 —— 生产 4 段配置（界 [0,7111,14224,21334]，前缀 18，尾窗 8+4）
#
# 四层剥离（每层是下层的超集，相邻差值 = 该层成本）：
#   V0 纯解码：-f null，无滤镜              → 解码地板
#   V1 +滤镜：-f null + VF_合并             → 滤镜链成本 = V1−V0
#   V2 +序列化：rawvideo gray → NUL 设备     → 序列化成本 = V2−V1
#   V3 +管道：rawvideo gray → 真管道（cat 全速排空）→ 管道成本 = V3−V2
# V4 首帧单跑（串行，无争抢）：spawn + seek + 首帧
# V5 首帧 4 并行：争抢下的启动（对照生产「启动(spawn→首帧)」）
#
# 用法: bash B22_解码内分层.sh [轮数=2]
# 产物: run/ 下每进程 stderr 日志（含 -benchmark 的 utime/stime/rtime）
cd /d/work/MeowZanting/PauseMeow || exit 1
FF=/d/work/MeowZanting/cat-ffmpeg/ffmpeg.exe
# V3 的管道排空器：用 python 大块读（msys 的 cat 太慢——42s 假阴性的教训）
PY=/c/Users/35845/.workbuddy/binaries/python/versions/3.13.12/python.exe
V="测试集/通用-1.mp4"
VF='split[a][b];[a]format=yuv420p,scale=400:225:flags=area,format=gray[a1];[b]format=yuv420p,crop=360:150:1560:0,format=gray[b1];[b1]pad=400:150:0:0[b2];[a1][b2]vstack'
D=开发工具/解码内耗时分析
OUT=$D/run
mkdir -p "$OUT"
ROUNDS=${1:-2}
SS=(0 236.433333 473.533333 710.533333)
NF=(7119 7143 7140 7140)

agg() { # $1=tag $2=round —— 汇总该轮所有进程的 bench 行
  awk '/bench:/{for(i=1;i<=NF;i++){if($i ~ /^utime=/){split($i,a,"=");u+=a[2]+0} if($i ~ /^stime=/){split($i,a,"=");s+=a[2]+0} if($i ~ /^rtime=/){split($i,a,"=");t=a[2]+0; if(t>r)r=t}}} END{printf "    CPU 合计 %6.1fs（u%.1f + s%.1f）· 最慢进程 rtime %6.2fs\n",u+s,u,s,r}' \
    "$OUT"/${1}_r${2}_*.log
}

one_round() { # $1=round
  local r=$1 v k t0 t1 a b
  local -a PRE FILT OUTARGS
  for v in V0 V1 V2 V3; do
    rm -f "$OUT"/${v}_r${r}_*.log
    t0=$(date +%s.%N)
    for k in 0 1 2 3; do
      PRE=(); FILT=(); OUTARGS=()
      [ "${SS[$k]}" != "0" ] && PRE=(-ss "${SS[$k]}")
      [ "$v" != "V0" ] && FILT=(-vf "$VF")
      case $v in
        V0|V1) OUTARGS=(-f null -) ;;
        V2)    OUTARGS=(-f rawvideo -pix_fmt gray NUL) ;;
        V3)    OUTARGS=(-f rawvideo -pix_fmt gray -) ;;
      esac
      if [ "$v" = "V3" ]; then
        "$FF" -hide_banner -nostats -benchmark -nostdin -skip_loop_filter all -threads 16 "${PRE[@]}" -i "$V" -frames:v "${NF[$k]}" "${FILT[@]}" "${OUTARGS[@]}" 2>"$OUT/${v}_r${r}_$k.log" | "$PY" -c "import sys
b = sys.stdin.buffer
while True:
    d = b.read(1048576)
    if not d: break" > /dev/null &
      else
        "$FF" -hide_banner -nostats -benchmark -nostdin -skip_loop_filter all -threads 16 "${PRE[@]}" -i "$V" -frames:v "${NF[$k]}" "${FILT[@]}" "${OUTARGS[@]}" > /dev/null 2>"$OUT/${v}_r${r}_$k.log" &
      fi
    done
    wait
    t1=$(date +%s.%N)
    awk "BEGIN{printf \"  [%s r%d] 墙钟 %6.2f s\n\", \"$v\", $r, $t1-$t0}"
    agg "$v" "$r"
  done

  # V4 首帧单跑（串行）
  t0=$(date +%s.%N)
  for k in 0 1 2 3; do
    PRE=(); [ "${SS[$k]}" != "0" ] && PRE=(-ss "${SS[$k]}")
    a=$(date +%s.%N)
    "$FF" -hide_banner -loglevel error -nostdin -skip_loop_filter all -threads 16 "${PRE[@]}" -i "$V" -frames:v 1 -vf "$VF" -f rawvideo -pix_fmt gray NUL > /dev/null 2>&1
    b=$(date +%s.%N)
    awk "BEGIN{printf \"  [V4] 段%d 首帧单跑 %.3f s\n\", $k, $b-$a}"
  done
  t1=$(date +%s.%N)
  awk "BEGIN{printf \"  [V4] 4 段串行合计 %.2f s\n\", $t1-$t0}"

  # V5 首帧 4 并行
  rm -f "$OUT"/V5_r${r}_*.log
  t0=$(date +%s.%N)
  for k in 0 1 2 3; do
    PRE=(); [ "${SS[$k]}" != "0" ] && PRE=(-ss "${SS[$k]}")
    "$FF" -hide_banner -nostats -benchmark -nostdin -skip_loop_filter all -threads 16 "${PRE[@]}" -i "$V" -frames:v 1 -vf "$VF" -f rawvideo -pix_fmt gray NUL > /dev/null 2>"$OUT/V5_r${r}_$k.log" &
  done
  wait
  t1=$(date +%s.%N)
  awk "BEGIN{printf \"  [V5] 首帧 4 并行墙钟 %6.2f s\n\", $t1-$t0}"
  agg V5 "$r"
}

echo "======== 解码内耗时分层（$ROUNDS 轮）========"
for r in $(seq 1 "$ROUNDS"); do
  echo "──────── 轮 $r ────────"
  one_round "$r"
done
echo "======== 完成；日志在 $OUT ========"
