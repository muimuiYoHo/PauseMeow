#!/bin/bash
# B94：flv 修复验收（抽片段帧数校验 + s=0 省略 -ss）+ mp4 直通回归
# 修复点：export.rs 直通导出①（帧数校验 + s=0 跳过 -ss）、音频复制流剪接（0 值 seek 省略）
set -u
cd /d/work/MeowZanting/PauseMeow || exit 1
CAT=/d/work/MeowZanting/cat-ffmpeg/ffmpeg.exe
BIN=./target/release/zanting-miao.exe
OUT=开发工具/解码内耗时分析/run
F=测试集/多格式/flv_h264.flv
V=测试集/通用-1.mp4

frames() { "$CAT" -hide_banner -nostdin -i "$1" -map 0:v -c copy -f null - 2>&1 | tail -1 | grep -oE "frame=[ ]*[0-9]+" | grep -oE "[0-9]+"; }

echo "=== ① flv 全保留导出（s=0 省略 -ss 的修复验证；旧 bug 产物 650 帧）==="
"$BIN" --export "$F" --out out_b94_flv.mp4 > "$OUT/b94_flv.log" 2>&1
echo "  退出码: $?"
grep -E "直通|帧数校验|消息|完整音频" "$OUT/b94_flv.log" | grep -vE "^\s*\[" | head -6
PF=测试集/多格式/out_b94_flv.mp4
if [ -f "$PF" ]; then
  echo "  产物帧数: $(frames "$PF")（源 900；旧 bug = 650）"
  "$CAT" -hide_banner -i "$PF" 2>&1 | grep -E "Duration|Stream" | sed 's/^/    /'
else
  echo "  ✗ 产物不存在，实际："; ls 测试集/多格式/ | grep b94 | sed 's/^/    /'
fi

echo
echo "=== ② 负样本留档：s>0 的 flv 抽片段（修复代码应拦截的组合）==="
"$CAT" -y -hide_banner -loglevel error -nostdin -ss 8.333333 -to 30.033333 -i "$F" -c copy -an "$OUT/b94_neg.mkv" 2>/dev/null
echo "  -ss 8.333 -to 30.033 抽片段帧数: $(frames "$OUT/b94_neg.mkv")（期望 650）→ 若不等，|差|>2 即判 Err 回退重编码"

echo
echo "=== ③ mp4 直通回归（--snap 吸附+直通；应 5 片段全过、零重编码）==="
"$BIN" --export "$V" --out out_b94_v_snap.mp4 --snap > "$OUT/b94_snap.log" 2>&1
echo "  退出码: $?"
grep -E "直通    :|抽片段 [0-9]|消息" "$OUT/b94_snap.log" | grep -vE "重编码|区块" | head -10
PV=测试集/out_b94_v_snap.mp4
if [ -f "$PV" ]; then
  echo "  产物帧数: $(frames "$PV")"
else
  echo "  ✗ 产物不存在"; ls 测试集/ | grep b94 | sed 's/^/    /'
fi

echo
echo "=== 完成 ==="
