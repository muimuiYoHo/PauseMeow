#!/bin/bash
# B90b：多格式输入现状摸底（当前链路跑分析+剪切导出）
set -u
cd /d/work/MeowZanting/PauseMeow || exit 1
CAT=/d/work/MeowZanting/cat-ffmpeg/ffmpeg.exe
D=测试集/多格式
OUT=开发工具/解码内耗时分析/run
BIN=./target/release/zanting-miao.exe

for f in mkv_hevc.mkv mov_h264.mov avi_mpeg4.avi flv_h264.flv webm_vp9.webm ts_h264.ts 混搭三轨.mkv; do
  echo "########## $f ##########"
  "$BIN" --export "$D/$f" --out "out_$f.mp4" > "$OUT/b90_$f.log" 2>&1
  echo "  退出码: $?"
  grep -E "分析完成|耗时      |吞吐|暂停段|拟删除|确定误删|直通|失败|错误|Error" "$OUT/b90_$f.log" | head -6 | sed 's/^/  /'
  if [ -f "$D/out_$f.mp4" ]; then
    echo "  --- 产物 ---"
    "$CAT" -hide_banner -i "$D/out_$f.mp4" 2>&1 | grep -E "Duration|Stream" | sed 's/^/    /'
  else
    echo "  ✗ 无产物"
  fi
  echo
done
