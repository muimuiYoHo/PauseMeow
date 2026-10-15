#!/usr/bin/env bash
# B75：收纳目录 + 分片下载 + 断点续传 端到端验收
#  ① 旧位置文件移走（供兼容测试）→ 模拟"什么都没装过"的干净状态
#  ② 中断测试：下 4 秒强杀 → 看断点缓存（应有 1~3 个完整片）
#  ③ 续传测试：重跑 → 应跳过已完片（进度从断点起跳；日志无「从头」迹象）
#  ④ 完整校验：落盘到「喵干活的依赖/ffmpeg_mui.exe」+ SHA256 == 定稿
set -u
cd /d/work/MeowZanting/PauseMeow || exit 1
DEPS="target/release/喵干活的依赖"

echo "=== ⓪ 状态侦察 ==="
echo "- 旧位置（exe 旁）:"; ls -la target/release/ffmpeg_mui.exe 2>/dev/null || echo "  （无）"
echo "- 收纳目录:"; ls -la "$DEPS" 2>/dev/null || echo "  （无）"

echo
echo "=== ① 旧位置文件移走（备份到 /d/ffcmp，供稍后兼容测试）==="
if [ -f target/release/ffmpeg_mui.exe ]; then
  mv target/release/ffmpeg_mui.exe /d/ffcmp/ffmpeg_mui_old.exe
  echo "  已移走 → /d/ffcmp/ffmpeg_mui_old.exe"
fi
if [ -f /d/ffcmp/ffmpeg_mui_old.exe ]; then
  echo "  备份尺寸: $(stat -c%s /d/ffcmp/ffmpeg_mui_old.exe)"
fi

echo
echo "=== ② 中断测试：跑 4 秒强杀（模拟下载中途退出）==="
timeout 4 ./target/release/zanting-miao.exe --ffget-mui > /tmp/b75_cut.out 2>&1
echo "  exit=$?（124 = timeout 杀掉，符合预期）"
echo "  断点缓存内容:"
ls -la "$DEPS/.zt-ffmpeg_mui-parts/" 2>/dev/null | tail -6 || echo "  （无缓存目录 —— 4 秒可能一片都没下完）"

echo
echo "=== ③ 续传测试：重跑完整下载 ==="
./target/release/zanting-miao.exe --ffget-mui 2>&1 | tail -8

echo
echo "=== ④ 完整校验 ==="
ls -la "$DEPS/"
echo "  SHA256:"
sha256sum "$DEPS/ffmpeg_mui.exe" 2>/dev/null
echo "  期望  : 660bdfc15921f4abdc55ebd792770d5ad6b362d417a278471a153f79d9f628c1"
echo "  可执行性:"
"$DEPS/ffmpeg_mui.exe" -hide_banner -version 2>&1 | head -1 || echo "  ✗ 跑不起来"
echo "  分片缓存应已清空:"
ls "$DEPS/.zt-ffmpeg_mui-parts/" 2>/dev/null && echo "  ⚠️ 还有残留" || echo "  ✓ 已清空"
echo "  直链 .part 应不存在:"
ls "$DEPS/ffmpeg_mui.exe.part" 2>/dev/null && echo "  ⚠️ 有残留" || echo "  ✓ 无"
