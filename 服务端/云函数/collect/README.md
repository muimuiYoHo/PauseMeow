# collect · 信息采集上报

> 本目录随客户端一起开源。密钥策略见 [`服务端/README.md`](../../README.md)：
> API Key 只放云函数环境变量 `MUI_API_KEY`，`cloudbaserc.json` / `.tcbkey` 不入库。

客户端「同意并上传」后，把**喵加密**的内容 POST 到这里；云函数解密，然后
**写进云开发的 PostgreSQL（走 HTTP 网关 / PostgREST）**。

```
客户端 --喵加密--> HTTP 网关 /collect --> 云函数 collect --解密--> PostgREST --> PG 表 collect
```

一条都不会丢：入库失败退云存储，再失败退云函数日志。

## 本项目使用的环境（供对照；开源复现请换成你自己的环境）

| 项 | 值 |
|---|---|
| 环境 ID | `mui-d7gax0z2m2cc26e1a`（上海，体验版，SQL 型 / PostgreSQL 17） |
| 函数 | `collect`（Nodejs20.19，HTTP 类型，20s 超时） |
| 公网入口 | `https://mui-d7gax0z2m2cc26e1a-1503326486.ap-shanghai.app.tcloudbase.com/collect` |
| 数据网关 | `https://mui-d7gax0z2m2cc26e1a.api.tcloudbasegateway.com/v1/rdb/rest` |

⚠️ 两个域名**不是一回事**：前者是「HTTP 访问服务」（打云函数），后者是
「PostgREST 数据网关」（直接读写 PG 表）。CLI 打印的 `…service.tcloudbase.com`
是过时的，别用。

## 表结构

```sql
CREATE TABLE IF NOT EXISTS collect (
  id         bigserial PRIMARY KEY,
  created_at timestamptz NOT NULL DEFAULT now(),
  version    text,   -- 客户端版本
  email      text,   -- 用户留的邮箱（可选）
  device     text,   -- 设备一行（CPU/核数/内存/GPU/显存/屏幕/系统/Build）
  raw        text,   -- 解密后的完整明文
  ip         text,
  ua         text
);
```

建表（CLI）：

```bash
tcb db execute --sql "CREATE TABLE IF NOT EXISTS collect (id bigserial PRIMARY KEY, created_at timestamptz NOT NULL DEFAULT now(), version text, email text, device text, raw text, ip text, ua text);"
```

## 认证：服务端 API Key

- 控制台 → **环境管理 → API Key 配置 → 创建 API Key**（用「服务端」那栏）
- 值是 JWT（约 900 字符），角色 `service_role`（绕过 RLS）
- 只放进**云函数环境变量** `MUI_API_KEY`，**绝不进客户端、不进仓库**
- `cloudbaserc.json`（含 key）已加 `.gitignore`

`service_role` 能绕过 RLS，但表的 GRANT 仍然要给——实测 `public.collect`
默认就允许，无需额外授权。

## 为什么不用 TCP 直连

共享集群**不提供内网/外网地址**（配置页写死「当前共享集群暂不提供相关能力，
可以升级至独享集群」），所以 `pg` 直连、云函数 VPC 那条路在体验版/共享集群上
走不通。PostgREST 走 HTTPS，不受这个限制。

## 部署

```bash
# 项目根目录（cloudbaserc.json 在这里；它有 envVariables，会把 key 带上去）
tcb fn deploy collect --force

# 验证
tcb fn detail collect | grep -E "Environment|Timeout|Runtime"
./target/release/pause-meow-cli.exe --collect-test you@example.com
# → ✓ 1228 字符 → … 回复：{"ok":true,"id":2,"via":"db"}
```

HTTP 路由（`/collect`）**只能在控制台加**：

> HTTP 网关 → 域名及路由 → 添加路由 → 路径 `/collect` → 关联资源「云函数」→ 实例 `collect`

`tcb routes add` 对系统域名会报 `system internal domain`，加不了。

## 喵解密（服务端实现，和 `src/collect/codec.rs` 一一对应）

```
四进制解码（喵=0 M=1 u=2 i=3，4 字符 = 1 字节，高位在前）
→ c ^ 0x5A
→ c ^ (密钥>>1)
→ rotate_right(3)
→ c - 密钥（wrapping）
密钥(i) = ((i * 2654435761 + 0x9E3779B9) >>> 0) >>> 13 & 0xFF
```

**注意**：这不是真加密，只是防止明文直接躺在包里/传输中；真正敏感的东西别往里塞。

## 查数据

REST（带 key）：

```bash
curl "https://mui-d7gax0z2m2cc26e1a.api.tcloudbasegateway.com/v1/rdb/rest/collect?select=id,created_at,version,email,device&order=id.desc&limit=20" \
  -H "apikey: $MUI_API_KEY" -H "Authorization: Bearer $MUI_API_KEY"
```

控制台：SQL 型数据库 → 数据编辑器 → 表 `collect`。

## 本地自测

```bash
cd 服务端/云函数/collect
node -e "const m=require('./index.js'); console.log(m.喵解密('喵M喵uMu喵MuMiuu'))"
```

客户端指到本机临时服务：

```bash
ZT_COLLECT_URL=http://127.0.0.1:8123/collect pause-meow-cli.exe --collect-test a@b.c
```
