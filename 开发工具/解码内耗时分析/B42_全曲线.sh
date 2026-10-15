#!/bin/bash
# B42: 全值曲线 —— 256 帧，第 i 帧全画面 = 值 i，一发拿完整 O(v)
cd /d/work/MeowZanting/PauseMeow || exit 1
CAT=/d/work/MeowZanting/cat-ffmpeg/ffmpeg.exe
OUT=开发工具/解码内耗时分析/run
PY=/d/ProgramData/py3.12.10/python.exe
mkdir -p "$OUT"

"$PY" - <<'PYEOF'
import numpy as np
W, H = 1920, 1080
frames = []
for v in range(256):
    f = np.zeros(W * H * 3 // 2, np.uint8)
    f[:W * H] = v
    f[W * H:] = 128
    frames.append(f)
np.concatenate(frames).tofile(r"D:/work/MeowZanting/PauseMeow/开发工具/解码内耗时分析/run/full256.yuv")
print("256 帧写好")
PYEOF

"$CAT" -hide_banner -loglevel error -nostdin -f rawvideo -pix_fmt yuv420p -s 1920x1080 -i "$OUT/full256.yuv" \
  -vf "format=yuv420p,scale=400:225:flags=area,format=gray" -frames:v 256 -f rawvideo -pix_fmt gray "$OUT/full256_fused.raw"

"$PY" - <<'PYEOF'
import numpy as np
R = "D:/work/MeowZanting/PauseMeow/开发工具/解码内耗时分析/run/"
DH, DW = 225, 400
O = np.fromfile(R + "full256_fused.raw", np.uint8).reshape(256, DH, DW)

def f902(mid): return min((mid * 19078 - 39084288) >> 14, 32767)
def vout(mid2): return max(0, min(255, ((64 << 12) + mid2 * 4096) >> 19))

mism = []
for v in range(256):
    cat = int(np.bincount(O[v, 112, 100:300]).argmax())
    # 一致性检查：各行是否同值
    rows = [int(np.bincount(O[v, y, 100:300]).argmax()) for y in (30, 112, 200)]
    same = len(set(rows)) == 1
    pred = vout(f902(v << 7))
    if cat != pred or not same:
        lo = -(-(cat * 524288 - 262144) // 4096) if cat < 255 else 32576
        hi = ((cat + 1) * 524288 - 262145) // 4096 if cat < 255 else 32767
        mism.append((v, cat, pred, lo, hi, same))

print("失配数:", len(mism))
for v, cat, pred, lo, hi, same in mism:
    mid = v << 7
    Rv = (mid * 19078 - 39084288) / 16384
    print(f"  v={v:3d} mid={mid:5d} cat={cat:3d} pred={pred:3d} 需mid2∈[{lo},{hi}] 线性R={Rv:.2f} dlo={lo-Rv:+.1f} dhi={hi-Rv:+.1f} 行一致={same}")

# 曲线形状：cat 的步进模式（哪里跳 2、哪里平）
steps = []
for v in range(255):
    c0 = int(np.bincount(O[v, 112, 100:300]).argmax())
    c1 = int(np.bincount(O[v + 1, 112, 100:300]).argmax())
    steps.append(c1 - c0)
import collections
print("步进分布:", dict(collections.Counter(steps)))
# 列出所有非 +1 步进的位置
anom = [(v, s) for v, s in enumerate(steps) if s != 1]
print("非+1步进数:", len(anom))
print("前 40 个:", anom[:40])
PYEOF
