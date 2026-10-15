# -*- coding: utf-8 -*-
# B82 记录：solve_range_convert → 19078/-39084288；与 7.1 差异域；内核表达式等价性
import numpy as np

# 复算 9.0.2 solve_range_convert（全文对照已读：swscale.c 577-621）
ASF, MULT, TOTAL = 7, 14, 21
coeff = (((255 << TOTAL) // (235 - 16)) + ((1 << ASF) - 1)) >> ASF
offset = (255 << TOTAL) - (235 << ASF) * coeff + (1 << (MULT - 1))
print('solve_range_convert: coeff=%d  offset=%d' % (coeff, offset))
assert coeff == 19078 and offset == -39084288, '推导与源码不符！'

# 全值域对比：7.1 硬编码版 vs 9.0.2 参数化版（mid ∈ [0,32767]）
mid = np.arange(0, 32768, dtype=np.int64)
f902 = np.minimum((mid * 19078 - 39084288) >> 14, 32767)
f71 = (np.minimum(mid, 30189) * 19077 - 39057361) >> 14
d = f71 != f902
print('两版差异 mid 数: %d / 32768（%.1f%%）' % (d.sum(), 100.0 * d.sum() / 32768))
w = np.where(d)[0]
print('首个差异 mid:', int(w[0]), ' 样例 (mid, f71, f902):',
      [(int(m), int(f71[m]), int(f902[m])) for m in w[:6]])
print('端点: f902(0)=%d f902(2048)=%d f902(32640)=%d' % (f902[0], f902[2048], f902[32640]))
print('（内核表达式 = min((mid*19078-39084288)>>14,32767)，与 CPU C 逐位同构）')
