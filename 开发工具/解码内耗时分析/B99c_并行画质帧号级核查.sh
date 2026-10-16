#!/bin/bash
# B99c：并行画质的「帧号（内容）级」精确核查（v2）
#
# ⚠️ v1 教训（日志存 b99c_v1_时间基陷阱_bad.log）：跨容器比较（mp4 源 vs mkv 产物）
#    时时间基不同（mp4 常见 tbn=15360，mkv tbn=1000），直接 setpts=N 会让 framesync
#    按"物理时间"错配（帧 k 配到对方帧 k/30），结果全是伪值。必须先 settb=1/30 归一
#    时间基、再 setpts=N 按帧号配对。
#
# 帧号映射（由构造确定 + v1 实测验证）：qA[k] = qB[k] = S[k+2]
#   （源开头 2 个怪癖帧被 CFR 去重/去跳号；qA 与 qB 内容序列完全一致）
set -u
cd /d/work/MeowZanting/PauseMeow || exit 1
CAT=/d/work/MeowZanting/cat-ffmpeg/ffmpeg.exe
V=测试集/通用-1.mp4
Q=开发工具/解码内耗时分析/run/b99b
N=200

chain() { # 左起 右起 帧数 → filter_complex 前缀
  echo "[0:v]trim=start_frame=$1:end_frame=$(( $1 + $3 )),settb=1/30,setpts=N[a];[1:v]trim=start_frame=$2:end_frame=$(( $2 + $3 )),settb=1/30,setpts=N[b]"
}
ssim_n() { "$CAT" -hide_banner -nostdin -i "$1" -i "$3" -filter_complex "$(chain $2 $4 $5);[a][b]ssim" -f null - 2>&1 | grep -oE "All:[0-9.]+" | tail -1 | sed 's/All://'; }
psnr_n() { "$CAT" -hide_banner -nostdin -i "$1" -i "$3" -filter_complex "$(chain $2 $4 $5);[a][b]psnr" -f null - 2>&1 | grep -oE "average:[0-9.]+" | tail -1 | sed 's/average://'; }

echo "=== ⓪ 时间基诊断（陷阱确认）==="
for f in "$V" "$Q/qA_serial.mp4" "$Q/qB_parallel.mkv"; do
  echo -n "  $f : "
  "$CAT" -hide_banner -loglevel debug -nostdin -i "$f" -frames:v 1 -f null - 2>&1 | grep -m1 -oE "[0-9.]+ tbr, [0-9.]+k? tbn"
done

echo ""
echo "=== ⓪b qB 索引 sanity（M=2800 扫描；预期 -2 峰值）==="
for sh in -4 -3 -2 -1 0; do
  echo "  shift=$sh : SSIM $(ssim_n "$V" 2800 "$Q/qB_parallel.mkv" $((2800+sh)) 120)"
done

echo ""
echo "=== ① 区域质量（帧号配对：源[M..] vs 文件[M-2..]，N=$N）==="
for M in 400 2800 5000 7300; do
  for f in qA_serial.mp4 qB_parallel.mkv; do
    s=$(ssim_n "$V" $M "$Q/$f" $((M-2)) $N)
    r=$(psnr_n "$V" $M "$Q/$f" $((M-2)) $N)
    echo "  M=$M [$f] SSIM $s · PSNR $r"
  done
done

echo ""
echo "=== ①b 大窗聚合（源[100,8890) vs 文件[98,8888)，8790 帧）==="
for f in qA_serial.mp4 qB_parallel.mkv; do
  s=$(ssim_n "$V" 100 "$Q/$f" 98 8790)
  r=$(psnr_n "$V" 100 "$Q/$f" 98 8790)
  echo "  [$f] SSIM $s · PSNR $r"
done

echo ""
echo "=== ② qA vs qB 帧号配对（内容一致，直接互比）==="
s=$(ssim_n "$Q/qA_serial.mp4" 0 "$Q/qB_parallel.mkv" 0 8998)
r=$(psnr_n "$Q/qA_serial.mp4" 0 "$Q/qB_parallel.mkv" 0 8998)
echo "  [整体 8998 帧] SSIM $s · PSNR $r"
for spec in "1000 200" "2228 40" "4478 40" "6728 40" "7488 200"; do
  set -- $spec
  echo "  窗口[帧$1,+$2): $(ssim_n "$Q/qA_serial.mp4" $1 "$Q/qB_parallel.mkv" $1 $2)"
done
echo ""
echo "==== B99c v2 完成 ===="
