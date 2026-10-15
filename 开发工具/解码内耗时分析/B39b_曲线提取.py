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

def f_902(mid):
    return min((mid * 19078 - 39084288) >> 14, 32767)

print("v | mid | cat | 隐含mid2区间 | 我的mid2 | Δlo | Δhi")
for frame_idx, base in enumerate((0, 128)):
    for k in range(128):
        v = base + k
        if v > 255:
            continue
        rows = [y for y in range(DH) if vpos_arr[y] >= 8 * k and vpos_arr[y] + fs_v - 1 <= 8 * k + 7]
        if not rows:
            continue
        y0 = rows[len(rows) // 2]
        cols = fused[frame_idx, y0, 100:300]
        cval = int(np.bincount(cols).argmax())
        # out = (64<<12 + mid2*4096)>>19  → mid2 ∈ [ceil((out*2^19 - 2^18)/4096), ...]
        lo = -(-(cval * 524288 - 262144) // 4096)          # 向上取整
        hi = ((cval + 1) * 524288 - 262145) // 4096
        mid = v << 7
        mine = f_902(mid)
        dlo, dhi = lo - mine, hi - mine
        flag = "" if dlo <= 0 <= dhi else "  <<< 失配"
        if flag or v in (30, 31, 32, 48, 49, 50, 116, 117, 118, 140, 141, 142, 158, 159, 160, 164, 165, 166):
            print(f"{v:3d} | {mid:5d} | {cval:3d} | [{lo},{hi}] | {mine} | {dlo:+4d} | {dhi:+4d}{flag}")
