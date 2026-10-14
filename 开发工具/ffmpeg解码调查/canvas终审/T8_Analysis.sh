#!/bin/bash
# T8: final analysis on pure dumps
MUI=/d/ProgramData/ffmpeg_mui/build/ffmpeg.exe
V="/d/work/MeowZanting/PauseMeow/测试集/通用-1.mp4"
R=/d/ProgramData/ffmpeg_mui/ref
cd /d/work/MeowZanting/PauseMeow || exit 1

echo "===== truthA_pure (C-math area scale, passthrough) ====="
$MUI -y -hide_banner -nostdin -cpuflags 0 -i "$V" -frames:v 80 -vf "format=yuv420p,scale=400:225:flags=area,format=gray" -fps_mode passthrough -f rawvideo -pix_fmt gray $R/truthA_pure.raw 2>&1 | tail -1

echo "===== analysis ====="
D:/ProgramData/py3.12.10/python.exe -c "
import numpy as np
R = 'D:/ProgramData/ffmpeg_mui/ref/'
truth = np.fromfile(R+'truthA_pure.raw', np.uint8).reshape(80,225,400)

def load(name, n=80):
    x = np.fromfile(R+name, np.uint8)
    if name in ('b0_pure','c0_pure','g_p1','i_p2') and x.size == n*375*400:
        return x.reshape(n,375,400)
    if name in ('f_asc','truthA_pure') and x.size == n*225*400:
        return x.reshape(n,225,400)
    print('  [warn]', name, 'unexpected size', x.size)
    return None

def rows(series, tlabel, rng=(50,67), region=None):
    out = []
    for f in range(rng[0], rng[1]):
        if f >= len(series): break
        s = series[f] if region is None else series[f][region]
        best, bd = None, 10**9
        for g in range(80):
            d = int((s != truth[g]).sum())
            if d < bd: bd, best = d, g
        out.append(f'{f}->{best}' + ('' if bd==0 else f'(d{bd})'))
    return ' '.join(out)

f_asc = load('f_asc.raw'); b0 = load('b0_pure.raw'); c0 = load('c0_pure.raw'); g_p1 = load('g_p1.raw'); i_p2 = load('i_p2.raw')

print('=== A. asc (pure) vs truth: is asc = pure decode order? ===')
print('  ', rows(f_asc, 'asc'))
print('=== B. golden graph (pure) a-region vs truth ===')
print('  ', rows(b0, 'b0', region=slice(0,225)))
print('=== C. canvas graph (pure) a-region vs truth ===')
print('  ', rows(c0, 'c0', region=slice(0,225)))
print('=== D. canvas graph (pure) b-region vs bsc-derived? (vs truth a-region as proxy) ===')
print('  ', rows(c0, 'c0b', region=slice(225,375)))
print()
print('=== E. p1 (pure, after overlay1) a-region vs asc sequence ===')
print('   (p1[f] vs truth:', rows(g_p1, 'g', region=slice(0,225)), ')')
print()
print('=== F. cfull375_80 (PRODUCTION default vsync) a-region vs truth ===')
x = np.fromfile(R+'cfull375_80.raw', np.uint8).reshape(80,375,400)
print('  ', rows(x, 'prod'))
print('=== G. t2_b (canvas default vsync) a-region vs truth ===')
y = np.fromfile(R+'t2_b.raw', np.uint8).reshape(60,375,400)
print('  ', rows(y, 't2b', rng=(50,60), region=slice(0,225)))
"
