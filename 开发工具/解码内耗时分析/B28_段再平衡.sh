#!/bin/bash
# B28: 段再平衡探针 —— 标准均分 [0,7111,14224,21334] vs 内容再平衡 [0,7260,14560,21320]
# 依据：慢段 = S=14224（内容每帧 +8%），按「各段工作总量相等」重划边界
# CLI V2 口径（4 并行 rawvideo→NUL，-benchmark），交错 ×2
cd /d/work/MeowZanting/PauseMeow || exit 1
FF=/d/work/MeowZanting/cat-ffmpeg/ffmpeg.exe
V="测试集/通用-1.mp4"
VF='split[a][b];[a]format=yuv420p,scale=400:225:flags=area,format=gray[a1];[b]format=yuv420p,crop=360:150:1560:0,format=gray[b1];[b1]pad=400:150:0:0[b2];[a1][b2]vstack'
OUT=开发工具/解码内耗时分析/run
mkdir -p "$OUT"

STD_SS=(0 236.433333 473.533333 710.533333)
STD_NF=(7119 7143 7140 7140)
RB_SS=(0 241.400000 484.733333 710.066667)
RB_NF=(7268 7330 6790 7142)

run_set() { # $1 标签 $2 ss数组名 $3 nf数组名
  local tag=$1
  local -n SS=$2
  local -n NF=$3
  rm -f "$OUT"/b28_${tag}_*.log
  local t0=$(date +%s.%N)
  for k in 0 1 2 3; do
    local PRE=()
    [ "${SS[$k]}" != "0" ] && PRE=(-ss "${SS[$k]}")
    "$FF" -hide_banner -nostats -benchmark -nostdin -skip_loop_filter all -threads 16 "${PRE[@]}" -i "$V" -frames:v "${NF[$k]}" -vf "$VF" -f rawvideo -pix_fmt gray NUL > /dev/null 2>"$OUT/b28_${tag}_$k.log" &
  done
  wait
  local t1=$(date +%s.%N)
  awk "BEGIN{printf \"  [%s] 墙钟 %6.2f s\n\", \"$tag\", $t1-$t0}"
  grep -h "bench: utime" "$OUT"/b28_${tag}_*.log | sed 's/^/    /'
}

for r in 1 2; do
  echo "──── 轮 $r ────"
  run_set "std_r$r" STD_SS STD_NF
  run_set "rb_r$r" RB_SS RB_NF
done
