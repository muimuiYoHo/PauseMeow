import numpy as np
import sys

a = np.fromfile(sys.argv[1], np.uint8)
b = np.fromfile(sys.argv[2], np.uint8)
FS = 1920 * 1080 * 3 // 2
Y = 1920 * 1080
n = min(a.size, b.size) // FS
a = a[:n * FS].reshape(n, FS)
b = b[:n * FS].reshape(n, FS)
diff = a != b
per = diff.sum(axis=1)
nz = [(i, int(v)) for i, v in enumerate(per) if v]
print("帧数", n, "｜有差异帧", len(nz))
for i, v in nz[:15]:
    d = diff[i]
    print("  帧%-4d 差异 %7d（Y %6d / U %5d / V %5d）" %
          (i, v, int(d[:Y].sum()), int(d[Y:Y + Y // 4].sum()), int(d[Y + Y // 4:].sum())))
if nz:
    mx = 0
    for i, _ in nz[:300]:
        d = np.abs(a[i].astype(np.int16) - b[i].astype(np.int16))
        mx = max(mx, int(d.max()))
    print("  最大差值:", mx)
