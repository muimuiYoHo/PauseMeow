import numpy as np
import sys

x = np.fromfile(sys.argv[1], np.uint8)
n = x.size // (400 * 375)
x = x.reshape(n, 375, 400)
print("帧数:", n)
a = x[:, :225, :]
b = x[:, 225:, :360]
pad = x[:, 225:, 360:]
print("a 区 min/max/mean: %d / %d / %.2f" % (a.min(), a.max(), a.mean()))
print("b 区 min/max/mean: %d / %d / %.2f" % (b.min(), b.max(), b.mean()))
u, c = np.unique(pad, return_counts=True)
print("pad 区 值分布:", dict(list(zip(u.tolist()[:6], c.tolist()[:6]))), ("… 共 %d 种" % len(u)) if len(u) > 6 else "")
print("第0帧 采样 a(1,1)=%d b(1,1)=%d pad(1,1)=%d" % (a[0, 1, 1], b[0, 1, 1], pad[0, 1, 1]))
