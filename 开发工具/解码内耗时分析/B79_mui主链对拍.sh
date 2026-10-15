#!/usr/bin/env bash
# B79：ffmpeg_mui vs cat-ffmpeg —— CPU 分析链像素一致性 + 速度对拍
# 背景：用户要求「ffmpeg 优先使用 mui」。切换前必须证明：
#   ① mui 的 CPU 分析链输出与 cat 逐字节一致（否则判定/基线全要重标定）
#   ② 速度不退化
set -u
cd /d/work/MeowZanting/PauseMeow || exit 1
CAT=/d/work/MeowZanting/cat-ffmpeg/ffmpeg.exe
MUI="target/release/喵干活的依赖/ffmpeg_mui.exe"
V="测试集/通用-1.mp4"
VF="scale=400:225:flags=area+accurate_rnd,format=gray"
O=开发工具/解码内耗时分析/run

echo "=== ① 像素对拍：两段 × 300 帧（分析链 VF_SMALL，带 skip_lf）==="
for SS in 0 236.433333; do
  "$CAT" -y -hide_banner -loglevel error -nostdin -skip_loop_filter all -threads 16 -ss "$SS" -i "$V" -frames:v 300 -vf "$VF" -f rawvideo -pix_fmt gray "$O/b79_cat.raw"
  "$MUI" -y -hide_banner -loglevel error -nostdin -skip_loop_filter all -threads 16 -ss "$SS" -i "$V" -frames:v 300 -vf "$VF" -f rawvideo -pix_fmt gray "$O/b79_mui.raw"
  S1=$(stat -c%s "$O/b79_cat.raw"); S2=$(stat -c%s "$O/b79_mui.raw")
  if [ "$S1" = "$S2" ] && cmp -s "$O/b79_cat.raw" "$O/b79_mui.raw"; then
    echo "  -ss $SS : ✓ 逐字节一致（$S1 字节）"
  else
    echo "  -ss $SS : ✗ 有差异（cat $S1 / mui $S2）"
  fi
done

echo
echo "=== ② 速度对拍（3000 帧 × 2 轮交错）==="
for R in 1 2; do
  T0=$(date +%s.%N); "$CAT" -hide_banner -loglevel error -nostdin -skip_loop_filter all -threads 16 -i "$V" -frames:v 3000 -vf "$VF" -f rawvideo -pix_fmt gray NUL 2>/dev/null; T1=$(date +%s.%N)
  A=$(awk "BEGIN{printf \"%.2f\", $T1-$T0}")
  T0=$(date +%s.%N); "$MUI" -hide_banner -loglevel error -nostdin -skip_loop_filter all -threads 16 -i "$V" -frames:v 3000 -vf "$VF" -f rawvideo -pix_fmt gray NUL 2>/dev/null; T1=$(date +%s.%N)
  B=$(awk "BEGIN{printf \"%.2f\", $T1-$T0}")
  echo "  轮$R: cat ${A}s · mui ${B}s"
  sleep 2
done

echo
echo "=== ③ mui 的能力核查（分析链需要的组件）==="
"$MUI" -hide_banner -filters 2>/dev/null | grep -cE " (scale|crop|split|format|pad|vstack|hstack) " | xargs echo "  需要的滤镜命中数（应 ≥7）:"
"$MUI" -hide_banner -pix_fmts 2>/dev/null | grep -c "gray" | xargs echo "  gray 像素格式:"
"$MUI" -hide_banner -decoders 2>/dev/null | grep -c "h264" | xargs echo "  h264 解码器:"
rm -f "$O/b79_cat.raw" "$O/b79_mui.raw"
