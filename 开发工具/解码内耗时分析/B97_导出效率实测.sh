#!/bin/bash
# B97：当前导出效率实测（v4 mui + 静默降8 版）
# 素材：通用-1.mp4（28432 帧 @30fps ≈ 15.8 分钟内容）
# 配置 A = CPU 重编码（默认 libx264）；B = GPU HEVC（hevc_nvenc）；
# 交错 2 轮（A B A B，抗慢窗口）；C = 直通参考（--snap，单跑）。
set -u
cd /d/work/MeowZanting/PauseMeow || exit 1
BIN=./target/release/zanting-miao.exe
V=测试集/通用-1.mp4
T=开发工具/解码内耗时分析/run/b97
ROOT=D:/work/MeowZanting/PauseMeow
mkdir -p "$T"

run() {
  local tag=$1; shift
  rm -f "$ROOT/$T/out_$tag.mp4"
  local t0=$(date +%s)
  "$BIN" --export "$V" --out "$ROOT/$T/out_$tag.mp4" "$@" > "$T/log_$tag.log" 2>&1
  local t1=$(date +%s)
  echo "==== $tag（含分析全程 $((t1-t0))s）===="
  grep -E "重编码完成|直通完成" "$T/log_$tag.log" | tail -1 | sed 's/^ *//'
  grep -E "× 实时" "$T/log_$tag.log" | tail -1
  [ -f "$ROOT/$T/out_$tag.mp4" ] && ls -la "$ROOT/$T/out_$tag.mp4" | awk '{printf "  产物: %.1f MB\n", $5/1048576}' || echo "  ✗ 无产物"
  echo ""
}

run cpu1 --no-copy
run gpu1 --no-copy --codec 1 --format 2
run cpu2 --no-copy
run gpu2 --no-copy --codec 1 --format 2
run snap --snap

echo "==== B97 完成 ===="
