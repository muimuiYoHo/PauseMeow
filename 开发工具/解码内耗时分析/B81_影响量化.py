# -*- coding: utf-8 -*-
# B81 量化：cat vs mui 的字节差异 → diff 值 → 0.05 阈值翻转风险
# 输入：b68_cpu.csv（cat 基线，非SL）/ b80_mui_noskip.csv（mui，非SL）/ b79b raw 对
import numpy as np

R = '开发工具/解码内耗时分析/run/'
a = np.loadtxt(R + 'b68_cpu.csv', delimiter=',', skiprows=1)   # cat
b = np.loadtxt(R + 'b80_mui_noskip.csv', delimiter=',', skiprows=1)  # mui
print('形状:', a.shape, b.shape)

print('\n── 1) 非 diff 列一致性 ──')
for ci, cn in [(0, 'frame'), (2, 'btn_pause'), (3, 'btn_run'), (4, 'spd1'), (5, 'spd2'), (6, 'state')]:
    same = bool((a[:, ci] == b[:, ci]).all())
    print(f'  {cn:10s} 一致: {same}')

print('\n── 2) diff 列差异量级 ──')
da, db = a[:, 1], b[:, 1]
d = np.abs(da - db)
print('  |Δ| max=%.6f  p99=%.6f  mean=%.6f  非零帧=%d/%d' % (d.max(), np.percentile(d, 99), d.mean(), int((d > 0).sum()), len(d)))

print('\n── 3) 0.05 阈值翻转（diff<0.05 布尔翻转的帧）──')
flip = ((da < 0.05) != (db < 0.05))
print('  翻转帧数:', int(flip.sum()))
if flip.sum():
    idx = np.where(flip)[0]
    for i in idx[:20]:
        print(f'    frame {i+1}: cat={da[i]:.6f} mui={db[i]:.6f} state(cat/mui)={a[i,6]:.0f}/{b[i,6]:.0f}')

print('\n── 4) 距离阈值的余量分布 ──')
t = 0.05
for tag, col in [('cat', da), ('mui', db)]:
    m = np.abs(col - t)
    print(f'  {tag}: min|d-0.05|=%.6f  <0.059=%d帧  <0.02=%d帧  <0.01=%d帧' %
          (m.min(), int((m < 0.059).sum()), int((m < 0.02).sum()), int((m < 0.01).sum())))

idx = np.where(np.abs(da - t) < 0.03)[0]
print('  cat 距阈值 <0.03 的帧（前 30）:', (idx[:30] + 1).tolist())
for i in idx[:12]:
    print(f'    frame {i+1}: cat={da[i]:.4f} mui={db[i]:.4f}')

print('\n── 5) 其他阈值余量 ──')
print('  gradient 阈值 0.25（freeze*5）：cat 在 [0.2,0.3] 的帧数 =', int(((da > 0.2) & (da < 0.3)).sum()))
print('  misdelete 阈值 0.5：cat >=0.5 帧数 =', int((da >= 0.5).sum()), '（误删检查用）')

print('\n── 6) raw 物证复核（b79b，scale+gray 300 帧 ×90000）──')
c = np.fromfile(R + 'b79b_cat.raw', np.uint8)
m = np.fromfile(R + 'b79b_mui.raw', np.uint8)
print('  字节数:', c.size, m.size, ' 帧数:', c.size / 90000)
c = c.reshape(-1, 90000); m = m.reshape(-1, 90000)
dd = c != m
print('  差异字节 %d / %d = %.4f%%' % (dd.sum(), dd.size, 100.0 * dd.sum() / dd.size))
df = c.astype(np.int16) - m.astype(np.int16)
print('  方向: cat高 %d / cat低 %d / 相等 %d' % ((df > 0).sum(), (df < 0).sum(), (df == 0).sum()))
per = dd.sum(axis=1)
nz = np.nonzero(per)[0]
print('  首个差异帧:', nz[:5].tolist() if len(nz) else '无', ' max/帧:', int(per.max()) if len(per) else 0)

print('\n── 7) 混合 vs 纯 mui / 纯 cat（B81 新数据）──')
m1 = np.loadtxt(R + 'b81_mix1.csv', delimiter=',', skiprows=1)
for tag, base in [('纯 mui(b80_mui_noskip)', b), ('cat 基线(b68_cpu)', a)]:
    rows = np.where((m1 != base).any(axis=1))[0]
    print(f'  【混合 vs {tag}】全列差异行 {len(rows)}')
    if len(rows):
        print('    行范围(1based):', int(rows.min()) + 2, '~', int(rows.max()) + 2)
        print('    列差异分布(frame,diff,btn_p,btn_r,spd1,spd2,state):', (m1 != base).sum(axis=0).tolist())
        dd2 = np.abs(m1[:, 1] - base[:, 1])
        print('    max|diffΔ|=%.6f  mean=%.6f' % (dd2.max(), dd2.mean()))
        flip = ((m1[:, 1] < 0.05) != (base[:, 1] < 0.05)).sum()
        print('    diff<0.05 布尔翻转帧数:', int(flip))
        for ci, cn in [(2, 'btn_pause'), (3, 'btn_run'), (4, 'spd1'), (5, 'spd2'), (6, 'state')]:
            if not (m1[:, ci] == base[:, ci]).all():
                print(f'    ⚠ {cn} 列有差异!')
    else:
        print('    ✓ 逐字节一致')
