# -*- coding: utf-8 -*-
"""
B45: 用 replay 精确系数复刻 -ss 236.433333 段的 cat 融合输出（帧对齐版）
  对比对象：a_cat_fused.raw（cat 全链 a 区 300 帧）；素材 dec236_selY.raw（同段帧 0/56/60/100/200/299 的 Y）
  两个 range 变体：
    7.1   : (min(mid,30189)*19077 - 39057361) >> 14   （cat 硬编码）
    9.0.2 : (mid*19078 - 39084288) >> 14, min(...,32767)
  输出：每帧差异数 + 帧 56/60 的差异像素空间分布（找结构线索）
"""
import sys
import numpy as np
sys.path.insert(0, r"D:/ProgramData/ffmpeg_mui/ref")
import replica

W, H, DW, DH = 1920, 1080, 400, 225
R = "D:/work/MeowZanting/PauseMeow/开发工具/解码内耗时分析/run/"

# ---- 系数（与 replica 同源）----
xInc_h = ((W << 16) + (DW >> 1)) // DW
fone_h = 1 << (54 - min((W // DW).bit_length() - 1, 8))
hf, hpos, fs_h = replica.init_filter(W, DW, xInc_h, 1 << 14, 4, fone_h, verbose_tag="H")
xInc_v = ((H << 16) + (DH >> 1)) // DH
fone_v = 1 << (54 - min((H // DH).bit_length() - 1, 8))
vf, vpos, fs_v = replica.init_filter(H, DH, xInc_v, 1 << 12, 2, fone_v, verbose_tag="V")

hf_arr = np.array(hf, np.int64).reshape(DW, fs_h)
hpos_arr = np.array(hpos, np.int64)
vf_arr = np.array(vf, np.int64).reshape(DH, fs_v)
vpos_arr = np.array(vpos, np.int64)

print("Σhf 列和 unique:", np.unique(hf_arr.sum(axis=1)))
print("Σvf 行和 unique:", np.unique(vf_arr.sum(axis=1)))
print("hpos[:6]:", hpos_arr[:6], " hpos[-6:]:", hpos_arr[-6:])
print("vpos[:6]:", vpos_arr[:6], " vpos[-6:]:", vpos_arr[-6:])

hidx = hpos_arr[:, None] + np.arange(fs_h)[None, :]
vidx = vpos_arr[:, None] + np.arange(fs_v)[None, :]

# ---- 素材：dec_cat_a.yuv = cat -ss 0 前 300 帧软解全滤波（与 a_cat_fused.raw 同源对齐）----
FRAMES = [0, 56, 60, 100, 200, 299]
FS_YUV = W * H * 3 // 2
raw = np.fromfile(R + "dec_cat_a.yuv", np.uint8)
NF = raw.size // FS_YUV
print("解码帧数:", NF, "（应为 300）")
Yfull = raw.reshape(NF, FS_YUV)[:, :W * H].reshape(NF, H, W).astype(np.int64)
Y = Yfull[np.array(FRAMES)]
print("取帧:", FRAMES)

O = np.fromfile(R + "a_cat_fused.raw", np.uint8).reshape(-1, DH, DW)

def 复刻(y8, variant):
    patches = y8[:, hidx]                       # (1080, 400, fs_h)
    val = (patches * hf_arr[None, :, :]).sum(axis=2)
    mid = np.minimum(val >> 7, 32767)           # 15bit tv
    if variant == "7.1":
        mid2 = (np.minimum(mid, 30189) * 19077 - 39057361) >> 14
    else:  # 9.0.2
        mid2 = np.minimum(((mid * 19078 - 39084288) >> 14), 32767)
    pv = mid2[vidx].transpose(0, 2, 1)          # (225, 400, fs_v)
    val2 = (pv * vf_arr[:, None, :]).sum(axis=2) + (64 << 12)
    return np.clip(val2 >> 19, 0, 255).astype(np.uint8)

for variant in ("7.1", "9.0.2"):
    print(f"\n===== range 变体：{variant} =====")
    total = 0
    OUT_ACC = []
    for k, fidx in enumerate(FRAMES):
        out = 复刻(Y[k], variant)
        OUT_ACC.append(out)
        g = O[fidx]
        d = out.astype(np.int64) - g.astype(np.int64)
        nbad = int(np.count_nonzero(d))
        total += nbad
        print(f"帧{fidx:3d}: 差异 {nbad}/90000  max|d| {int(np.abs(d).max())}")
        if nbad and nbad < 60000:
            ys, xs = np.where(d != 0)
            ux = np.unique(xs)
            seg = []
            start = prev = int(ux[0])
            for x in ux[1:]:
                x = int(x)
                if x != prev + 1:
                    seg.append((start, prev)); start = x
                prev = x
            seg.append((start, prev))
            print(f"   x 段: {seg[:12]}")
            print(f"   前6差异(y,x,out,cat): " + ", ".join(
                f"({int(ys[i])},{int(xs[i])},{int(out[ys[i],xs[i]])},{int(g[ys[i],xs[i]])})"
                for i in range(min(6, len(ys)))))
    print(f"总差异: {total}")
    np.array(OUT_ACC, np.uint8).tofile(R + f"B45_replica6_{variant.replace('.', '_')}.raw")
    print(f"  已存 B45_replica6_{variant.replace('.', '_')}.raw")
