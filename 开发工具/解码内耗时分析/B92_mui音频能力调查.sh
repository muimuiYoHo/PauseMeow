#!/bin/bash
# B92：mui（min 构建）音频/导出链能力缺口实测
# 用导出代码里的**精确命令形态**逐条跑，确证「音频格式选择」在纯 mui 环境下的断点。
# 可用 MUI_BIN 覆盖被测引擎（默认 build_min；验收 build_min2 时：
#   MUI_BIN=/d/ProgramData/ffmpeg_mui/build_min2/ffmpeg.exe bash B92_mui音频能力调查.sh）
set -u
cd /d/work/MeowZanting/PauseMeow || exit 1
MUI=${MUI_BIN:-/d/ProgramData/ffmpeg_mui/build_min/ffmpeg.exe}
D=测试集/多格式
OUT=开发工具/解码内耗时分析/run/b92
mkdir -p "$OUT"

# 有音频源（aac）、mp3 源、opus 源、ts 源
SRC_AAC=测试集/通用-1.mp4
SRC_MKV=$D/mkv_hevc.mkv
SRC_AVI=$D/avi_mpeg4.avi
SRC_WEBM=$D/webm_vp9.webm
SRC_TS=$D/ts_h264.ts
SRC_MOV=$D/mov_h264.mov

ok=0; fail=0
run_case() {
  local name="$1"; shift
  local log="$OUT/$name.log"
  if "$MUI" -hide_banner -nostdin "$@" > /dev/null 2> "$log"; then
    echo "[OK]   $name"
    ok=$((ok+1))
  else
    local msg
    msg=$(grep -m1 -vE "^$|^\s*$" "$log" | tail -1 | head -c 150)
    echo "[FAIL] $name :: $msg"
    fail=$((fail+1))
  fi
}

echo "########## A. 探测链 ##########"
run_case a1_has_audio -loglevel error -i $SRC_AAC -map 0:a -frames:a 1 -c:a copy -f null -
run_case a2_keyframes -loglevel info -skip_frame nokey -i $SRC_AAC -vf showinfo -f null -
run_case a3_floor_null -loglevel error -i $SRC_AAC -f null -

echo "########## B. 视频编码 ##########"
run_case b1_nvenc_null -loglevel error -i $SRC_AAC -t 2 -an -c:v h264_nvenc -f null -
run_case b2_libx264 -loglevel error -i $SRC_AAC -t 2 -an -c:v libx264 -f null -
run_case b3_libx265 -loglevel error -i $SRC_AAC -t 2 -an -c:v libx265 -f null -

echo "########## C. 完整音频导出·复制路径（跟随原格式） ##########"
run_case c1_aac2m4a -loglevel error -i $SRC_MKV -map 0:a:0 -c:a copy "$OUT/c1.m4a"
run_case c2_mp32mp3 -loglevel error -i $SRC_AVI -map 0:a:0 -c:a copy "$OUT/c2.mp3"
run_case c3_ts2m4a  -loglevel error -i $SRC_TS  -map 0:a:0 -c:a copy "$OUT/c3.m4a"

echo "########## D. 完整音频导出·兜底/转码 ##########"
run_case d1_opus2flac -loglevel error -i $SRC_WEBM -map 0:a:0 -c:a flac "$OUT/d1.flac"
run_case d2_flac    -loglevel error -i $SRC_MOV -map 0:a:0 -c:a flac "$OUT/d2.flac"
run_case d3_wav     -loglevel error -i $SRC_MOV -map 0:a:0 -c:a pcm_s16le "$OUT/d3.wav"
run_case d4_mp3     -loglevel error -i $SRC_MOV -map 0:a:0 -c:a libmp3lame -q:a 2 "$OUT/d4.mp3"
run_case d5_aac     -loglevel error -i $SRC_MOV -map 0:a:0 -c:a aac -b:a 192k "$OUT/d5.m4a"

echo "########## E. 剪接链（跟随剪切） ##########"
run_case e1_seg_copy -loglevel error -ss 0 -i $SRC_AAC -ss 0 -t 5 -vn -map 0:a -c:a copy "$OUT/e1.mka"
# ⚠️ list 里的相对路径按 list 文件所在目录解析（B93 首轮踩坑：写成 "$OUT/e1.mka" 被拼成双份）
printf "file 'e1.mka'\nfile 'e1.mka'\n" > "$OUT/e1list.txt"
run_case e2_concat -loglevel error -f concat -safe 0 -i "$OUT/e1list.txt" -c copy "$OUT/e2.mka"
run_case e3_reenc_aac -loglevel error -i $SRC_AAC -t 5 -vn -map 0:a -c:a aac -b:a 192k "$OUT/e3.m4a"

echo ""
echo "======== 汇总：OK=$ok  FAIL=$fail ========"
