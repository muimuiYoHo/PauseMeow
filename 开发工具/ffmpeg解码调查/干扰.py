import sys, threading, time
import numpy as np

mode = sys.argv[1] if len(sys.argv) > 1 else "burn"
sec = float(sys.argv[2]) if len(sys.argv) > 2 else 40
N = 8
stop = time.time() + sec

if mode == "burn":
    # 8 线程 · 紧凑数组浮点循环（L2 内，CPU 满载 / 带宽近零）
    a = np.ones(1 << 15, dtype=np.float64)  # 256KB
    def work():
        x = a
        while time.time() < stop:
            for _ in range(400):
                x = x * 1.000001 + 0.000001
elif mode == "copy":
    # 8 线程 · 128MB 大数组拷贝循环（打满内存带宽）
    a = np.ones(64 << 20, dtype=np.uint8)  # 64MB
    b = np.empty_like(a)
    def work():
        while time.time() < stop:
            for _ in range(20):
                b[:] = a
else:
    sys.exit(1)

ths = [threading.Thread(target=work) for _ in range(N)]
for t in ths: t.start()
for t in ths: t.join()
