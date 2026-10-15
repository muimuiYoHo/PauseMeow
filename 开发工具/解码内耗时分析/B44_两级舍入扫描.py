import numpy as np

R = "D:/work/MeowZanting/PauseMeow/开发工具/解码内耗时分析/run/"
O = np.fromfile(R + "full256_fused.raw", np.uint8).reshape(256, 225, 400)
G = [int(np.bincount(O[v, 112, 100:300]).argmax()) for v in range(256)]
G = np.array(G, np.int64)


def vout(mid2):
    if mid2 > 32767: mid2 = 32767
    return max(0, min(255, ((64 << 12) + mid2 * 4096) >> 19))


best = (999, None)
for coeff, roff in ((19078, -39084288), (19077, -39057361), (19077, -39084288), (19078, -39057361)):
    for s1, s2 in ((7, 7), (8, 6), (6, 8), (9, 5), (5, 9), (10, 4), (4, 10), (11, 3), (12, 2)):
        for a1 in (0, 16, 32, 48, 64, 96, 127, 128, 192, 255):
            for a2 in (0, 16, 32, 48, 64, 96, 127, 128, 192, 255):
                bad = 0
                for v in range(256):
                    mid = v << 7
                    P = mid * coeff + roff
                    x = (P + a1) >> s1
                    y = (x + a2) >> s2
                    if vout(y) != G[v]:
                        bad += 1
                        if bad > best[0]:
                            break
                if bad < best[0]:
                    best = (bad, (coeff, roff, s1, s2, a1, a2))
                    print("新最优:", best)

print("=== 最终最优 ===", best)
