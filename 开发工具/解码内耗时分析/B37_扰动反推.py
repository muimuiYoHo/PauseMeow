# B37: 逆向量化 —— 差异像素的 acc 距桶边界距离，反推扰动幅度
import sys
import numpy as np

sys.path.insert(0, r"D:/ProgramData/ffmpeg_mui/ref")
import replica

W, H, DW, DH = 1920, 1080, 400, 225
R = "D:/work/MeowZanting/PauseMeow/开发工具/解码内耗时分析/run/"

xInc_h = ((W << 16) + (DW >> 1)) // DW
xInc_v = ((H << 16) + (DH >> 1)) // DH
fone_h = 1 << (54 - min((W // DW).bit_length() - 1, 8))
fone_v = 1 << (54 - min((H // DH).bit_length() - 1, 8))
hf, hpos, fs_h = replica.init_filter(W, DW, xInc_h, 1 << 14, 4, fone_h)
vf, vpos, fs_v = replica.init_filter(H, DH, xInc_v, 1 << 12, 2, fone_v)
hf_arr = np.array(hf, dtype=np.int64).reshape(DW, fs_h)
vf_arr = np.array(vf, dtype=np.int64).reshape(DH, fs_v)
hpos_arr = np.array(hpos, dtype=np.int64)
vpos_arr = np.array(vpos, dtype=np.int64)
hidx = hpos_arr[:, None] + np.arange(fs_h)[None, :]
vidx = vpos_arr[:, None] + np.arange(fs_v)[None, :]

src = np.fromfile(R + "dec_cat_a.yuv", np.uint8)

for F in (56, 60):
    y8 = src[F * W * H * 3 // 2: F * W * H * 3 // 2 + W * H].reshape(H, W).astype(np.int64)
    cat = np.fromfile(R + "a_cat_fused.raw", np.uint8).reshape(-1, DH, DW)[F]
    cg = np.fromfile(R + "a_canvasgrab.raw", np.uint8).reshape(-1, DH, DW)[F]

    patches = y8[:, hidx]
    val = (patches * hf_arr[None, :, :]).sum(axis=2)
    mid = np.minimum(val >> 7, 32767)
    mid2 = np.minimum((mid * 19078 - 39084288) >> 14, 32767)
    pv = mid2[vidx].transpose(0, 2, 1)
    acc = (pv * vf_arr[:, None, :]).sum(axis=2) + (64 << 12)
    out = np.clip(acc >> 19, 0, 255)

    d = cg != cat
    ys, xs = np.where(d)
    mod = acc[ys, xs] % 524288
    up = cg[ys, xs] > cat[ys, xs]
    print(f"== 帧{F}: 差异 {len(xs)}（cg 高 {int(up.sum())} / 低 {int((~up).sum())}）==")
    for tag, sel in [("cg=cat+1", up), ("cg=cat-1", ~up)]:
        if not sel.any():
            continue
        m = mod[sel]
        # cg 高 = 我跨到了上边界之上 → m 应距离 0 很近（小值）；
        # cg 低 = 我跨到了下边界之下 → m 应距离 524288 很近（大值）
        if tag == "cg=cat+1":
            near = m
            est = near.max()
            print(f"  {tag}: n={sel.sum()} · m 分布: min={near.min()} p50={int(np.percentile(near,50))} p90={int(np.percentile(near,90))} max={int(est)}")
        else:
            near = 524288 - m
            print(f"  {tag}: n={sel.sum()} · 距上边界: p50={int(np.percentile(near,50))} max={int(near.max())}")
    # 全体像素的对照分布
    print(f"  对照（全图 mod）: p50={int(np.percentile(acc % 524288, 50))}")
