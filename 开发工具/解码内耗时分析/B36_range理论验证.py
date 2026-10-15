# B36: 验证「range 常数版本差」理论 —— 帧56 上对比两个公式，看谁匹配谁
#   7.1 公式: mid2 = (min(mid,30189)*19077 - 39057361) >> 14
#   9.0.2 公式: mid2 = min((mid*19078 - 39084288) >> 14, 32767)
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
F = 56
y8 = src[F * W * H * 3 // 2: F * W * H * 3 // 2 + W * H].reshape(H, W).astype(np.int64)

cat = np.fromfile(R + "a_cat_fused.raw", np.uint8).reshape(-1, DH, DW)[F]
cg = np.fromfile(R + "a_canvasgrab.raw", np.uint8).reshape(-1, DH, DW)[F]

# hScale8To15 + 两版 range
patches = y8[:, hidx]
val = (patches * hf_arr[None, :, :]).sum(axis=2)
mid = np.minimum(val >> 7, 32767)

mid2_71 = (np.minimum(mid, 30189) * 19077 - 39057361) >> 14
mid2_902 = np.minimum((mid * 19078 - 39084288) >> 14, 32767)

def vstage(mid2):
    pv = mid2[vidx].transpose(0, 2, 1)
    val2 = (pv * vf_arr[:, None, :]).sum(axis=2) + (64 << 12)
    return np.clip(val2 >> 19, 0, 255).astype(np.uint8)

out_71 = vstage(mid2_71)
out_902 = vstage(mid2_902)

for name, out in [("7.1公式", out_71), ("9.0.2公式", out_902)]:
    d_cat = int((out != cat).sum())
    d_cg = int((out != cg).sum())
    print(f"{name}: vs cat_fused 差异 {d_cat}/90000 · vs canvasgrab 差异 {d_cg}/90000")

print("canvasgrab vs cat_fused:", int((cg != cat).sum()), "/90000")
