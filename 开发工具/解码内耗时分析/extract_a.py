import numpy as np
import sys

# 从 375 高合并帧中抽出 a 区（前 225 行）→ 400x225 帧序列
src, dst = sys.argv[1], sys.argv[2]
x = np.fromfile(src, np.uint8).reshape(-1, 375, 400)
np.ascontiguousarray(x[:, :225, :]).tofile(dst)
print("抽取完成:", x.shape[0], "帧 ->", dst)
