#!/usr/bin/env bash
# B74：mui 分片（8 片）切片 + 上传 CloudBase + 云端回拉验证
# ⚠️ 已过时：本脚本内嵌旧 SHA（660bdfc…，cat7.1 语义版）——现役见 B85（重对齐后重传）。
# 用途：「下载中断恢复」的云端配套 —— 片级续传需要云端以分片形式存放
set -u
SRC=/d/ProgramData/ffmpeg_mui/dist/ffmpeg_mui.exe
OUT=/d/ProgramData/ffmpeg_mui/dist/parts
mkdir -p "$OUT"

echo "=== ① 切片（8 × 1,709,440 = 13,675,520）+ 回拼校验 ==="
/d/ProgramData/py3.12.10/python.exe - <<'PYEOF'
import hashlib, os
src = r"D:/ProgramData/ffmpeg_mui/dist/ffmpeg_mui.exe"
out = r"D:/ProgramData/ffmpeg_mui/dist/parts"
data = open(src, "rb").read()
print("  源文件:", len(data), "字节")
assert len(data) == 13675520, f"源文件尺寸异常: {len(data)}"
PS = 1709440
n = len(data) // PS
assert n == 8 and n * PS == len(data), "必须整除（8 × 1709440）"
for i in range(n):
    chunk = data[i*PS:(i+1)*PS]
    open(os.path.join(out, f"ffmpeg_mui.part{i:02d}"), "wb").write(chunk)
    print(f"    part{i:02d}: {len(chunk)} 字节")
cat = b"".join(open(os.path.join(out, f"ffmpeg_mui.part{i:02d}"), "rb").read() for i in range(n))
got = hashlib.sha256(cat).hexdigest()
want = "660bdfc15921f4abdc55ebd792770d5ad6b362d417a278471a153f79d9f628c1"
print("  回拼 SHA256:", got)
assert got == want, "回拼不一致！"
print("  回拼一致 ✓（与定稿 ffmpeg_mui.exe 逐字节相同）")
PYEOF

echo
echo "=== ② 上传 8 片到 CloudBase ==="
export PATH="/c/Users/35845/.workbuddy/binaries/node/cli-connector-packages:$PATH"
tcb env use mui-d7gax0z2m2cc26e1a > /dev/null 2>&1 || true
for i in 00 01 02 03 04 05 06 07; do
  R=$(timeout 150 tcb hosting deploy "$OUT/ffmpeg_mui.part$i" "ffmpeg_mui/parts/ffmpeg_mui.part$i" 2>&1 | tail -2 | tr '\n' ' ')
  echo "  part$i → $R"
done

echo
echo "=== ③ 云端验证（拉回 part03 / part07 对比）==="
for i in 03 07; do
  curl -s --noproxy '*' --max-time 60 -o "/d/ffcmp/mui_p$i.bin" "https://mui-d7gax0z2m2cc26e1a-1503326486.tcloudbaseapp.com/ffmpeg_mui/parts/ffmpeg_mui.part$i"
  SZ=$(stat -c%s "/d/ffcmp/mui_p$i.bin" 2>/dev/null || echo 0)
  if [ "$SZ" = "1709440" ] && cmp -s "/d/ffcmp/mui_p$i.bin" "$OUT/ffmpeg_mui.part$i"; then
    echo "  part$i：✓ 尺寸 1709440 + 逐字节一致"
  else
    echo "  part$i：✗ 尺寸 $SZ / 对比失败"
  fi
done
