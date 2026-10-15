import sys

f1, f2 = sys.argv[1], sys.argv[2]
a = open(f1, 'rb').read()
b = open(f2, 'rb').read()
print("大小:", len(a), len(b), "相等:", len(a) == len(b))
FS = int(sys.argv[3]) if len(sys.argv) > 3 else 400 * 375  # 帧字节；默认合并帧
W = 400
n = min(len(a), len(b)) // FS
坏 = []
for i in range(n):
    A = a[i * FS:(i + 1) * FS]
    B = b[i * FS:(i + 1) * FS]
    if A != B:
        cnt = 0; mx = 0; za = 0; zb = 0; up = 0; dn = 0
        for j in range(FS):
            if A[j] != B[j]:
                d = B[j] - A[j]
                cnt += 1
                if abs(d) > mx: mx = abs(d)
                if d > 0: up += 1
                else: dn += 1
                if (j // W) < 225: za += 1
                else: zb += 1
        坏.append((i, cnt, mx, za, zb, up, dn))
print("有差异的帧数: %d / %d" % (len(坏), n))
for t in 坏[:12]:
    print("  帧%-4d 差异 %6d 字节 · maxΔ=%d · a区 %d / b区 %d · 上偏 %d / 下偏 %d" % t)
tot = sum(t[1] for t in 坏)
print("差异总字节 %d（占全部 %.4f%%）" % (tot, 100.0 * tot / max(1, n * FS)))
