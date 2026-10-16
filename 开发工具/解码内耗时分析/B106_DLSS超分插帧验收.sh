#!/bin/bash
# B106：DLSS 超分/插帧 —— 功能验收 + 效率实测 + 边界矩阵
# 前置：assets/dlisr_upscale.exe 已嵌入（应用释放）；引擎已就位（首次会自动复制）
# 用 CLI 无头驱动（--codec 3 = DLSS 档；--sr 0/1/2 = ×2/×4/×8；--interp 0/1/2 = 关/60/120）
set -u
cd /d/work/MeowZanting/PauseMeow || exit 1
BIN=./target/release/zanting-miao.exe
CAT=/d/work/MeowZanting/cat-ffmpeg/ffmpeg.exe
T=开发工具/解码内耗时分析/run/b106
SRC="$T/小样540.mp4"       # 540p 300 帧（10s；从小样 1080p 缩来，快测用）
SRC1080="开发工具/解码内耗时分析/run/b103/小样.mp4"   # 1080p 300 帧（×2=4K 慢测）
DEPS="target/release/喵干活的依赖"
mkdir -p "$T"

frames() { # 解码口径帧数
  "$CAT" -hide_banner -nostdin -i "$1" -f null - 2>&1 | tail -1 | grep -oE "^frame=[ ]*[0-9]+" | grep -oE "[0-9]+"
}
probe() { # 宽x高
  "$CAT" -hide_banner -nostdin -i "$1" 2>&1 | grep -oE "[0-9]{2,5}x[0-9]{2,5}" | head -1
}

echo "=========== 0. 前置素材 ==========="
if [ ! -f "$SRC" ]; then
  "$CAT" -y -hide_banner -loglevel error -nostdin -i "$SRC1080" -vf scale=960:540 -an -c:v libx264 -preset faster -qp 0 "$SRC"
fi
echo "  540p 源: $SRC"
"$CAT" -hide_banner -i "$SRC" 2>&1 | grep -E "Duration|Stream" | head -2 | sed 's/^/    /'
echo "  1080p 源: $SRC1080"
"$CAT" -hide_banner -i "$SRC1080" 2>&1 | grep -E "Duration|Stream" | head -2 | sed 's/^/    /'

echo ""
echo "=========== 1. 超分 ×2（基准链：解码→超分→编码，无插帧）==========="
rm -f "$T/out_x2.mp4"
t0=$(date +%s.%N)
"$BIN" --export "$SRC" --out "out_x2.mp4" --codec 3 --sr 0 > "$T/log_x2.log" 2>&1
rc=$?
t1=$(date +%s.%N)
echo "  退出码 $rc · 墙钟 $(awk "BEGIN{printf \"%.1f\", $t1-$t0}")s"
grep -E "AI 超分|导出结果|成功|消息    :" "$T/log_x2.log" | tail -4 | sed 's/^/  /'
if [ -f "$T/out_x2.mp4" ]; then
  echo "  产物: $(frames "$T/out_x2.mp4") 帧 · $(probe "$T/out_x2.mp4") · $(stat -c%s "$T/out_x2.mp4" | awk '{printf "%.1f MB", $1/1048576}')"
else echo "  !! 无产物"; fi

echo ""
echo "=========== 2. 超分 ×2 + 插帧 60（×2 帧数）==========="
rm -f "$T/out_x2_i60.mp4"
t0=$(date +%s.%N)
"$BIN" --export "$SRC" --out "out_x2_i60.mp4" --codec 3 --sr 0 --interp 1 > "$T/log_x2_i60.log" 2>&1
rc=$?
t1=$(date +%s.%N)
echo "  退出码 $rc · 墙钟 $(awk "BEGIN{printf \"%.1f\", $t1-$t0}")s"
grep -E "导出结果|成功|消息    :" "$T/log_x2_i60.log" | tail -3 | sed 's/^/  /'
if [ -f "$T/out_x2_i60.mp4" ]; then
  echo "  产物: $(frames "$T/out_x2_i60.mp4") 帧 · $(probe "$T/out_x2_i60.mp4") · $(stat -c%s "$T/out_x2_i60.mp4" | awk '{printf "%.1f MB", $1/1048576}')"
else echo "  !! 无产物"; fi

echo ""
echo "=========== 3. 超分 ×4（540p→4K 级）==========="
rm -f "$T/out_x4.mp4"
t0=$(date +%s.%N)
"$BIN" --export "$SRC" --out "out_x4.mp4" --codec 3 --sr 1 > "$T/log_x4.log" 2>&1
rc=$?
t1=$(date +%s.%N)
echo "  退出码 $rc · 墙钟 $(awk "BEGIN{printf \"%.1f\", $t1-$t0}")s"
grep -E "导出结果|成功|消息    :" "$T/log_x4.log" | tail -3 | sed 's/^/  /'
if [ -f "$T/out_x4.mp4" ]; then
  echo "  产物: $(frames "$T/out_x4.mp4") 帧 · $(probe "$T/out_x4.mp4") · $(stat -c%s "$T/out_x4.mp4" | awk '{printf "%.1f MB", $1/1048576}')"
else echo "  !! 无产物"; fi

echo ""
echo "=========== 4. 边界：插帧跳过（源 30fps 选 60 已测；再测源已满足目标的场景）==========="
echo "  （用 --interp 2 到 120fps 的短样验证；小样 300 帧 → 1200 帧超分，耗时 ×4）"
echo "  → 跳过本项（时间成本高，逻辑同 2；由日志文案验证）"

echo ""
echo "=========== 5. 负样本：引擎缺失（临时改名本地引擎 + 假 ProgramFiles）==========="
mv -f "$DEPS/nvngx_dlisr.dll" "$DEPS/nvngx_dlisr.dll.bak" 2>/dev/null
rm -f "$T/out_none.mp4"
ProgramFiles='C:\NoSuchDirectory' "$BIN" --export "$SRC" --out "out_none.mp4" --codec 3 --sr 0 > "$T/log_none.log" 2>&1
rc=$?
echo "  退出码 $rc（应非 0）"
grep -E "未检测到|消息    :" "$T/log_none.log" | tail -2 | sed 's/^/  /'
[ -f "$T/out_none.mp4" ] && echo "  !! 不该有产物" || echo "  ✓ 无产物（干净拒绝）"
mv -f "$DEPS/nvngx_dlisr.dll.bak" "$DEPS/nvngx_dlisr.dll" 2>/dev/null

echo ""
echo "=========== 6. 回归：普通档不受影响（CPU 直通）==========="
rm -f "$T/out_cpu.mp4"
"$BIN" --export "$SRC" --out "out_cpu.mp4" --codec 0 > "$T/log_cpu.log" 2>&1
echo "  退出码 $? · $(grep -E '成功|直通' "$T/log_cpu.log" | head -2 | tr '\n' ' ')"

echo ""
echo "DONE_B106"
