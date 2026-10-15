#!/bin/bash
# B90：多格式输入素材构造 —— 视频容器/编码 + 音频编码多样性
set -u
cd /d/work/MeowZanting/PauseMeow || exit 1
CAT=/d/work/MeowZanting/cat-ffmpeg/ffmpeg.exe
D=测试集/多格式
mkdir -p "$D"
cd "$D" || exit 1

BASE=基础.mp4
if [ ! -f "$BASE" ]; then
  echo "== 构造基础源（30s 640x360 30fps + aac）=="
  "$CAT" -y -hide_banner -loglevel error \
    -f lavfi -i testsrc2=duration=30:size=640x360:rate=30 \
    -f lavfi -i sine=frequency=440:duration=30 \
    -map 0:v -map 1:a -c:v libx264 -preset fast -crf 23 -c:a aac -b:a 128k -shortest "$BASE"
fi

echo "== ① mkv + hevc =="
[ -f mkv_hevc.mkv ] || "$CAT" -y -hide_banner -loglevel error -i "$BASE" -c:v libx265 -preset fast -crf 26 -c:a copy mkv_hevc.mkv

echo "== ② mov + h264 =="
[ -f mov_h264.mov ] || "$CAT" -y -hide_banner -loglevel error -i "$BASE" -c copy mov_h264.mov

echo "== ③ avi + mpeg4 + mp3 =="
[ -f avi_mpeg4.avi ] || "$CAT" -y -hide_banner -loglevel error -i "$BASE" -c:v mpeg4 -q:v 5 -c:a libmp3lame avi_mpeg4.avi

echo "== ④ flv + h264 =="
[ -f flv_h264.flv ] || "$CAT" -y -hide_banner -loglevel error -i "$BASE" -c copy flv_h264.flv

echo "== ⑤ webm + vp9 + opus =="
[ -f webm_vp9.webm ] || "$CAT" -y -hide_banner -loglevel error -i "$BASE" -c:v libvpx-vp9 -b:v 600k -cpu-used 5 -c:a libopus webm_vp9.webm

echo "== ⑥ ts + h264 =="
[ -f ts_h264.ts ] || "$CAT" -y -hide_banner -loglevel error -i "$BASE" -c copy -bsf:v h264_mp4toannexb ts_h264.ts

echo "== ⑦ mkv 混搭三轨（aac + opus + flac）=="
[ -f 混搭三轨.mkv ] || "$CAT" -y -hide_banner -loglevel error \
  -i "$BASE" \
  -f lavfi -i sine=frequency=880:duration=30 \
  -f lavfi -i sine=frequency=1320:duration=30 \
  -map 0:v -map 0:a -map 1:a -map 2:a \
  -c:v copy -c:a:0 copy -c:a:1 libopus -c:a:2 flac -shortest 混搭三轨.mkv

echo
echo "===== 素材清单 ====="
for f in *.mkv *.mov *.avi *.flv *.webm *.ts; do
  [ -f "$f" ] || continue
  echo "--- $f ---"
  "$CAT" -hide_banner -i "$f" 2>&1 | grep -E "Duration|Stream" | sed 's/^/  /'
done
