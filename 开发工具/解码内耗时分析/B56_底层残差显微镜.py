# -*- coding: utf-8 -*-
"""
B56: 底层残差显微镜 + 常数嫌疑检验
  ① canvasgrab-a vs cat acc：帧 60/100/200/299 的位置/方向/相位分布
  ② replica 数学两个常数变体 vs cat acc：9.0.2 参数化 vs 7.1 硬编码（判定残差是否==常数差）
"""
import sys
import numpy as np
sys.path.insert(0, r"D:/ProgramData/ffmpeg_mui/ref")
import replica

W, H, DW, DH = 1920, 1080, 400, 225
R = "D:/work/MeowZanting/PauseMeow/开发工具/解码内耗时分析/run/"
FRAMES = [60, 100, 200, 299]

# 系数
xInc_h = ((W << 16) + (DW >> 1)) // DW
fone_h = 1 << (54 - min((W // DW).bit_length() - 1, 8))
hf, hpos, fs_h = replica.init_filter(W, DW, xInc_h, 1 << 14, 4, fone_h)
xInc_v = ((H << 16) + (DH >> 1)) // DH
fone_v = 1 << (54 - min((H // DH).bit_length() - 1, 8))
vf, vpos, fs_v = replica.init_filter(H, DH, xInc_v, 1 << 12, 2, fone_v)
hf_arr = np.array(hf, np.int64).reshape(DW, fs_h)
hpos_arr = np.array(hpos, np.int64)
vf_arr = np.array(vf, np.int64).reshape(DH, fs_v)
vpos_arr = np.array(vpos, np.int64)
hidx = hpos_arr[:, None] + np.arange(fs_h)[None, :]
vidx = vpos_arr[:, None] + np.arange(fs_v)[None, :]
vposmod = np.array([int(v) % 24 for v in vpos])

# 素材
FS_YUV = W * H * 3 // 2
raw = np.fromfile(R + "dec_cat_a.yuv", np.uint8)
Yfull = raw.reshape(-1, FS_YUV)[:, :W * H].reshape(-1, H, W).astype(np.int64)

cg = np.fromfile(R + "cg300_a.raw", np.uint8).reshape(-1, DH, DW).astype(np.int64)
acc = np.fromfile(R + "a_acc_single.raw", np.uint8).reshape(-1, DH, DW).astype(np.int64)

def 复刻(y8, variant):
    patches = y8[:, hidx]
    val = (patches * hf_arr[None, :, :]).sum(axis=2)
    mid = np.minimum(val >> 7, 32767)
    if variant == "7.1":
        mid2 = (np.minimum(mid, 30189) * 19077 - 39057361) >> 14
    else:
        mid2 = np.minimum(((mid * 19078 - 39084288) >> 14), 32767)
    pv = mid2[vidx].transpose(0, 2, 1)
    val2 = (pv * vf_arr[:, None, :]).sum(axis=2) + (64 << 12)
    return np.clip(val2 >> 19, 0, 255).astype(np.uint8)

print("=" * 60)
print("① canvasgrab vs cat acc 残差结构")
for F in FRAMES:
    d = cg[F] - acc[F]
    ys, xs = np.where(d != 0)
    n = len(ys)
    if n == 0:
        print(f"帧{F}: 0 差异")
        continue
    up = int(np.count_nonzero(d[ys, xs] > 0)); dn = int(np.count_nonzero(d[ys, xs] < 0))
    print(f"帧{F}: 差异 {n} | cg高 {up} / cg低 {dn}")
    ym = np.bincount(ys % 5, minlength=5)
    vd = {}
    for y, x in zip(ys, xs):
        vd[int(vposmod[y])] = vd.get(int(vposmod[y]), 0) + 1
    print(f"   y mod 5: {ym.tolist()}")
    print(f"   vpos%24: {sorted(vd.items())}")
    xu = np.unique(xs)
    segs = []; start = prev = int(xu[0])
    for x in xu[1:]:
        x = int(x)
        if x != prev + 1: segs.append((start, prev)); start = x
        prev = x
    segs.append((start, prev))
    print(f"   x 段数 {len(segs)}: {segs[:16]}")
    print(f"   前6: " + ", ".join(f"({int(ys[i])},{int(xs[i])},{int(cg[F][ys[i],xs[i]])},{int(acc[F][ys[i],xs[i]])})" for i in range(min(6, n))))

print()
print("=" * 60)
print("② replica 常数变体 vs cat acc（差异数对照）")
for F in FRAMES:
    p7 = 复刻(Yfull[F], "7.1")
    p90 = 复刻(Yfull[F], "9.0.2")
    d7 = int((p7 != acc[F]).sum())
    d90 = int((p90 != acc[F]).sum())
    print(f"帧{F}: 7.1-常数 vs acc: {d7}   9.0.2-常数 vs acc: {d90}")
