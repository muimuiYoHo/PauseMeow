# 服务端（暂停喵 · 开源）

暂停喵唯一需要服务端的组件：**信息采集上报接口**。
客户端「同意并上传」后，把「喵加密」的设备信息 POST 过来；云函数解密后写入
云开发 PostgreSQL。协议、表结构、喵解密实现见 [`云函数/collect/README.md`](云函数/collect/README.md)。

```text
服务端/
└── 云函数/
    └── collect/            # 腾讯云开发 HTTP 云函数（Node.js 20，无第三方依赖）
        ├── index.js        # 入口：表单解析 + 喵解密 + PostgREST 落库
        ├── package.json
        ├── scf_bootstrap   # 云函数启动脚本
        └── README.md       # 部署 / 表结构 / 排查细节（先读这个）
```

## 开源红线（密钥绝不入库）

- 本地部署配置 `cloudbaserc.json`（含服务端 API Key）与 `.tcbkey` 已在根 `.gitignore`，
  **不要提交**；代码里没有硬编码密钥
- API Key 只放云函数环境变量 `MUI_API_KEY`
- 环境 ID / 公网入口**不是密钥**：客户端默认上报地址里已经包含，可以公开
- 「喵加密」只是防明文直读，不是真加密 —— 别往采集内容里塞敏感信息

## 复现步骤

1. 在仓库根目录创建本地 `cloudbaserc.json`（字段参考 `云函数/collect/README.md` 的「部署」一节），
   填自己的 `envId`、`functionRoot: "./服务端/云函数"`，云函数环境变量里放 `MUI_API_KEY`
2. `tcb fn deploy collect --force`
3. 控制台给 HTTP 服务加路由 `/collect`（CLI 加不了系统域名路由）
4. 客户端自检：release 需 `ZT_DEV=1`，然后
   `pause-meow-cli.exe --collect-test you@example.com`

> 客户端始终可用 `ZT_COLLECT_URL` 指向自己的服务端，不修改默认值也能测。
