#!/bin/bash
# B55: 残余差异三线切分
#   A) cat acc 单路 a 区（300帧） vs canvasgrab a 区（从全链提取）
#   B) cat acc 单路 vs cat acc 全链 a 区（cat 内部一致性）
#   C) -ss 236 段解码对拍：NVDEC vs 软解（R2 的 ~500/帧解码嫌疑）
cd /d/work/MeowZanting/PauseMeow || exit 1
CAT=/d/work/MeowZanting/cat-ffmpeg/ffmpeg.exe
MUI=/d/ProgramData/ffmpeg_mui/build/ffmpeg.exe
V="测试集/通用-1.mp4"
OUT=开发工具/解码内耗时分析/run
PY=/d/ProgramData/py3.12.10/python.exe

echo "== A) cat acc 单路 a 区（-ss 0，300 帧）=="
"$CAT" -hide_banner -loglevel error -nostdin -threads 16 -i "$V" -frames:v 300 \
  -vf "format=yuv420p,scale=400:225:flags=area+accurate_rnd,format=gray" -f rawvideo -pix_fmt gray "$OUT/a_acc_single.raw"
ls -la "$OUT/a_acc_single.raw"

"$PY" -c "
import numpy as np
R = 'D:/work/MeowZanting/PauseMeow/开发工具/解码内耗时分析/run/'
# 从全链提取 a 区（每帧前 90000 字节）
full = np.fromfile(R+'cg300_acc.raw', np.uint8).reshape(-1, 150000)[:, :90000]
full.tofile(R+'cg300_a.raw')
gold = np.fromfile(R+'golden300_acc.raw', np.uint8).reshape(-1, 150000)[:, :90000]
gold.tofile(R+'gold300_a.raw')
sng = np.fromfile(R+'a_acc_single.raw', np.uint8).reshape(-1, 90000)

cg = full.reshape(-1, 225, 400).astype(np.int64)
gd = gold.reshape(-1, 225, 400).astype(np.int64)
sg = sng.reshape(-1, 225, 400).astype(np.int64)

def cmp_named(name, a, b):
    d = (a != b)
    nfr = int((d.reshape(len(a), -1).sum(axis=1) > 0).sum())
    tot = int(d.sum())
    print(f'{name}: 有差异帧 {nfr}/300  总差异 {tot}')
    for F in (56, 60, 100, 200, 299):
        print(f'   帧{F}: {int(d[F].sum())}')

cmp_named('cat 单路 vs cat 全链-a区（cat 内部）', sg, gd)
cmp_named('canvasgrab-a vs cat 单路    ', cg, sg)
cmp_named('canvasgrab-a vs cat 全链-a区', cg, gd)
"

echo "== C) -ss 236 段解码对拍（NVDEC vs 软解）=="
"$CAT" -hide_banner -loglevel error -nostdin -threads 16 -ss 236.433333 -i "$V" -frames:v 300 -f rawvideo -pix_fmt yuv420p "$OUT/dec236_soft.yuv"
"$MUI" -y -hide_banner -loglevel error -nostdin -hwaccel cuda -hwaccel_output_format cuda -ss 236.433333 -i "$V" -frames:v 300 -vf hwdownload,format=nv12 -f rawvideo -pix_fmt yuv420p "$OUT/dec236_nvdec.yuv"
if cmp "$OUT/dec236_soft.yuv" "$OUT/dec236_nvdec.yuv"; then
  echo "  ✓✓ -ss 236 段解码逐字节一致"
else
  echo "  ✗ -ss 236 段解码有差异："
  "$PY" 开发工具/解码内耗时分析/diff计数420.py "$OUT/dec236_soft.yuv" "$OUT/dec236_nvdec.yuv" 2>/dev/null | head -8 || \
  "$PY" 开发工具/解码内耗时分析/diff计数.py "$OUT/dec236_soft.yuv" "$OUT/dec236_nvdec.yuv" 3110400 | head -8
fi
