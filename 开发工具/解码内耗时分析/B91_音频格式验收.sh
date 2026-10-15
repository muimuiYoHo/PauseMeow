#!/bin/bash
# B91：音频导出格式全路径验收（v2——英文变量名，msys bash 不支持中文变量）
set -u
cd /d/work/MeowZanting/PauseMeow || exit 1
CAT=/d/work/MeowZanting/cat-ffmpeg/ffmpeg.exe
D=测试集/多格式
OUT=开发工具/解码内耗时分析/run
BIN=./target/release/zanting-miao.exe

run_case() {
  local name="$1" src="$2" fmt="$3" ext="$4"
  echo "########## $name ##########"
  "$BIN" --export "$D/$src" --out "b91_$name.mp4" --audio-full --audio-format "$fmt" > "$OUT/b91_$name.log" 2>&1
  echo "  退出码: $?"
  grep -E "音频|完整|帧效率|实时" "$OUT/b91_$name.log" | grep -vE "^\s*\[|^\s*消息" | head -5 | sed 's/^/  /'
  local file="$D/b91_$name.$ext"
  if [ -f "$file" ]; then
    echo "  --- 产物 b91_$name.$ext ---"
    "$CAT" -hide_banner -i "$file" 2>&1 | grep -E "Duration|Stream" | sed 's/^/    /'
  else
    echo "  ✗ 期望文件不存在，实际产物："
    ls "$D/" | grep "b91_$name" | sed 's/^/    /' || echo "    （无）"
  fi
  echo
}

echo "=========== ① 跟随原格式（复制路径）==========="
run_case aac_copy mkv_hevc.mkv 0 m4a
run_case ts_copy ts_h264.ts 0 m4a
run_case mp3_copy avi_mpeg4.avi 0 mp3

echo "=========== ② 跟随原格式（FLAC 兜底：opus 源）==========="
run_case opus_fallback webm_vp9.webm 0 flac

echo "=========== ③ 显式格式（转码）==========="
run_case fmt_flac mov_h264.mov 1 flac
run_case fmt_wav mov_h264.mov 2 wav
run_case fmt_mp3 mov_h264.mov 3 mp3
run_case fmt_aac mov_h264.mov 4 m4a

echo "=========== 汇总 =========="
ls -la 测试集/b91_*.m4a 测试集/b91_*.mp3 测试集/b91_*.flac 测试集/b91_*.wav 2>/dev/null | awk '{printf "  %8.1f KB  %s\n", $5/1024, $9}'
