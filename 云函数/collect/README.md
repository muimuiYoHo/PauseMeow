# collect · 信息采集上报

客户端「同意并上传」后，把**喵加密**的内容 POST 到这里，服务端解密后写进云开发数据库。

## 部署（腾讯云开发）

1. 云开发控制台 → **云函数** → 新建，名字填 `collect`
2. 运行环境：**Node.js 16**（`wx-server-sdk` 2.6.x 支持）
3. 把本目录的 `index.js` + `package.json` 上传（或在线编辑粘贴）
4. 依赖：控制台里点「安装依赖」即可（只有 `wx-server-sdk`）
5. **开启 HTTP 触发**：云函数 → 触发管理 → 添加 HTTP 触发路径（比如 `/collect`）
6. 拿到完整地址，形如：
   ```
   https://<环境ID>.service.tcloudbase.com/collect
   ```
7. 两种接法（任选）：
   - 改 `src/collect.rs` 里 `上报地址()` 的默认值
   - 或启动前设环境变量 `ZT_COLLECT_URL=<那个地址>`（测试用）

## 数据库

新建集合 **`collect`**，权限「仅创建者可读写」或「所有用户不可读写」都行（云函数用管理员身份写）。

一条记录长这样：

```json
{
  "时间": "2026-10-20T13:40:00.000Z",
  "版本": "0.2.2",
  "明文": "版本=0.2.2\n时间=2026-10-20 21:40:00\n邮箱=...\n设备=i9-14900HX · 32 核 ...",
  "来源": "1.2.3.4",
  "ua": "ZantingMiao/0.2.2"
}
```

## 喵解密（服务端实现，和 `src/collect.rs` 一一对应）

```
四进制解码（喵=0 M=1 u=2 i=3，4 字符 = 1 字节，高位在前）
→ c ^ 0x5A
→ c ^ (密钥>>1)
→ rotate_right(3)
→ c - 密钥（wrapping）
密钥(i) = ((i * 2654435761 + 0x9E3779B9) >>> 0) >>> 13 & 0xFF
```

**注意**：这不是真加密，只是防止明文直接躺在包里/传输中；真正敏感的东西别往里塞。

## 本地自测

```bash
cd 云函数/collect
npm i wx-server-sdk --no-save   # 只为本地跑通
node -e "const m=require('./index.js'); console.log(m.喵解密('喵M喵uMu喵MuMiuu'))"
```

客户端侧可以先用本机的临时 HTTP 服务收包验证：

```bash
ZT_COLLECT_URL=http://127.0.0.1:8123/collect zanting-miao.exe
```
