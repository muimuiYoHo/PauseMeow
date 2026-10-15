#!/bin/bash
# B88：直通路径「真值」测试 —— 临时移开 mui（引擎回退 cat）后跑 --snap 直通
# 目的：验证直通链本身是否完好（若 mui 在位则 showinfo/concat 缺失导致静默失效）
set -u
cd /d/work/MeowZanting/PauseMeow || exit 1
DEPS="target/release/喵干活的依赖"
OUT=开发工具/解码内耗时分析/run

# 保险：无论如何退出都把 mui 放回去
restore() {
  if [ -f /d/ffcmp/mui_hold.exe ]; then
    mv /d/ffcmp/mui_hold.exe "$DEPS/ffmpeg_mui.exe"
    echo "（mui 已放回）"
  fi
}
trap restore EXIT

mv "$DEPS/ffmpeg_mui.exe" /d/ffcmp/mui_hold.exe
echo "mui 已移开（引擎回退 cat）—— sha256 核对："
ls -la "$DEPS/" | grep -E "ffmpeg"

echo
echo "===== --snap 直通测试（cat 引擎）====="
T0=$(date +%s.%N)
./target/release/zanting-miao.exe --export "测试集/通用-1.mp4" --out b2_snap_cat.mp4 --snap > "$OUT/b88_snap.log" 2>&1
RC=$?
T1=$(date +%s.%N)
echo "  退出码: $RC"
awk "BEGIN{printf \"  墙钟总: %.1f s\n\", $T1-$T0}"
echo "--- 关键日志 ---"
grep -E "吸附|直通|导出 →|导出结果|成功|失败|用时|音轨|音频|编码器|保留区段" "$OUT/b88_snap.log" | head -20
echo "--- 产物 ---"
ls -la "测试集/b2_snap_cat.mp4" 2>/dev/null || echo "  （无产物）"
