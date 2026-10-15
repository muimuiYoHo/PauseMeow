#!/bin/bash
# B39: 合成梯度校准 —— 直接测 cat 的真实 range 函数
# 源 = 256 级色带（每个值 8 行 × 全宽均匀），过 cat 融合链，逐带读输出
cd /d/work/MeowZanting/PauseMeow || exit 1
CAT=/d/work/MeowZanting/cat-ffmpeg/ffmpeg.exe
OUT=开发工具/解码内耗时分析/run
PY=/d/ProgramData/py3.12.10/python.exe
mkdir -p "$OUT"

echo "== 生成合成源（2 帧：v=0..127 / v=128..255）=="
"$PY" - <<'PYEOF'
import numpy as np
W, H = 1920, 1080
frames = []
for base in (0, 128):
    vals = []
    for i in range(H):
        v = base + i // 8
        vals.append(v if v <= base + 127 else 128)
    f = np.zeros(W * H * 3 // 2, np.uint8)
    f[:W * H] = np.repeat(np.array(vals, np.uint8), W)
    f[W * H:] = 128
    frames.append(f)
np.concatenate(frames).tofile(r"D:/work/MeowZanting/PauseMeow/开发工具/解码内耗时分析/run/synth.yuv")
print("synth 写好：2 帧")
PYEOF

echo "== cat 融合链与仅缩放链 =="
"$CAT" -hide_banner -loglevel error -nostdin -f rawvideo -pix_fmt yuv420p -s 1920x1080 -i "$OUT/synth.yuv" \
  -vf "format=yuv420p,scale=400:225:flags=area,format=gray" -frames:v 2 -f rawvideo -pix_fmt gray "$OUT/synth_fused.raw"
"$CAT" -hide_banner -loglevel error -nostdin -f rawvideo -pix_fmt yuv420p -s 1920x1080 -i "$OUT/synth.yuv" \
  -vf "format=yuv420p,scale=400:225:flags=area" -frames:v 2 -f rawvideo -pix_fmt yuv420p "$OUT/synth_scale.yuv"

echo "== 分析与对表 =="
"$PY" - <<'PYEOF'
import sys
import numpy as np
sys.path.insert(0, r"D:/ProgramData/ffmpeg_mui/ref")
import replica

W, H, DW, DH = 1920, 1080, 400, 225
R = "D:/work/MeowZanting/PauseMeow/开发工具/解码内耗时分析/run/"

xInc_v = ((H << 16) + (DH >> 1)) // DH
fone_v = 1 << (54 - min((H // DH).bit_length() - 1, 8))
vf, vpos, fs_v = replica.init_filter(H, DH, xInc_v, 1 << 12, 2, fone_v)
vpos_arr = np.array(vpos, np.int64)

fused = np.fromfile(R + "synth_fused.raw", np.uint8).reshape(-1, DH, DW)

# 候选 range 函数
def f_902(mid):
    return min((mid * 19078 - 39084288) >> 14, 32767)
def f_71C(mid):
    return (min(mid, 30189) * 19077 - 39057361) >> 14
def f_simd(mid):   # x86 SIMD: 无输入钳位 + packssdw 饱和到 int16
    y = (mid * 19077 - 39057361) >> 14
    return max(-32768, min(y, 32767))

def vstage(mid2):
    acc = (64 << 12) + mid2 * 4096
    return max(0, min(255, acc >> 19))

print("带值 v | 带内输出行 | cat | f902 | f71C | fSIMD")
bad = {k: [] for k in ("902", "71C", "SIMD")}
for frame_idx, base in enumerate((0, 128)):
    for k in range(128):
        v = base + k
        if v > 255:
            continue
        src_rows = [8 * k, 8 * k + 7]
        rows = [y for y in range(DH) if vpos_arr[y] >= src_rows[0] and vpos_arr[y] + fs_v - 1 <= src_rows[1]]
        if not rows:
            continue
        y0 = rows[len(rows) // 2]
        # 中部列采样（避开水平边界效应）
        cats = np.unique(fused[frame_idx, y0, 100:300])
        cval = int(cats[0]) if cats.size == 1 else None
        mid = v << 7
        p902 = vstage(f_902(mid)); p71 = vstage(f_71C(mid)); psim = vstage(f_simd(mid))
        marks = []
        if cval is not None and cval != p902: bad["902"].append(v)
        if cval is not None and cval != p71: bad["71C"].append(v)
        if cval is not None and cval != psim: bad["SIMD"].append(v)
        if cval is not None and (cval != p902 or cval != p71 or cval != psim):
            print(f"  {v:3d} | {y0:3d} | {cval:3d} | {p902:3d} | {p71:3d} | {psim:3d}")

for k, v in bad.items():
    print(f"候选 {k}: 失配 {len(v)} 个值", v[:20] if v else "")
PYEOF
