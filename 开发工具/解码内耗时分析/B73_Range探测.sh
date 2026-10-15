#!/usr/bin/env bash
# B73：探测云端（CloudBase 静态托管）对 Range 断点续传的支持
# 用途：决定「下载中断恢复」的实现方式（Range 续传 or 片级续传）
set -u
U="https://mui-d7gax0z2m2cc26e1a-1503326486.tcloudbaseapp.com/ffmpeg_mui/ffmpeg_mui.exe"
O=/d/ffcmp
mkdir -p "$O"

echo "=== ① 完整 GET 头（看 Accept-Ranges / Content-Length）==="
curl -sI --max-time 30 "$U" | tr -d '\r' | grep -iE "HTTP/|content-length|accept-ranges|etag|last-modified" 

echo
echo "=== ② Range: bytes=0-99（期望 206 + 100 字节）==="
curl -s --max-time 30 -H "Range: bytes=0-99" -o "$O/rt1.bin" -w "  状态=%{http_code} 大小=%{size_download} 范围=%{range_info}\n" "$U" 2>/dev/null || echo "  （curl 不支持 range_info，用 -D 看头）"
curl -s --max-time 30 -H "Range: bytes=0-99" -o "$O/rt1.bin" -D "$O/rt1.head" "$U"
tr -d '\r' < "$O/rt1.head" | grep -iE "HTTP/|content-range|content-length"
echo "  实际下载字节: $(stat -c%s "$O/rt1.bin" 2>/dev/null)"

echo
echo "=== ③ Range: bytes=1000-1999（中段）==="
curl -s --max-time 30 -H "Range: bytes=1000-1999" -o "$O/rt2.bin" -D "$O/rt2.head" "$U"
tr -d '\r' < "$O/rt2.head" | grep -iE "HTTP/|content-range|content-length"
echo "  实际下载字节: $(stat -c%s "$O/rt2.bin" 2>/dev/null)"

echo
echo "=== ④ Range: bytes=13675420-（尾部 100 字节）==="
curl -s --max-time 30 -H "Range: bytes=13675420-" -o "$O/rt3.bin" -D "$O/rt3.head" "$U"
tr -d '\r' < "$O/rt3.head" | grep -iE "HTTP/|content-range|content-length"
echo "  实际下载字节: $(stat -c%s "$O/rt3.bin" 2>/dev/null)"

echo
echo "=== ⑤ 分段拼接一致性（0-99 + 1000-1999 vs 完整文件）==="
curl -s --max-time 60 -o "$O/rt_full.bin" "$U"
echo "  完整文件: $(stat -c%s "$O/rt_full.bin") 字节"
# 用 python 校验两段与完整文件对应区域一致
/d/ProgramData/py3.12.10/python.exe - "$O" <<'PYEOF'
import sys
O = sys.argv[1]
full = open(O + "/rt_full.bin", "rb").read()
a = open(O + "/rt1.bin", "rb").read()
b = open(O + "/rt2.bin", "rb").read()
print("  seg1 == full[0:100]      :", a == full[0:100] if len(a)==100 else f"seg1 大小 {len(a)}（非 100，可能不支持）")
print("  seg2 == full[1000:2000]  :", b == full[1000:2000] if len(b)==1000 else f"seg2 大小 {len(b)}（非 1000，可能不支持）")
import hashlib
print("  完整文件 SHA256:", hashlib.sha256(full).hexdigest())
PYEOF
rm -f "$O"/rt*.bin "$O"/rt*.head "$O/rt_full.bin"
