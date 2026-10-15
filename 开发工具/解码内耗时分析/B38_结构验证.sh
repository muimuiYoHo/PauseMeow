#!/bin/bash
# B38: 验证 cat 融合路径的真实结构 —— O(融合输出) == LUT[S(仅缩放tv输出)] ?
cd /d/work/MeowZanting/PauseMeow || exit 1
CAT=/d/work/MeowZanting/cat-ffmpeg/ffmpeg.exe
V="测试集/通用-1.mp4"
OUT=开发工具/解码内耗时分析/run
mkdir -p "$OUT"

# S: 仅缩放（yuv420p 输出，取 Y）——300 帧
"$CAT" -hide_banner -loglevel error -nostdin -threads 16 -i "$V" -frames:v 300 \
  -vf "format=yuv420p,scale=400:225:flags=area" -f rawvideo -pix_fmt yuv420p "$OUT/s_scale_only.yuv420p"
ls -la "$OUT/s_scale_only.yuv420p"

/d/ProgramData/py3.12.10/python.exe - <<'PYEOF'
import numpy as np
R = "D:/work/MeowZanting/PauseMeow/开发工具/解码内耗时分析/run/"

# S 的 Y 平面：400x225，帧 = 400*225*3/2 = 135000 字节
raw = np.fromfile(R + "s_scale_only.yuv420p", np.uint8)
FS = 400 * 225 * 3 // 2
Y = 400 * 225
S = raw.reshape(-1, FS)[:, :Y].reshape(-1, 225, 400).astype(np.int64)
O = np.fromfile(R + "a_cat_fused.raw", np.uint8).reshape(-1, 225, 400).astype(np.int64)
n = min(len(S), len(O))
print("帧数:", n)

# LUT: 1:1 gray 映射（与 b 区同款公式）
coeff, offset = 19078, -39084288
lut = np.zeros(256, np.int64)
for v in range(256):
    mid = min(v << 7, 32767)
    mid2 = min((mid * coeff + offset) >> 14, 32767)
    acc = (64 << 12) + mid2 * (1 << 12)
    out = acc >> 19
    lut[v] = max(0, min(255, out))

for F in (56, 60, 100):
    s, o = S[F], O[F]
    pred = lut[s]
    bad = int((pred != o).sum())
    print(f"帧{F}: O vs LUT[S] 差异 {bad}/90000")
    bad2 = int((s != o).sum())
    print(f"        S vs O 自身差异 {bad2}/90000")
PYEOF
