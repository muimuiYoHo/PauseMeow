#!/bin/bash
# B93：build_min2（mui 音频能力补全版）验收
# ① 体积 ② DLL 依赖 ③ B92 能力矩阵（应全 OK） ③.5 容器/多格式矩阵（mp4 muxer） ④ canvasgrab == 同构建 CPU（两段×300 逐字节）
# ⑤ GPU 混合全链 == 纯 CPU（同构建自比）+ 与旧基准回归 ⑥ 速度烟雾
set -u
cd /d/work/MeowZanting/PauseMeow || exit 1
NEW=/d/ProgramData/ffmpeg_mui/build_min2/ffmpeg.exe
OLD=/d/ProgramData/ffmpeg_mui/build_min/ffmpeg.exe
OUT=开发工具/解码内耗时分析/run
V="测试集/通用-1.mp4"
PY=/d/ProgramData/py3.12.10/python.exe

echo "=========== ① 体积 ==========="
for f in "$OLD" "$NEW"; do
  [ -f "$f" ] && ls -la "$f" | awk -v n="$f" '{printf "  %s\n    %s 字节（%.2f MB）\n", n, $5, $5/1048576}'
done

echo
echo "=========== ② DLL 依赖（应只系统 DLL）==========="
MSYSTEM=MINGW64 /d/ProgramData/msys64/usr/bin/bash -lc "objdump -p $NEW | grep 'DLL Name' | awk '{print \$3}' | sort -u" 2>/dev/null | sed 's/^/  /'

echo
echo "=========== ③ B92 能力矩阵（新构建，应全 OK）==========="
MUI_BIN="$NEW" bash 开发工具/解码内耗时分析/B92_mui音频能力调查.sh

echo
echo "=========== ③.5 容器与多格式矩阵（v4：mp4 muxer 补齐）==========="
for ext in mp4 mkv mov; do
  rm -f "$OUT/b93_mux.$ext"
  "$NEW" -y -hide_banner -loglevel error -nostdin -i "$V" -frames:v 5 -c:v libx264 -an "$OUT/b93_mux.$ext" 2>&1 | head -1
  if [ -f "$OUT/b93_mux.$ext" ]; then echo "  写 $ext : OK（$(stat -c%s "$OUT/b93_mux.$ext") 字节）"; else echo "  写 $ext : ✗ 失败"; fi
done
rm -f "$OUT/b93_mux_fs.mp4"
"$NEW" -y -hide_banner -loglevel error -nostdin -i "$V" -frames:v 5 -c:v libx264 -an -movflags +faststart "$OUT/b93_mux_fs.mp4" 2>&1 | head -1
[ -f "$OUT/b93_mux_fs.mp4" ] && echo "  faststart : OK" || echo "  faststart : ✗"
rm -f "$OUT/b93_mux_hevc.mp4"
"$NEW" -y -hide_banner -loglevel error -nostdin -i "$V" -frames:v 5 -c:v libx265 -an "$OUT/b93_mux_hevc.mp4" 2>&1 | head -1
[ -f "$OUT/b93_mux_hevc.mp4" ] && echo "  HEVC-in-mp4 : OK" || echo "  HEVC-in-mp4 : ✗"
echo "  多格式输入（解复用抽验 3 帧）："
for f in 基础.mp4 mkv_hevc.mkv mov_h264.mov avi_mpeg4.avi flv_h264.flv webm_vp9.webm ts_h264.ts 混搭三轨.mkv; do
  msg=$("$NEW" -hide_banner -loglevel error -nostdin -i "测试集/多格式/$f" -frames:v 3 -f null - 2>&1 | head -1)
  [ -z "$msg" ] && echo "    $f : OK" || echo "    $f : ✗ ${msg:0:80}"
done

echo
echo "=========== ④ canvasgrab == 同构建 CPU 链（逐字节）==========="
VF='split[a][b];[a]format=yuv420p,scale=400:225:flags=area+accurate_rnd,format=gray[a1];[b]format=yuv420p,crop=360:150:1560:0,format=gray[b1];[b1]pad=400:150:0:0[b2];[a1][b2]vstack'
for spec in "0 r1 300" "236.433333 r2 300"; do
  set -- $spec; SS=$1; TAG=$2; N=$3
  "$NEW" -y -hide_banner -loglevel error -nostdin -threads 16 -ss "$SS" -i "$V" -frames:v "$N" -vf "$VF" -f rawvideo -pix_fmt gray "$OUT/b93_cpu_${TAG}.raw"
  "$NEW" -y -hide_banner -loglevel error -nostdin -hwaccel cuda -hwaccel_output_format cuda -ss "$SS" -i "$V" -frames:v "$N" -vf canvasgrab -f rawvideo -pix_fmt gray "$OUT/b93_cg_${TAG}.raw"
  if cmp -s "$OUT/b93_cpu_${TAG}.raw" "$OUT/b93_cg_${TAG}.raw"; then
    echo "  [$TAG] ✓✓✓ canvasgrab == 同构建 CPU 全链（逐字节）"
  else
    echo "  [$TAG] ✗ 有差异："
    "$PY" 开发工具/解码内耗时分析/diff计数.py "$OUT/b93_cpu_${TAG}.raw" "$OUT/b93_cg_${TAG}.raw" 150000 | head -6
  fi
done

echo
echo "=========== ⑤ GPU 混合全链（新 mui）==========="
export ZT_FFMPEG_MUI="$NEW"
./target/release/zanting-miao.exe --bench "$V" --cthreads 32 --seg 4 --gpu-seg 1 > /tmp/b93_mix.out 2>&1
grep -E "耗时      :|吞吐|暂停段|拟删除|确定误删" /tmp/b93_mix.out | sed 's/^/  混合: /'
cp rust_bench.csv "$OUT/b93_mix.csv"
sleep 2
./target/release/zanting-miao.exe --bench "$V" --cthreads 32 --seg 4 --noskip > /tmp/b93_pure.out 2>&1
grep -E "耗时      :|暂停段" /tmp/b93_pure.out | sed 's/^/  纯CPU: /'
cp rust_bench.csv "$OUT/b93_pure.csv"
if cmp -s "$OUT/b93_mix.csv" "$OUT/b93_pure.csv"; then
  echo "  ✓✓✓ 混合 == 纯 CPU（逐字节，同构建自洽）"
else
  echo "  ✗ 混合与纯 CPU 有差异！"
  cmp "$OUT/b93_mix.csv" "$OUT/b93_pure.csv" | head -2
fi
if cmp -s "$OUT/b93_pure.csv" "$OUT/b80_mui_noskip.csv"; then
  echo "  ✓ 纯 CPU 路径 == 旧基准（b80_mui_noskip.csv，跨构建回归通过）"
else
  echo "  ✗ 与旧基准不同！"
  "$PY" - <<'PYEOF'
import numpy as np
R='开发工具/解码内耗时分析/run/'
a=np.loadtxt(R+'b80_mui_noskip.csv',delimiter=',',skiprows=1)
b=np.loadtxt(R+'b93_pure.csv',delimiter=',',skiprows=1)
rows=np.where((a!=b).any(axis=1))[0]
print('  差异行:', len(rows), ' 范围(1based):', (int(rows.min())+2 if len(rows) else '-'), '~', (int(rows.max())+2 if len(rows) else '-'))
print('  列分布:', (a!=b).sum(axis=0).tolist())
PYEOF
fi
unset ZT_FFMPEG_MUI

echo
echo "=========== ⑥ 速度烟雾（canvasgrab 独跑 6200 帧）==========="
T0=$(date +%s.%N)
"$NEW" -y -hide_banner -nostats -benchmark -nostdin -hwaccel cuda -hwaccel_output_format cuda -i "$V" -frames:v 6200 -vf canvasgrab -f rawvideo -pix_fmt gray NUL > /dev/null 2>"$OUT/b93_speed.log"
T1=$(date +%s.%N)
awk "BEGIN{printf \"  6200 帧 %6.2f s（%.0f fps）\n\", $T1-$T0, 6200/($T1-$T0)}"

echo
echo "=========== 验收完成 ==========="
