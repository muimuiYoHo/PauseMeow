#!/usr/bin/env bash
# B85：重对齐后的 mui 重新切片（8 片） + 上传 CloudBase + 云端验证
# 前置：dist/ffmpeg_mui.exe 已更新为重对齐版
set -u
SRC=/d/ProgramData/ffmpeg_mui/dist/ffmpeg_mui.exe
OUT=/d/ProgramData/ffmpeg_mui/dist/parts
mkdir -p "$OUT"

echo "=== ① 切片（8 × 1,709,440）+ 回拼校验 ==="
/d/ProgramData/py3.12.10/python.exe - <<'PYEOF'
import hashlib, os
src = r"D:/ProgramData/ffmpeg_mui/dist/ffmpeg_mui.exe"
out = r"D:/ProgramData/ffmpeg_mui/dist/parts"
data = open(src, "rb").read()
print("  源文件:", len(data), "字节")
assert len(data) == 13675520, f"源文件尺寸异常: {len(data)}（重对齐后若变化需同步改客户端常量）"
PS = 1709440
n = len(data) // PS
assert n == 8 and n * PS == len(data), "必须整除（8 × 1709440）"
for i in range(n):
    chunk = data[i*PS:(i+1)*PS]
    open(os.path.join(out, f"ffmpeg_mui.part{i:02d}"), "wb").write(chunk)
cat = b"".join(open(os.path.join(out, f"ffmpeg_mui.part{i:02d}"), "rb").read() for i in range(n))
got = hashlib.sha256(cat).hexdigest()
print("  回拼 SHA256:", got)
print("  回拼逐字节 == 源文件:", cat == data)
PYEOF

echo
echo "=== ② 上传（8 片 + 单文件直链）==="
export PATH="/c/Users/35845/.workbuddy/binaries/node/cli-connector-packages:$PATH"
tcb env use mui-d7gax0z2m2cc26e1a > /dev/null 2>&1 || true
for i in 00 01 02 03 04 05 06 07; do
  R=$(timeout 150 tcb hosting deploy "$OUT/ffmpeg_mui.part$i" "ffmpeg_mui/parts/ffmpeg_mui.part$i" 2>&1 | tail -1 | tr '\n' ' ')
  echo "  part$i → $R"
done
R=$(timeout 150 tcb hosting deploy "$SRC" "ffmpeg_mui/ffmpeg_mui.exe" 2>&1 | tail -1 | tr '\n' ' ')
echo "  ffmpeg_mui.exe → $R"

echo
echo "=== ③ 云端验证（拉回 part00/part07 + 全文件 SHA）==="
for i in 00 07; do
  curl -s --noproxy '*' --max-time 90 -o "/d/ffcmp/mui_np$i.bin" "https://mui-d7gax0z2m2cc26e1a-1503326486.tcloudbaseapp.com/ffmpeg_mui/parts/ffmpeg_mui.part$i"
  SZ=$(stat -c%s "/d/ffcmp/mui_np$i.bin" 2>/dev/null || echo 0)
  if [ "$SZ" = "1709440" ] && cmp -s "/d/ffcmp/mui_np$i.bin" "$OUT/ffmpeg_mui.part$i"; then
    echo "  part$i：✓ 尺寸 1709440 + 逐字节一致"
  else
    echo "  part$i：✗ 尺寸 $SZ / 对比失败"
  fi
done
curl -s --noproxy '*' --max-time 180 -o /d/ffcmp/mui_full.bin "https://mui-d7gax0z2m2cc26e1a-1503326486.tcloudbaseapp.com/ffmpeg_mui/ffmpeg_mui.exe"
echo "  全文件 sha256（云端拉回）: $(sha256sum /d/ffcmp/mui_full.bin | cut -d' ' -f1)"
echo "  全文件 sha256（本地）    : $(sha256sum "$SRC" | cut -d' ' -f1)"
