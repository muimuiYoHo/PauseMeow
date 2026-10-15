#!/bin/bash
# B89：多轨保留 + 音频完整导出（MP3）+ 性能指标 —— 端到端验收
# 场景 A：默认跟随剪切（多轨应保留全部音轨；指标行出现）
# 场景 B：--audio-full 完整导出（成片无声 + 独立 MP3 + 日志）
set -u
cd /d/work/MeowZanting/PauseMeow || exit 1
CAT=/d/work/MeowZanting/cat-ffmpeg/ffmpeg.exe
M="测试集/多轨测试.mp4"
OUT=开发工具/解码内耗时分析/run

echo "===== 0) 构造多轨测试素材（40s，1 视频 + 2 音轨）====="
if [ ! -f "$M" ]; then
  "$CAT" -y -hide_banner -loglevel error \
    -f lavfi -i testsrc2=duration=40:size=640x360:rate=30 \
    -f lavfi -i sine=frequency=440:duration=40 \
    -f lavfi -i sine=frequency=880:duration=40 \
    -map 0:v -map 1:a -map 2:a \
    -c:v libx264 -preset veryfast -crf 23 -c:a aac -b:a 96k \
    "$M"
  echo "  素材已生成"
else
  echo "  素材已存在（跳过生成）"
fi
echo "--- 源流信息 ---"
"$CAT" -hide_banner -i "$M" 2>&1 | grep -E "Stream|Duration" | sed 's/^/  /'

echo
echo "===== A) 默认跟随剪切导出（多轨应保留）====="
./target/release/zanting-miao.exe --export "$M" --out b89_a.mp4 > "$OUT/b89_a.log" 2>&1
echo "  退出码: $?"
grep -E "音频|直通|完成|帧效率|实时|完整" "$OUT/b89_a.log" | head -8 | sed 's/^/  /'
echo "--- 产物流信息（应有 2 条 Audio）---"
"$CAT" -hide_banner -i "测试集/b89_a.mp4" 2>&1 | grep -E "Stream|Duration" | sed 's/^/  /'

echo
echo "===== B) 完整导出（--audio-full，成片无声 + 独立 MP3）====="
./target/release/zanting-miao.exe --export "$M" --out b89_b.mp4 --audio-full > "$OUT/b89_b.log" 2>&1
echo "  退出码: $?"
grep -E "音频|直通|完成|帧效率|实时|完整|MP3" "$OUT/b89_b.log" | head -10 | sed 's/^/  /'
echo "--- 成片流信息（应无 Audio 轨）---"
"$CAT" -hide_banner -i "测试集/b89_b.mp4" 2>&1 | grep -E "Stream|Duration" | sed 's/^/  /'
echo "--- 独立 MP3（应存在、约 40s、能解码）---"
ls -la "测试集/b89_b.mp3" 2>/dev/null | sed 's/^/  /'
"$CAT" -hide_banner -i "测试集/b89_b.mp3" 2>&1 | grep -E "Stream|Duration" | sed 's/^/  /'

echo
echo "===== C) 地板缓存（帧效率基准）====="
ls -la "target/release/喵干活的依赖/zanting-miao.floor.ini" 2>/dev/null && cat "target/release/喵干活的依赖/zanting-miao.floor.ini" | sed 's/^/  /'
