#!/bin/bash
# B50: SIMD 差异深度定位 —— ① 脉冲 on/off（h/v 定位）② S 链 on/off（缩放本体）③ 全帧闭环
cd /d/work/MeowZanting/PauseMeow || exit 1
CAT=/d/work/MeowZanting/cat-ffmpeg/ffmpeg.exe
V="测试集/通用-1.mp4"
OUT=开发工具/解码内耗时分析/run
PY=/d/ProgramData/py3.12.10/python.exe

echo "== ① 脉冲素材 on/off（8 帧合成）=="
VF="format=yuv420p,scale=400:225:flags=area,format=gray"
"$CAT" -hide_banner -loglevel error -nostdin -f rawvideo -pix_fmt yuv420p -s 1920x1080 -i "$OUT/pulse_in.yuv" -frames:v 8 \
  -vf "$VF" -f rawvideo -pix_fmt gray "$OUT/pulse_on.raw"
"$CAT" -hide_banner -loglevel error -nostdin -cpuflags 0 -f rawvideo -pix_fmt yuv420p -s 1920x1080 -i "$OUT/pulse_in.yuv" -frames:v 8 \
  -vf "$VF" -f rawvideo -pix_fmt gray "$OUT/pulse_off.raw"
"$PY" -c "
import numpy as np
R = 'D:/work/MeowZanting/PauseMeow/开发工具/解码内耗时分析/run/'
names = ['行500','行100','行0','行1079','列960','列100','列0','列1919']
on = np.fromfile(R+'pulse_on.raw', np.uint8).reshape(-1,225,400)
off = np.fromfile(R+'pulse_off.raw', np.uint8).reshape(-1,225,400)
for i,name in enumerate(names):
    d = int((on[i]!=off[i]).sum())
    print(f'   {name}: on-vs-off 差异 {d}')
    if d:
        ys,xs = np.where(on[i]!=off[i])
        for k in range(min(6,len(ys))):
            y,x=int(ys[k]),int(xs[k]); print(f'      ({y},{x}): on={int(on[i,y,x])} off={int(off[i,y,x])}')
"

echo "== ② S 链（scale 直出 yuv420p）300 帧 on/off =="
"$CAT" -hide_banner -loglevel error -nostdin -threads 16 -i "$V" -frames:v 300 -vf "format=yuv420p,scale=400:225:flags=area" -f rawvideo -pix_fmt yuv420p "$OUT/s300_on.yuv"
"$CAT" -hide_banner -loglevel error -nostdin -cpuflags 0 -threads 16 -i "$V" -frames:v 300 -vf "format=yuv420p,scale=400:225:flags=area" -f rawvideo -pix_fmt yuv420p "$OUT/s300_off.yuv"
if cmp "$OUT/s300_on.yuv" "$OUT/s300_off.yuv"; then
  echo "  ✓ S 链 on/off 逐字节一致（hscale+vscale 的 SIMD 在 tv 域无差）"
else
  echo "  ✗ S 链 on/off 有差异："
  "$PY" 开发工具/解码内耗时分析/diff计数.py "$OUT/s300_on.yuv" "$OUT/s300_off.yuv" 135200 | head -6
fi

echo "== ③ 闭环：replica(7.1) vs simd_off / simd_on（帧 0/56/60/100/200/299）=="
"$PY" 开发工具/解码内耗时分析/B45_复刻236段.py 2>&1 | grep -E "已存|帧  0|帧 56|帧 60" | head -8
"$PY" -c "
import numpy as np
R = 'D:/work/MeowZanting/PauseMeow/开发工具/解码内耗时分析/run/'
FRAMES = [0,56,60,100,200,299]
off = np.fromfile(R+'a_cat_simd_off.raw', np.uint8).reshape(-1,225,400)
on  = np.fromfile(R+'a_cat_simd_on.raw',  np.uint8).reshape(-1,225,400)
rep = np.fromfile(R+'B45_replica6_7_1.raw', np.uint8).reshape(-1,225,400)
for k,F in enumerate(FRAMES):
    d_off = int((rep[k]!=off[F]).sum()); d_on = int((rep[k]!=on[F]).sum())
    # 像素集重合
    sA = set(zip(*np.where(rep[k]!=on[F])))
    sB = set(zip(*np.where(off[F]!=on[F])))
    inter = len(sA & sB)
    print(f'帧{F:3d}: replica-vs-off {d_off}   replica-vs-on {d_on}   集合A(on差异)={len(sB)} ∩ replica差异={inter}')
"
