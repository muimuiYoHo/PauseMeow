# -*- coding: utf-8 -*-
# B84b 细节核查：btn 微差的来源 + 段边界 gradient 余量
import numpy as np
R = '开发工具/解码内耗时分析/run/'
a = np.loadtxt(R + 'b68_cpu.csv', delimiter=',', skiprows=1)   # cat
b = np.loadtxt(R + 'b80_mui_noskip.csv', delimiter=',', skiprows=1)  # mui

print('== btn 列 12183~12193（cat | mui）==')
for i in range(12182, 12193):
    print('  %d: cat %.4f/%.4f | mui %.4f/%.4f | diff %s | state %g/%g' % (
        i + 1, a[i, 2], a[i, 3], b[i, 2], b[i, 3],
        'F' if a[i, 6] != b[i, 6] else ('=' if a[i, 2] == b[i, 2] and a[i, 3] == b[i, 3] else '微差'),
        a[i, 6], b[i, 6]))

print()
print('== 继承模式核查：mui 12187 的 btn 值是否照抄邻居 ==')
for i in (12186, 12187, 12189):
    v = (round(b[i, 2], 4), round(b[i, 3], 4))
    hits = [(j + 1, round(b[j, 2], 4), round(b[j, 3], 4)) for j in range(i - 3, i + 4)
            if j != i and (round(b[j, 2], 4), round(b[j, 3], 4)) == v]
    print('  mui frame %d 值 %s 邻居重复: %s' % (i + 1, v, hits if hits else '无'))

print()
print('== 段边界 gradient 余量（boundary_diff < 0.25 检查）==')
for name, arr in [('cat', a), ('mui', b)]:
    st = arr[:, 6]
    ends, i, n = [], 0, len(st)
    while i < n:
        if st[i] != 0:
            s = i
            while i < n and st[i] != 0:
                i += 1
            ends.append(i)
        else:
            i += 1
    flags = []
    print('  %s 段数=%d' % (name, len(ends)))
    for e in ends:
        bd = arr[e, 1] if e < len(arr) else 0.0
        flags.append(bd < 0.25)
    # 与 cat 对比
    if name == 'mui':
        stc = a[:, 6]
        endsc, i = [], 0
        while i < n:
            if stc[i] != 0:
                while i < n and stc[i] != 0:
                    i += 1
                endsc.append(i)
            else:
                i += 1
        for k, (ec, em) in enumerate(zip(endsc, ends)):
            bdc, bdm = a[ec, 1], b[em, 1]
            print('    段%d: cat bd=%.4f（gradient=%s） mui bd=%.4f（%s）' % (
                k, bdc, bdc < 0.25, bdm, bdm < 0.25))
