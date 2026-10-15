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

# 收集每值约束：out = clip(( (64<<12) + mid2*4096 )>>19)  → mid2 的可行区间
cons = []   # (mid, lo, hi)
for frame_idx, base in enumerate((0, 128)):
    k = 0
    for band in range(128):
        v = base + band
        if v > 255:
            continue
        rows = [y for y in range(DH) if vpos_arr[y] >= 8 * band and vpos_arr[y] + fs_v - 1 <= 8 * band + 7]
        if not rows:
            continue
        y0 = rows[len(rows) // 2]
        out = int(np.bincount(fused[frame_idx, y0, 100:300]).argmax())
        if out >= 255:
            lo, hi = 32576, 32767
        else:
            lo = -((-(out * 524288 - 262144)) // 4096)
            hi = ((out + 1) * 524288 - 262145) // 4096
            lo = max(lo, 0)
        cons.append((v << 7, lo, hi))

print("约束数:", len(cons))

# 扫描 (shift s, coeff c)：求可行 o 交集
found = []
for s in range(10, 18):
    base_c = 19078 << (s - 14) if s >= 14 else 19078 >> (14 - s)
    for c in range(base_c - 600, base_c + 601):
        o_lo = None
        o_hi = None
        ok = True
        for mid, lo, hi in cons:
            need_lo = lo << s
            need_hi = ((hi + 1) << s) - 1
            a = need_lo - c * mid          # o >= a
            b = need_hi - c * mid          # o <= b
            if o_lo is None or a > o_lo:
                o_lo = a
            if o_hi is None or b < o_hi:
                o_hi = b
            if o_lo > o_hi:
                ok = False
                break
        if ok:
            found.append((s, c, o_lo, o_hi))
            print(f"★ 可行: shift={s} coeff={c} offset∈[{o_lo},{o_hi}] (范围宽 {o_hi-o_lo})")

if not found:
    print("✗ 线性+单次移位族内无解 —— f 不是该族成员")

# 顺带展示 6 个问题值的约束
print("问题值约束：")
for mid, lo, hi in cons:
    vv = mid >> 7
    if vv in (31, 49, 117, 141, 159, 165):
        print(f"  v={vv} mid={mid} mid2∈[{lo},{hi}]（我的902公式={(min((mid*19078-39084288)>>14,32767))}）")
