import numpy as np

R = "D:/work/MeowZanting/PauseMeow/开发工具/解码内耗时分析/run/"

FS = 135200           # Y 90000 + U 22600 + V 22600（225 奇数 → 色度 113 行）
raw = np.fromfile(R + "s_scale_only.yuv420p", np.uint8)
nfr = raw.size // FS
print("S 帧数:", nfr)
S = raw[:nfr * FS].reshape(-1, FS)[:, :90000].reshape(-1, 225, 400).astype(np.int64)
O = np.fromfile(R + "a_cat_fused.raw", np.uint8).reshape(-1, 225, 400).astype(np.int64)
n = min(len(S), len(O))
print("公用帧数:", n)

# LUT：1:1 gray 映射（与 b 区同款公式）
coeff, offset = 19078, -39084288
lut = np.zeros(256, np.int64)
for v in range(256):
    mid = min(v << 7, 32767)
    mid2 = min((mid * coeff + offset) >> 14, 32767)
    acc = (64 << 12) + mid2 * (1 << 12)
    lut[v] = max(0, min(255, acc >> 19))

for F in (56, 60, 100, 200):
    s, o = S[F], O[F]
    pred = lut[s]
    bad = int((pred != o).sum())
    print(f"帧{F:3d}: O vs LUT[S] 差异 {bad}/90000   ·  S vs O 自身差异 {int((s != o).sum())}")

# 附加：S 与 cg(kernel) 的对照——看看 kernel 是否 == LUT[S] 的另一种组合
CG = np.fromfile(R + "a_canvasgrab.raw", np.uint8).reshape(-1, 225, 400).astype(np.int64)
for F in (56, 60):
    print(f"帧{F:3d}: cg vs LUT[S] 差异 {int((lut[S[F]] != CG[F]).sum())}")
