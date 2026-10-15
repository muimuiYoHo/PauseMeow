#!/usr/bin/env bash
# B78：原版 ffmpeg 分片下载 断点续传验收（与 mui 共用同一核心）
set -u
cd /d/work/MeowZanting/PauseMeow || exit 1
DEPS="target/release/喵干活的依赖"

echo "=== ⓪ 状态 ==="
ls -la "$DEPS/ffmpeg.exe" 2>/dev/null || echo "  （收纳目录暂无 ffmpeg.exe）"
ls "$DEPS/.zt-ffmpeg-parts/" 2>/dev/null || echo "  （无分片缓存）"

echo
echo "=== ① 中断：timeout 8 强杀 ==="
timeout 8 ./target/release/zanting-miao.exe --ffget > /tmp/b78_cut.out 2>&1
echo "  exit=$?（124 = 被杀）"
echo "  被杀时进度:"
tail -2 /tmp/b78_cut.out | sed 's/^/    /'
echo "  断点缓存（完整片=8763802，末片=8763798）："
ls -la "$DEPS/.zt-ffmpeg-parts/" 2>/dev/null | tail -8

echo
echo "=== ② 续传：完整重跑（第一行进度应 > 0）==="
./target/release/zanting-miao.exe --ffget 2>&1 | head -5 | sed 's/^/    /'
echo "    ..."
./target/release/zanting-miao.exe --ffget 2>&1 | tail -4 | sed 's/^/    /'

echo
echo "=== ③ 终检 ==="
D="$DEPS/ffmpeg.exe"
if [ -f "$D" ]; then
  echo "  尺寸: $(stat -c%s "$D")（期望 87638016）"
  SHA=$(sha256sum "$D" | cut -d' ' -f1)
  echo "  SHA : $SHA"
  [ "$SHA" = "2ce797a0f88d7f067180338fb227f7b1928ea727bd9a4d7a1d022f7c52af71a3" ] && echo "  ✓ SHA 与权威（cat-ffmpeg）一致" || echo "  ✗ SHA 不符！"
  "$D" -hide_banner -version 2>&1 | head -1 | sed 's/^/  运行: /'
else
  echo "  ✗ 未落盘"
fi
ls "$DEPS/.zt-ffmpeg-parts/" 2>/dev/null && echo "  ⚠️ 缓存残留" || echo "  ✓ 缓存已清空"
