#!/bin/bash
# B53: 终局验证 —— use_mmx_vfilter 是差异之源
#   假设：cat 默认 flags=area（无 accurate_rnd）→ use_mmx_vfilter=1 → vscale 用 yuv2yuvX（16bit 近似）
#   验证：给 scale 加 accurate_rnd / bitexact（两者都禁 use_mmx_vfilter）→ 输出应 == C 版（-cpuflags 0）
cd /d/work/MeowZanting/PauseMeow || exit 1
CAT=/d/work/MeowZanting/cat-ffmpeg/ffmpeg.exe
V="测试集/通用-1.mp4"
OUT=开发工具/解码内耗时分析/run
PY=/d/ProgramData/py3.12.10/python.exe

echo "== 生成 3 个变体（300 帧）=="
VF_ACC="format=yuv420p,scale=400:225:flags=area+accurate_rnd,format=gray"
VF_BEX="format=yuv420p,scale=400:225:flags=area+bitexact,format=gray"
"$CAT" -hide_banner -loglevel error -nostdin -threads 16 -i "$V" -frames:v 300 -vf "$VF_ACC" -f rawvideo -pix_fmt gray "$OUT/a_acc.raw"
echo "  a_acc.raw 完成"
"$CAT" -hide_banner -loglevel error -nostdin -threads 16 -i "$V" -frames:v 300 -vf "$VF_BEX" -f rawvideo -pix_fmt gray "$OUT/a_bex.raw"
echo "  a_bex.raw 完成"

echo "== 终局对比 =="
"$PY" -c "
import numpy as np
R = 'D:/work/MeowZanting/PauseMeow/开发工具/解码内耗时分析/run/'
acc = np.fromfile(R+'a_acc.raw', np.uint8).reshape(-1,225,400).astype(np.int64)
bex = np.fromfile(R+'a_bex.raw', np.uint8).reshape(-1,225,400).astype(np.int64)
dflt = np.fromfile(R+'a_cat_fused.raw', np.uint8).reshape(-1,225,400).astype(np.int64)
off = np.fromfile(R+'a_cat_simd_off.raw', np.uint8).reshape(-1,225,400).astype(np.int64)

for name, d in (('accurate_rnd', acc), ('bitexact', bex)):
    vs_off = int((d != off).sum()); vs_dflt = int((d != dflt).sum())
    print(f'{name:14s}: vs C版(off) {vs_off}   vs 默认(default) {vs_dflt}')
    for F in (56, 60, 100):
        print(f'    帧{F}: vs_off {int((d[F]!=off[F]).sum())}  vs_default {int((d[F]!=dflt[F]).sum())}')
"
