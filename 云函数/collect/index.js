// 暂停喵 · 信息采集上报（云函数 HTTP 触发）
//
// 部署：腾讯云开发 → 云函数 → 新建 `collect` → 上传本目录 → 开启 HTTP 触发
//      → 把「触发路径」填进客户端的 `ZT_COLLECT_URL`（或改 collect.rs 的默认值）
//
// 入参（application/x-www-form-urlencoded）：
//    blob = 喵加密后的字符串（必填）
//    v    = 客户端版本（可选）
//
// 出参：{ ok: true, id: "..." }

// 本地自测（没有 wx-server-sdk）时也不炸，只是不能写库
let db = null;
try {
  const cloud = require('wx-server-sdk');
  cloud.init({ env: cloud.DYNAMIC_CURRENT_ENV });
  db = cloud.database();
} catch (e) {
  console.warn('[collect] 本地模式：没有 wx-server-sdk，跳过写库');
}

// ══════════════ 喵解密（与 Rust 端 collect.rs 一一对应）══════════════
//
// Rust 侧加密：每字节 `+密钥 → rotate_left(3) → ^(密钥>>1) → ^0x5A`，再四进制编码。
// 这里反着来：四进制解码 → `^(0x5A) → ^(密钥>>1) → rotate_right(3) → -密钥`。

const 喵表 = { '喵': 0, 'M': 1, 'u': 2, 'i': 3 };

function 喵字解码(s) {
  const v = Array.from(s).map((c) => 喵表[c] ?? 0);
  const 出 = [];
  for (let i = 0; i + 3 < v.length; i += 4) {
    出.push(((v[i] << 6) | (v[i + 1] << 4) | (v[i + 2] << 2) | v[i + 3]) & 0xff);
  }
  return Buffer.from(出);
}

function 密钥字节(i) {
  // 与 Rust 的 wrapping_mul / wrapping_add 对齐：Math.imul 做 32 位乘法，>>> 0 转无符号
  const x = (Math.imul(i, 2654435761) + 0x9e3779b9) >>> 0;
  return (x >>> 13) & 0xff;
}

function 喵解密(s) {
  const 密 = 喵字解码(s);
  const 出 = Buffer.alloc(密.length);
  for (let i = 0; i < 密.length; i++) {
    const k = 密钥字节(i);
    let c = 密[i] ^ 0x5a ^ (k >> 1);
    c = ((c >>> 3) | (c << 5)) & 0xff; // rotate_right(3)
    出[i] = (c - k) & 0xff; // wrapping_sub
  }
  return 出.toString('utf8');
}

// ══════════════ 入口 ══════════════

async function handle(event, context) {
  // HTTP 触发时参数在 event.body（字符串）里；直接在云开发控制台测试时用 event.blob
  let blob = event.blob;
  let v = event.v || '';
  if (!blob && typeof event.body === 'string') {
    const q = new URLSearchParams(event.body);
    blob = q.get('blob');
    v = q.get('v') || v;
  }
  if (!blob) {
    return { ok: false, err: '缺少 blob' };
  }

  let 明文;
  try {
    明文 = 喵解密(blob);
  } catch (e) {
    return { ok: false, err: '喵解密失败' };
  }

  // 简单限长，防止有人灌垃圾
  if (明文.length > 8 * 1024) {
    return { ok: false, err: '内容过大' };
  }

  const 记录 = {
    时间: new Date(),
    版本: v,
    明文,
    来源: (context && context.CLIENTIP) || '',
    ua: (event.headers && (event.headers['user-agent'] || event.headers['User-Agent'])) || '',
  };

  if (!db) {
    // 本地自测：把解密结果打出来就算了
    console.log('[collect] 本地模式收到：', 明文);
    return { ok: true, id: 'local' };
  }
  // 集合可能还没建：第一次写失败就**自动建一次**再重试（省得手点控制台）
  try {
    const r = await db.collection('collect').add({ data: 记录 });
    return { ok: true, id: r._id };
  } catch (e) {
    const 文 = String((e && e.message) || e);
    if (文.includes('not found') || 文.includes('-501001') || 文.includes('RESOURCE_NOT_FOUND')) {
      try {
        await db.createCollection('collect');
      } catch (_) {
        /* 已存在 / 没权限建，都继续往下试 */
      }
      try {
        const r = await db.collection('collect').add({ data: 记录 });
        return { ok: true, id: r._id };
      } catch (e2) {
        return { ok: false, err: '自动建集合后仍失败: ' + ((e2 && e2.message) || e2) };
      }
    }
    // 数据库挂了也别让客户端重试风暴：照实返回
    return { ok: false, err: '写库失败: ' + 文 };
  }
};

// ══════════════ 两种运行模式 ══════════════
//
// 1. **云函数（event 模式）**：用 `exports.main`
// 2. **Web 函数（scf_bootstrap 启动）**：自己起 HTTP server 监听 PORT

exports.main = handle;

if (process.env.PORT || process.env.SCF_FUNCTIONNAME) {
  const http = require('http');
  const 端口 = Number(process.env.PORT) || 9000;
  http
    .createServer((req, res) => {
      if (req.method !== 'POST') {
        res.writeHead(405, { 'Content-Type': 'application/json' });
        return res.end(JSON.stringify({ ok: false, err: '只接受 POST' }));
      }
      let 体 = '';
      req.on('data', (c) => (体 += c));
      req.on('end', async () => {
        let r;
        try {
          const q = new URLSearchParams(体);
          r = await handle(
            { blob: q.get('blob'), v: q.get('v'), headers: req.headers },
            { CLIENTIP: (req.headers['x-forwarded-for'] || '').split(',')[0] }
          );
        } catch (e) {
          r = { ok: false, err: String(e && e.message ? e.message : e) };
        }
        res.writeHead(200, { 'Content-Type': 'application/json; charset=utf-8' });
        res.end(JSON.stringify(r));
      });
    })
    .listen(端口, () => console.log('[collect] web 模式监听', 端口));
}

// 供本地自测：node -e "const m=require('./index.js'); console.log(m.喵解密('...'))"
exports.喵解密 = 喵解密;
exports.喵字解码 = 喵字解码;
