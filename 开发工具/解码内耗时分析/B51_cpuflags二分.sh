#!/bin/bash
# B51: SIMD 逐级二分 —— 确定差异源在哪个 ISA 级别的 hscale/vscale 函数
cd /d/work/MeowZanting/PauseMeow || exit 1
CAT=/d/work/MeowZanting/cat-ffmpeg/ffmpeg.exe
V="测试集/通用-1.mp4"
OUT=开发工具/解码内耗时分析/run
PY=/d/ProgramData/py3.12.10/python.exe
VF="format=yuv420p,scale=400:225:flags=area,format=gray"

run() { # $1=标签 $2=cpuflags
  if [ -z "$2" ]; then
    "$CAT" -hide_banner -loglevel error -nostdin -threads 16 -i "$V" -frames:v 300 -vf "$VF" -f rawvideo -pix_fmt gray "$OUT/simd_$1.raw"
  else
    "$CAT" -hide_banner -loglevel error -nostdin -cpuflags "$2" -threads 16 -i "$V" -frames:v 300 -vf "$VF" -f rawvideo -pix_fmt gray "$OUT/simd_$1.raw"
  fi
  echo "  已生成 $1"
}

echo "== 生成 4 级变体（每个 300 帧）=="
run default ""
run noavx2 "-avx2"
run noavx "-avx2-avx"
run alloff "0"

echo "== 对比（vs default）=="
"$PY" -c "
import numpy as np
R = 'D:/work/MeowZanting/PauseMeow/开发工具/解码内耗时分析/run/'
tags = ['default','noavx2','noavx','alloff']
data = {}
for t in tags:
    data[t] = np.fromfile(R+f'simd_{t}.raw', np.uint8).reshape(-1,225,400).astype(np.int64)
base = data['default']
for t in tags[1:]:
    d = data[t]
    tot = int((d!=base).sum())
    line = f'{t:8s} vs default: 总 {tot:6d}'
    for F in (0, 56, 60, 100, 299):
        line += f'  f{F}:{int((d[F]!=base[F]).sum()):5d}'
    print(line)
print()
# noavx2 vs alloff（若为 0 → 差异全部源自 avx2 级）
d = data['noavx2']; a = data['alloff']
print('noavx2 vs alloff:', int((d!=a).sum()))
d = data['noavx']; a = data['alloff']
print('noavx  vs alloff:', int((d!=a).sum()))
"
