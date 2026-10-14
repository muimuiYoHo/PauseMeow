#!/bin/bash
# A 复验（2026-10-14）：段版超订三配置交错 3 轮 + 单管道支点 + 帧差一致性
# 等价手法（无需改码）：每段线程 = cthreads / seg
# ⚠️ 教训：bash 变量名只允许 ASCII —— 本脚本全英文标识符，中文只出现在字符串里
set -u
cd /d/work/MeowZanting/PauseMeow
EXE=./target/release/zanting-miao.exe
V="测试集/通用-1.mp4"
LOG="开发工具/ffmpeg解码调查/A_复验_log.txt"
say() { echo "$@" | tee -a "$LOG"; }

run_one() { # $1=name $2=cthreads $3=seg (seg=0 -> single pipe)
  local name=$1 T=$2 S=$3 line
  if [ "$S" = "0" ]; then
    line=$($EXE --bench "$V" --cthreads "$T" 2>&1 | grep -E "合并链 用时|吞吐" | tr '\n' ' ' | sed 's/  */ /g')
  else
    line=$($EXE --bench "$V" --cthreads "$T" --seg "$S" 2>&1 | grep -E "段版合并链 用时|吞吐" | tr '\n' ' ' | sed 's/  */ /g')
  fi
  say "${name} | ${line}"
}

say "======== A 复验 $(date '+%m-%d %H:%M:%S') ========"
say "--- 支点：单管道 32T ---"
run_one "支点基线" 32 0; sleep 8
for r in 1 2 3; do
  say "--- 轮 $r ---"
  run_one "4×8 " 32 4; sleep 8
  run_one "8×8 " 64 8; sleep 8
  run_one "4×16" 64 4; sleep 8
done
say "--- 一致性（ZT_DIFFS 帧差落盘 + cmp）---"
rm -f /tmp/A_base.txt /tmp/A_8x8.txt /tmp/A_4x16.txt
ZT_DIFFS=/tmp/A_base.txt $EXE --bench "$V" --cthreads 32 >/dev/null 2>&1
ZT_DIFFS=/tmp/A_8x8.txt  $EXE --bench "$V" --cthreads 64 --seg 8 >/dev/null 2>&1
ZT_DIFFS=/tmp/A_4x16.txt $EXE --bench "$V" --cthreads 64 --seg 4 >/dev/null 2>&1
if cmp -s /tmp/A_base.txt /tmp/A_8x8.txt; then say "一致性：8×8 = 单管道 逐字节一致 ✓"; else say "一致性：8×8 与单管道不一致 ✗"; fi
if cmp -s /tmp/A_base.txt /tmp/A_4x16.txt; then say "一致性：4×16 = 单管道 逐字节一致 ✓"; else say "一致性：4×16 与单管道不一致 ✗"; fi
say "======== 结束 $(date '+%H:%M:%S') ========"
