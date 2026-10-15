#!/bin/bash
# B41: 纯色帧逐值验证 —— 全画面同一值，彻底排除色带边界歧义
cd /d/work/MeowZanting/PauseMeow || exit 1
CAT=/d/work/MeowZanting/cat-ffmpeg/ffmpeg.exe
OUT=开发工具/解码内耗时分析/run
PY=/d/ProgramData/py3.12.10/python.exe
mkdir -p "$OUT"

"$PY" - <<'PYEOF'
import numpy as np
W, H = 1920, 1080
vals = [28, 29, 30, 31, 32, 33, 47, 48, 49, 50, 51, 100, 115, 116, 117, 118, 119,
        139, 140, 141, 142, 143, 157, 158, 159, 160, 161, 163, 164, 165, 166, 167, 200, 235, 236]
frames = []
for v in vals:
    f = np.zeros(W * H * 3 // 2, np.uint8)
    f[:W * H] = v
    f[W * H:] = 128
    frames.append(f)
np.concatenate(frames).tofile(r"D:/work/MeowZanting/PauseMeow/开发工具/解码内耗时分析/run/solids.yuv")
print("纯色帧数:", len(vals))
PYEOF

N=35
"$CAT" -hide_banner -loglevel error -nostdin -f rawvideo -pix_fmt yuv420p -s 1920x1080 -i "$OUT/solids.yuv" \
  -vf "format=yuv420p,scale=400:225:flags=area,format=gray" -frames:v $N -f rawvideo -pix_fmt gray "$OUT/solids_fused.raw"
"$CAT" -hide_banner -loglevel error -nostdin -f rawvideo -pix_fmt yuv420p -s 1920x1080 -i "$OUT/solids.yuv" \
  -vf "format=yuv420p,scale=400:225:flags=area" -frames:v $N -f rawvideo -pix_fmt yuv420p "$OUT/solids_scale.yuv"

"$PY" - <<'PYEOF'
import numpy as np
W, H, DW, DH = 1920, 1080, 400, 225
R = "D:/work/MeowZanting/PauseMeow/开发工具/解码内耗时分析/run/"
vals = [28, 29, 30, 31, 32, 33, 47, 48, 49, 50, 51, 100, 115, 116, 117, 118, 119,
        139, 140, 141, 142, 143, 157, 158, 159, 160, 161, 163, 164, 165, 166, 167, 200, 235, 236]
fused = np.fromfile(R + "solids_fused.raw", np.uint8).reshape(-1, DH, DW)
FS = 135200
raw = np.fromfile(R + "solids_scale.yuv", np.uint8)
S = raw.reshape(-1, FS)[:, :90000].reshape(-1, DH, DW)

def f902(mid): return min((mid * 19078 - 39084288) >> 14, 32767)
def f71c(mid): return (min(mid, 30189) * 19077 - 39057361) >> 14
def fsimd(mid):
    y = (mid * 19077 - 39057361) >> 14
    return max(-32768, min(y, 32767))

print(" v  | cat融合 | 902 | 71C | SIMD | cat仅缩放 | 模型S")
bad = {"902": [], "71C": [], "SIMD": []}
for i, v in enumerate(vals):
    mid = v << 7
    def vout(mid2): return max(0, min(255, ((64 << 12) + mid2 * 4096) >> 19))
    c_fused = int(np.bincount(fused[i, 112, 100:300]).argmax())     # 中间行
    c_s = int(np.bincount(S[i, 112, 100:300]).argmax())
    p902, p71, psim = vout(f902(mid)), vout(f71c(mid)), vout(fsimd(mid))
    pS = vout(mid)
    flags = []
    if c_fused != p902: flags.append("902✗"); bad["902"].append(v)
    if c_fused != p71: flags.append("71C✗"); bad["71C"].append(v)
    if c_fused != psim: flags.append("SIMD✗"); bad["SIMD"].append(v)
    sflag = "" if c_s == pS else "  S✗!"
    print(f"{v:4d} | {c_fused:4d} | {p902:3d} | {p71:3d} | {psim:4d} | {c_s:4d} | {pS:4d}  {' '.join(flags)}{sflag}")
for k, arr in bad.items():
    print(k, "失配:", arr)
PYEOF
