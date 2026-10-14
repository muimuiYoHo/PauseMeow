#!/bin/bash
# T3: mapping truth analysis - extract decode-order A-region truth, map every chain output
MUI=/d/ProgramData/ffmpeg_mui/build/ffmpeg.exe
V="/d/work/MeowZanting/PauseMeow/测试集/通用-1.mp4"
R=/d/ProgramData/ffmpeg_mui/ref
cd /d/work/MeowZanting/PauseMeow || exit 1

# region truth: per decode frame, a-region content (C-math, no framesync)
echo "===== extract A-region truth (80 frames, decode order) ====="
$MUI -y -hide_banner -nostdin -cpuflags 0 -i "$V" -frames:v 80 -vf "format=yuv420p,scale=400:225:flags=area,format=gray" -f rawvideo -pix_fmt gray $R/truthA_80.raw 2>&1 | tail -1
ls -la $R/truthA_80.raw | awk '{print "truthA_80:", $5, "bytes"}'

echo "===== mapping analysis ====="
D:/ProgramData/py3.12.10/python.exe -c "
import numpy as np
R = 'D:/ProgramData/ffmpeg_mui/ref/'
truth = np.fromfile(R+'truthA_80.raw', np.uint8)
print('truth size:', truth.size, '(expect', 80*225*400, ')')
if truth.size != 80*225*400:
    raise SystemExit('truth size wrong')
truth = truth.reshape(80, 225, 400)

def load(name, fw=60):
    x = np.fromfile(R+name, np.uint8)
    if x.size == fw*375*400:
        return x.reshape(fw, 375, 400)[:, :225, :]
    return None

def mapping(x, label):
    print('===', label, '===')
    for f in range(50, 64):
        if f >= len(x): break
        best, bd = None, 10**9
        for g in range(80):
            d = int((x[f] != truth[g]).sum())
            if d < bd: bd, best = d, g
        tag = '' if bd == 0 else ('  ~diff' + str(bd))
        print(f'  out[{f:2d}] -> decode[{best:2d}]  (d={bd}){tag}')

mapping(load('cfull375_80.raw', 80), 'GOLDEN (CPU chain)')
mapping(load('t2_0.raw'), 'T2-0 baseline')
mapping(load('t2_a.raw'), 'T2-a pad-2')
mapping(load('t2_b.raw'), 'T2-b video-setpts')
mapping(load('optA_300.raw', 300), 'OptA (verified)')
mapping(load('optCF_sp_60.raw'), 'optCF_sp (old setpts version)')
"
