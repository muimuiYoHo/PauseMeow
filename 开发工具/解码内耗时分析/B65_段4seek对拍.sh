#!/bin/bash
# B65: 段 4 seek 点（-ss 710.2）对拍 —— A) 解码层 B) 全链（定位微差在哪层）
cd /d/work/MeowZanting/PauseMeow || exit 1
CAT=/d/work/MeowZanting/cat-ffmpeg/ffmpeg.exe
MUI=/d/ProgramData/ffmpeg_mui/build/ffmpeg.exe
V="测试集/通用-1.mp4"
OUT=开发工具/解码内耗时分析/run
VF_ACC='split[a][b];[a]format=yuv420p,scale=400:225:flags=area+accurate_rnd,format=gray[a1];[b]format=yuv420p,crop=360:150:1560:0,format=gray[b1];[b1]pad=400:150:0:0[b2];[a1][b2]vstack'

echo "== A) 解码层对拍（-ss 710.2，300 帧 yuv420p）=="
"$CAT" -hide_banner -loglevel error -nostdin -threads 16 -ss 710.2 -i "$V" -frames:v 300 -f rawvideo -pix_fmt yuv420p "$OUT/dec4_soft.yuv"
"$MUI" -y -hide_banner -loglevel error -nostdin -hwaccel cuda -hwaccel_output_format cuda -ss 710.2 -i "$V" -frames:v 300 -vf hwdownload,format=nv12 -f rawvideo -pix_fmt yuv420p "$OUT/dec4_nvdec.yuv"
if cmp "$OUT/dec4_soft.yuv" "$OUT/dec4_nvdec.yuv"; then
  echo "  ✓ 解码逐字节一致"
else
  echo "  ✗ 解码有差异 —— NVDEC 在段 4 seek 点与软解不同！"
fi

echo "== B) 全链对拍（-ss 710.2，2000 帧 gray 400x375）=="
"$CAT" -hide_banner -loglevel error -nostdin -threads 16 -ss 710.2 -i "$V" -frames:v 2000 -vf "$VF_ACC" -f rawvideo -pix_fmt gray "$OUT/seg4_cat.raw"
"$MUI" -y -hide_banner -loglevel error -nostdin -hwaccel cuda -hwaccel_output_format cuda -ss 710.2 -i "$V" -frames:v 2000 -vf canvasgrab -f rawvideo -pix_fmt gray "$OUT/seg4_cg.raw"
if cmp "$OUT/seg4_cat.raw" "$OUT/seg4_cg.raw"; then
  echo "  ✓ 全链逐字节一致"
else
  echo "  ✗ 全链有差异，逐帧分布："
fi
/d/ProgramData/py3.12.10/python.exe -c "
import numpy as np
R = 'D:/work/MeowZanting/PauseMeow/开发工具/解码内耗时分析/run/'
a = np.fromfile(R+'seg4_cat.raw', np.uint8).reshape(-1,150000)
b = np.fromfile(R+'seg4_cg.raw', np.uint8).reshape(-1,150000)
n = min(len(a), len(b))
df = (a[:n]!=b[:n]).sum(axis=1)
bad = np.where(df>0)[0]
print('  全链差异帧数:', len(bad), '/', n)
if len(bad):
    print('  首 20 差异帧:', bad[:20].tolist())
    print('  每帧差异量 前10:', df[bad[:10]].tolist())
    d = np.abs(a[bad[0]].astype(int)-b[bad[0]].astype(int))
    print('  首差异帧 max|d|:', int(d.max()), ' 差异像素数:', int((d>0).sum()))
"