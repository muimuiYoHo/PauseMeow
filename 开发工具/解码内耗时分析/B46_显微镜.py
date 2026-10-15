# -*- coding: utf-8 -*-
"""
B46: a 区残差显微镜 —— 反推差异像素在 val2 域的偏移结构
  帧 56（555 个差异）与帧 60（7023 个差异）：
  ① 方向统计（cat 比我们高/低）
  ② 对「cat 高1」像素：val2 mod 2^19 距下界多远（缺口）；对「cat 低1」：距上界多远
  ③ 前 20 个像素的全链中间值 dump（val2 / out / cat / 非融合）
"""
import sys
import numpy as np
sys.path.insert(0, r"D:/ProgramData/ffmpeg_mui/ref")
import replica

W, H, DW, DH = 1920, 1080, 400, 225
R = "D:/work/MeowZanting/PauseMeow/开发工具/解码内耗时分析/run/"
FRAMES = [56, 60, 100]

# ---- 系数 ----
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

FS_YUV = W * H * 3 // 2
raw = np.fromfile(R + "dec_cat_a.yuv", np.uint8)
Yfull = raw.reshape(-1, FS_YUV)[:, :W * H].reshape(-1, H, W).astype(np.int64)

O = np.fromfile(R + "a_cat_fused.raw", np.uint8).reshape(-1, DH, DW).astype(np.int64)
U = np.fromfile(R + "a_cat_unfused.raw", np.uint8).reshape(-1, DH, DW).astype(np.int64)

def 复刻全中间(y8):
    patches = y8[:, hidx]
    val = (patches * hf_arr[None, :, :]).sum(axis=2)
    mid = np.minimum(val >> 7, 32767)
    mid2 = (np.minimum(mid, 30189) * 19077 - 39057361) >> 14   # 7.1 变体
    pv = mid2[vidx].transpose(0, 2, 1)
    val2 = (pv * vf_arr[:, None, :]).sum(axis=2) + (64 << 12)
    return mid, mid2, val2

for F in FRAMES:
    mid, mid2, val2 = 复刻全中间(Yfull[F])
    out = np.clip(val2 >> 19, 0, 255)
    cat = O[F]
    d = out - cat
    ys, xs = np.where(d != 0)
    n = len(ys)
    up = int(np.count_nonzero(d[ys, xs] < 0))    # cat 高（我们低）
    dn = int(np.count_nonzero(d[ys, xs] > 0))    # cat 低（我们高）
    print(f"\n===== 帧 {F}: 差异 {n}  | cat 高 {up} / cat 低 {dn} =====")
    if n == 0:
        continue
    # 距边界缺口（val2 的低19位）
    low19 = val2[ys, xs] & ((1 << 19) - 1)
    need_up = d[ys, xs] < 0     # 我们需要 +：到下一个边界还要补多少
    need_dn = d[ys, xs] > 0
    if need_up.any():
        gap_up = (1 << 19) - low19[need_up]           # 需要 +gap 才能 +1
        print(f"  [cat 高] 需补跳 gap: 中位 {int(np.median(gap_up))}  范围 {gap_up.min()}..{gap_up.max()}  (<8192 的比例 {np.mean(gap_up < 8192):.2%})")
    if need_dn.any():
        gap_dn = low19[need_dn] + 1                    # 需要 -gap 才能 -1
        print(f"  [cat 低] 需下跳 gap: 中位 {int(np.median(gap_dn))}  范围 {gap_dn.min()}..{gap_dn.max()}  (<8192 的比例 {np.mean(gap_dn < 8192):.2%})")
    # 前 20 个 dump
    print("  前 20 差异 (y,x) → out/val2low19/cat/unfused/mid2@xy:")
    for i in range(min(20, n)):
        y, x = int(ys[i]), int(xs[i])
        m2 = mid2[vpos_arr[y]:vpos_arr[y] + fs_v, x]
        print(f"    ({y:3d},{x:3d}) out={int(out[y,x]):3d} low19={int(low19[i]):6d} cat={int(cat[y,x]):3d} unf={int(U[F][y,x]):3d} mid2rows={m2.tolist()}")
