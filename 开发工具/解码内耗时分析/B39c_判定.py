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
vf_arr = np.array(vf, np.int64).reshape(DH, fs_v)
print("vfs =", fs_v, " Σvf 各行:", np.unique(vf_arr.sum(axis=1))[:5])

fused = np.fromfile(R + "synth_fused.raw", np.uint8).reshape(-1, DH, DW)
FS = 135200
raws = np.fromfile(R + "synth_scale.yuv", np.uint8)
S = raws.reshape(-1, FS)[:, :90000].reshape(-1, DH, DW)

print("=== ① 同一带不同行的一致性（fused）===")
bad_rows = 0
for frame_idx, base in enumerate((0, 128)):
    for k in range(128):
        v = base + k
        if v > 255:
            continue
        rows = [y for y in range(DH) if vpos_arr[y] >= 8 * k and vpos_arr[y] + fs_v - 1 <= 8 * k + 7]
        if len(rows) < 2:
            continue
        vals = [int(np.bincount(fused[frame_idx, y, 100:300]).argmax()) for y in rows]
        if len(set(vals)) > 1:
            bad_rows += 1
            if bad_rows <= 10:
                print(f"  v={v} rows={rows} vals={vals}")
print("  行不一致的带数:", bad_rows)

print("=== ② 仅缩放链 S vs 无 range 模型 ===")
mismatch = []
for frame_idx, base in enumerate((0, 128)):
    for k in range(128):
        v = base + k
        if v > 255:
            continue
        rows = [y for y in range(DH) if vpos_arr[y] >= 8 * k and vpos_arr[y] + fs_v - 1 <= 8 * k + 7]
        if not rows:
            continue
        y0 = rows[len(rows) // 2]
        cval = int(np.bincount(S[frame_idx, y0, 100:300]).argmax())
        mid = v << 7
        acc = (64 << 12) + mid * 4096
        pred = max(0, min(255, acc >> 19))
        if cval != pred:
            mismatch.append((v, cval, pred))
print("  S 失配数:", len(mismatch), mismatch[:15])
