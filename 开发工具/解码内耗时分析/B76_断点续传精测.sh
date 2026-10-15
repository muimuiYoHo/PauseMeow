#!/usr/bin/env bash
# B76：断点续传精测 —— 短 timeout 强制中断 → 检查断点片 → 续传 → 校验
set -u
cd /d/work/MeowZanting/PauseMeow || exit 1
DEPS="target/release/喵干活的依赖"
mkdir -p /d/ffcmp/b76

echo "=== ① 清场（目标文件移到备份）==="
[ -f "$DEPS/ffmpeg_mui.exe" ] && mv "$DEPS/ffmpeg_mui.exe" /d/ffcmp/b76/ffmpeg_mui.bak.exe && echo "  目标已移走"
[ -d "$DEPS/.zt-ffmpeg_mui-parts" ] && mv "$DEPS/.zt-ffmpeg_mui-parts" /d/ffcmp/b76/parts_bak && echo "  旧缓存已移走"
echo "  清单: $(ls "$DEPS" 2>/dev/null | tr '\n' ' ')"

echo
echo "=== ② 中断：timeout 2 强杀 ==="
timeout 2 ./target/release/zanting-miao.exe --ffget-mui > /tmp/b76_cut.out 2>&1
echo "  exit=$? （124 = 被杀；0 = 2 秒内下完了，需更短 timeout）"
echo "  被杀时进度输出:"
tail -3 /tmp/b76_cut.out | sed 's/^/    /'
echo "  断点缓存（完整片=1709440）："
ls -la "$DEPS/.zt-ffmpeg_mui-parts/" 2>/dev/null | tail -6

echo
echo "=== ③ 续传：完整重跑（第一行进度应 > 0 = 从断点起跳）==="
./target/release/zanting-miao.exe --ffget-mui 2>&1 | head -6 | sed 's/^/    /'
echo "    ..."
./target/release/zanting-miao.exe --ffget-mui 2>&1 | tail -4 | sed 's/^/    /'

echo
echo "=== ④ 终检 ==="
D="$DEPS/ffmpeg_mui.exe"
if [ -f "$D" ]; then
  SZ=$(stat -c%s "$D")
  SHA=$(sha256sum "$D" | cut -d' ' -f1)
  echo "  尺寸: $SZ（期望 13675520）"
  echo "  SHA : $SHA"
  [ "$SHA" = "660bdfc15921f4abdc55ebd792770d5ad6b362d417a278471a153f79d9f628c1" ] && echo "  ✓ SHA 与定稿一致" || echo "  ✗ SHA 不符！"
else
  echo "  ✗ 未落盘"
fi
ls "$DEPS/.zt-ffmpeg_mui-parts/" 2>/dev/null && echo "  ⚠️ 缓存残留" || echo "  ✓ 缓存已清空"
