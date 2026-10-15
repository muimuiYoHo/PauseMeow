#!/bin/bash
# B43: 纯色输入 ×（默认SIMD vs -cpuflags -sse2）—— 判定差异是否来自 SIMD 版 range 函数
cd /d/work/MeowZanting/PauseMeow || exit 1
CAT=/d/work/MeowZanting/cat-ffmpeg/ffmpeg.exe
OUT=开发工具/解码内耗时分析/run

for mode in simd c; do
  if [ "$mode" = "c" ]; then EXTRA="-cpuflags -sse2"; else EXTRA=""; fi
  "$CAT" -hide_banner -loglevel error $EXTRA -nostdin -f rawvideo -pix_fmt yuv420p -s 1920x1080 -i "$OUT/full256.yuv" \
    -vf "format=yuv420p,scale=400:225:flags=area,format=gray" -frames:v 256 -f rawvideo -pix_fmt gray "$OUT/full256_${mode}.raw"
done

/d/ProgramData/py3.12.10/python.exe - <<'PYEOF'
import numpy as np
R = "D:/work/MeowZanting/PauseMeow/开发工具/解码内耗时分析/run/"
DH, DW = 225, 400
A = np.fromfile(R + "full256_simd.raw", np.uint8).reshape(256, DH, DW)
B = np.fromfile(R + "full256_c.raw", np.uint8).reshape(256, DH, DW)

def f902(mid): return min((mid * 19078 - 39084288) >> 14, 32767)
def f71c(mid): return (min(mid, 30189) * 19077 - 39057361) >> 14
def vout(mid2): return max(0, min(255, ((64 << 12) + mid2 * 4096) >> 19)) 

a = [int(np.bincount(A[v,112,100:300]).argmax()) for v in range(256)]
b = [int(np.bincount(B[v,112,100:300]).argmax()) for v in range(256)]
same = sum(1 for x, y in zip(a, b) if x == y)
print("SIMD 默认 vs 全关C: 相同值数", same, "/256")
diffv = [v for v in range(256) if a[v] != b[v]]
print("不同的值:", diffv[:40])

for name, arr in (("默认", a), ("关C", b)):
    m902 = sum(1 for v in range(256) if arr[v] != vout(f902(v << 7)))
    m71 = sum(1 for v in range(256) if arr[v] != vout(f71c(v << 7)))
    print(f"{name}: vs902 失配 {m902} · vs71C 失配 {m71}")
PYEOF
