# PC 上可借用的 FFmpeg 清单（自备路线实测）

扫描时间：2026-10-09　范围：全盘（C: / D:），匹配 `ffmpeg*.exe` / `ffprobe*.exe` / `ffmpeg*.dll` / `avcodec*.dll`
原始输出：`ffmpeg-scan.txt`（53 条命中）

---

## 0. 结论

**这台机器上已经有 5 份可直接使用的 ffmpeg CLI ——其中 3 份是别的软件自带的**（游戏录制 SDK、原神工具、Wwise 解包工具）。
**而且 5 份都能驱动同一个 PoC，实测性能只差 0.54–0.72 ms/帧（对版本不敏感，2017 年的 3.4.1 也能跑）。**

→ **"ffmpeg 要求自备"这条路完全可行**，而且大多数游戏/工具用户机器上本来就有。

---

## 1. 可直接使用的 ffmpeg CLI（5 份）

| # | 来源软件 | 路径 | 版本 | 体积 | 形态 | 硬件能力 | PoC 实测 |
|---|---|---|---|---|---|---|---|
| 1 | **用户自备** | `D:\ツンデレ\工具\ffmpeg-7.1-essentials_build\bin\ffmpeg.exe` | **7.1** (Gyan essentials) | 83.6 MB | 静态 | cuda/qsv/dxva2/d3d11va/d3d12va + cuvid×10 + nvenc×3 | 0.560 ms/帧 |
| 2 | **GICutscenes**（原神过场动画工具） | `D:\ツンデレ\工具\Mihoyo_Tools\data\ffmpeg.exe` | **N-121420（8.x，2025-10）** | 0.53 MB exe + 196 MB DLL | **共享** | 最全（含 opencl/vulkan/amf） | 0.572 ms/帧 |
| 3 | **Wwise-Unpacker**（音频解包工具） | `D:\ツンデレ\工具\Wwise-Unpacker-1.0.3\Tools\ffmpeg.exe` | **3.4.1（2017）** | 35.9 MB | 静态 | d3d11va/dxva2/qsv + cuvid×9 + nvenc×5 | 0.723 ms/帧 |
| 4 | **暗区突围：无限**（腾讯 iCreate 录制 SDK） | `D:\Program Files\暗区突围：无限\WeGameApps\rail_apps\暗区突围无限(2001688)\UAGame\Plugins\MFPluginWrapper\Binaries\Win64\iCreate\iCreateSDK\recorder-release\ffmpeg.exe` | **e6a2447（6.x，2023）** | 31.7 MB | 静态 | cuda/dxva2/d3d11va + cuvid×10 + nvenc×3 | **0.542 ms/帧（最快）** |
| 5 | **imageio-ffmpeg**（pip 包） | `C:\Users\35845\AppData\Roaming\Python\Python312\site-packages\imageio_ffmpeg\binaries\ffmpeg-win-x86_64-v7.1.exe` | **7.1**（就是 Gyan essentials） | 83.6 MB | 静态 | 同 #1 | 0.564 ms/帧 |

> 第 4、5 条特别值得注意：
> - **#4 证明游戏里也能翻出 ffmpeg**——只要装了带录屏/回放功能的游戏，机器上大概率就有一份。
> - **#5 是"官方推荐路径"**：`pip install imageio-ffmpeg` 得到的正是一份完整的 Gyan essentials 7.1，
>   而且**上游工具的 `resolve_ffmpeg_path()` 兜底顺序里本来就包含 `imageio_ffmpeg`** ——
>   等于"让用户 pip 装一个包"就能自动被找到，无需任何额外配置。

### 全部 5 份都能驱动同一个 PoC（实测）

```
D:\...\ffmpeg-7.1-essentials_build  →  2400 帧 / 0.560 ms/帧 / 1787 帧/秒
D:\...\Mihoyo_Tools\data            →  2400 帧 / 0.572 ms/帧 / 1747 帧/秒
D:\...\Wwise-Unpacker\Tools         →  2400 帧 / 0.723 ms/帧 / 1384 帧/秒   ← 2017 年的 3.4.1
D:\...\暗区突围…\recorder-release    →  2400 帧 / 0.542 ms/帧 / 1844 帧/秒
C:\...\imageio_ffmpeg\binaries      →  2400 帧 / 0.564 ms/帧 / 1773 帧/秒
```

**跨 8 年、跨 5 个不同来源/构建，全部即插即用**，性能差异 < 35%。这条链路的兼容性比想象中好得多。

---

## 2. 那些"看着像但不是"的命中（45 条，不能当 CLI 用）

| 类型 | 代表 | 为什么不能用 |
|---|---|---|
| **Chromium/Electron 的 `ffmpeg.dll`** | Edge / EdgeWebView / OneDrive / Copilot / VS Code / workbuddy / QQNT / 微信 xwechat / PikPak / dsh / CC / MiMo / 百度网盘 / Steam / 星穹铁道工具 | 这是浏览器媒体栈的一个 DLL，**没有 CLI、没有 nvenc/nvdec、不暴露完整 API** |
| **`avcodec-*.dll` 单库** | Adobe Premiere（avcodec-59）、DiskGenius（avcodec-60/62）、暗区突围的 iCreate/Pandora（avcodec-57/59/60）、Steam（libavcodec-62） | 只是编解码库，缺 ffmpeg 主程序与格式/滤镜库 |
| **VLC 的插件** | `VideoLAN\VLC\plugins\codec\libavcodec_plugin.dll` | VLC 私有插件形态 |
| **PyAV 的库** | AzurLaneAutoScript / StarRailCopilot 里的 `av.libs\avcodec-59-*.dll` | Python 绑定用的共享库 |
| 小米工具 | `MI\AIService`、`XiaomiPCManager` 的 `avcodec.dll` | 单库 |

> 结论：**"全盘只有 5 份能用的 CLI，其中 45+ 个命中都是库"**——所以自动发现必须**认准 `ffmpeg.exe` 这个 CLI 形态**，
> 不能见到 `ffmpeg.dll` 就以为是。

---

## 3. 体积洞察：自带就选"静态单文件"

| 形态 | 实测体积 | 说明 |
|---|---:|---|
| **静态单 exe**（Gyan essentials / imageio-ffmpeg） | **83.6 MB** | 一个文件搞定 |
| 静态单 exe（游戏录制 SDK 里那份 6.x） | **31.7 MB** | 同为静态、功能足够，**更小** |
| 静态单 exe（Wwise 的 3.4.1） | 35.9 MB | 老了点但能用 |
| **共享版**（GICutscenes 那份 8.x） | **0.53 MB exe + 196 MB DLL = 196 MB** | ⚠️ **比静态版大 2.4 倍** |

→ **"用共享版省体积"是错的**（至少对单应用而言）。自带 ffmpeg 时，
**一个静态 exe 就是最省且最省心的形态**；真要小，只能走"精简自编译"（估 15–25 MB）或"让用户自备"（0 MB）。

---

## 4. 给应用的建议（自备 ffmpeg 的落地方式）

### 4.1 自动发现顺序（按命中率从高到低）

```
1. 用户显式配置的路径（设置页）
2. 程序同目录 / 打包解包目录
3. PATH
4. ★ 已知软件目录白名单（本次扫描得到的真实模板，命中率最高）
     %APPDATA%\Python\Python3xx\site-packages\imageio_ffmpeg\binaries\ffmpeg-win-x86_64-*.exe
     C:\Program Files\VideoLAN\...            （VLC 用户多半有）
     D:\...\iCreate\...\recorder-release\      （腾讯系游戏录屏）
     <游戏根目录>\**\ffmpeg.exe                （递归浅层搜索）
5. imageio_ffmpeg 包的 API（`imageio_ffmpeg.get_ffmpeg_exe()`）
6. 以上都没有 → 弹窗引导：一键下载 或 手动指定
```

### 4.2 "帮忙下载"的最小方案

| 方案 | 下载量 | 落盘 | 备注 |
|---|---:|---:|---|
| `pip install imageio-ffmpeg` | ~30 MB | 83.6 MB | 最省事，且**上游代码已支持自动发现** |
| 直接下 Gyan essentials 静态包 | ~50 MB（zip） | 83.6 MB | 官网 `gyan.dev/ffmpeg/builds`，只取 `ffmpeg.exe` 一个文件 |
| 自建精简 ffmpeg 托管 | 10–20 MB | 15–25 MB | 最省体积，需自建构建管线并自担分发 |

> 建议：**优先引导装 `imageio-ffmpeg`**（一行命令），同时保留"手动指定路径"入口——
> 本次扫描证明用户机器上的 3 份"别人家的 ffmpeg"都能直接用。

### 4.3 兼容下限

实测 **FFmpeg 3.4.1（2017）也能完整跑通** 采样/缩放/灰度管道。
但建议声明 **≥ 4.0**（`-hwaccel`/`scale_cuda`/`concat` 等较新用法更稳定），并对 `-hwaccel cuda` 做**失败回退**：
本次实测发现 `scale_cuda=W:H,hwdownload,format=gray` 在部分构建上会报
`Invalid output format gray for hwframe download`，需改用 `hwdownload,format=nv12` + `-pix_fmt gray`。

---

## 附录：扫描命中分类（53 条）

**可用 CLI（5）** → 见 §1 表格

**库 / 非 CLI（48）**

```
C:\Program Files\Microsoft OneDrive\...\avcodec-62.dll
C:\Program Files\VideoLAN\VLC\plugins\codec\libavcodec_plugin.dll
C:\Program Files\MI\AIService\...\avcodec.dll
C:\Program Files\MI\XiaomiPCManager\...\avcodec.dll   (含 Search\avcodec.dll)
C:\Program Files (x86)\Microsoft\{Copilot,Edge,EdgeCore,EdgeWebView}\...\ffmpeg.dll
C:\Windows\System32\Microsoft-Edge-WebView\ffmpeg.dll
C:\Windows\WinSxS\amd64_microsoft-edge-webview_...\ffmpeg.dll   (2 份)
C:\Users\...\Roaming\Tencent\xwechat\XPlugin\...\{RadiumWMPF,XPlayer}\ffmpeg.dll
C:\Users\...\Roaming\Tencent\xwechat\XPlugin\...\WeChatPlayer\plugins\codec\libavcodec_plugin.dll
D:\Program Files\Adobe\Adobe Premiere Pro 2026\avcodec-59.dll
D:\Program Files\BaiduNetdisk\module\BrowserEngine\ffmpeg.dll
D:\Program Files\CC\Claude Code Haha\ffmpeg.dll
D:\Program Files\dsh\ffmpeg.dll
D:\Program Files\Microsoft VS Code\...\ffmpeg.dll
D:\Program Files\MiMo\Xiaomi MiMo\ffmpeg.dll
D:\Program Files\PikPak\ffmpeg.dll
D:\Program Files\Tencent\QQNT\versions\...\ffmpeg.dll   (+ resources\app\avcodec-58.dll, wmpfsdk\runtime\ffmpeg.dll)
D:\Program Files\workbuddy\ffmpeg.dll
D:\Program Files\暗区突围：无限\...\iCreate\...\cut\avcodec-60.dll
D:\Program Files\暗区突围：无限\...\iCreate\...\icreate-ca\ffmpeg.dll
D:\Program Files\暗区突围：无限\...\iCreate\...\recorder-release\avcodec-59.dll
D:\Program Files\暗区突围：无限\...\Pandora\PixUI\...\avcodec-57.dll
D:\Program Files (x86)\Steam\libavcodec-62.dll
D:\ツンデレ\工具\AzurLaneAutoScript\toolkit\Lib\site-packages\av.libs\avcodec-59-*.dll
D:\ツンデレ\工具\AzurLaneAutoScript\toolkit\WebApp\ffmpeg.dll
D:\ツンデレ\工具\DiskGenius\avcodec-60.dll / avcodec-62.dll
D:\ツンデレ\工具\StarRailCopilot\ffmpeg.dll
D:\ツンデレ\工具\StarRailCopilot\toolkit\Lib\site-packages\av.libs\avcodec-59-*.dll
D:\待击破\妹妹母亲~母性萝莉\ffmpeg.dll
D:\待击破\平板家族过家家\ffmpeg.dll
```

---

## 5. 【实测】为什么 `ffmpeg.dll` 不行？——不是"不行"，是"只够播放，不够干活"

用 `pefile` 解析导出表 + 尝试执行，逐个验证：

| 文件 | 体积 | 导出符号数 | 能直接执行？ |
|---|---:|---:|---|
| Edge 的 `ffmpeg.dll` | 3.0 MB | **53** | ❌ 报错退出 |
| VS Code 的 `ffmpeg.dll` | 2.7 MB | **53** | ❌ |
| QQ NT 的 `ffmpeg.dll` | 3.0 MB | **51** | ❌ |
| 微信 XPlayer 的 `ffmpeg.dll` | 5.4 MB | **68** | ❌ |
| Adobe 的 `avcodec-59.dll`（对照） | 3.1 MB | **166** | ❌ |

### 5.1 关键函数对照（实测有无）

| 函数 | 作用 | Edge | 微信 | Adobe avcodec-59 |
|---|---|---|---|---|
| `avformat_open_input` / `av_read_frame` | 打开文件、读包 | ✅ | ✅ | ❌（需配 avformat） |
| `avcodec_find_decoder` / `avcodec_open2` | 找解码器、开解码器 | ✅ | ✅ | ✅ |
| `avcodec_send_packet` / `avcodec_receive_frame` | 解码一帧 | ✅ | ✅ | ✅ |
| **`sws_getContext` / `sws_scale`** | **缩放 + 像素格式转换** | ❌ | ❌ | ❌ |
| **`avcodec_find_encoder`** | **编码** | ❌ | ✅ | ✅ |
| **`avformat_alloc_output_context2` / `av_write_frame`** | **封装写出** | ❌ | ✅ | ❌ |
| `avfilter_graph_alloc` | 滤镜（含 `scale`/`concat`） | ❌ | ❌ | ❌ |

能力字符串扫描：Edge / 微信 的 `ffmpeg.dll` 里 **`nvenc` = 0、`cuvid` = 0、`libx264` = 0、`scale_cuda` = 0**，
即**没有任何硬件编解码**；`libavfilter`/`avfilter` 也是 0。

### 5.2 结论：五行"不行"

1. **它不是程序**：DLL 没有入口点、没有 `main()`，`-version` 都跑不了。必须由宿主进程加载并调用导出函数。
2. **只放出了"播放一帧"需要的那 53 个符号**：DLL 内部其实是把 ffmpeg 各库**静态链**进来的
   （依赖表里只有 `KERNEL32.dll` 就是证据），但**编解码实现被大幅裁剪**，而且**连
   `avcodec_version` / `avutil_version` / `avformat_version` 这类版本查询函数都没导出**。
   它恰好只保留"浏览器播一帧"所需的那条最小路径 —— 内部到底装了什么，见 §6。
3. **缺的偏偏都是干活要用的**：
   - **`swscale` 缺失** → 连"解成 400×225 灰度"都没有现成函数（只能自己写缩放/灰度）；
   - **编码器 + 封装器缺失** → **导出/剪辑彻底做不到**（`-c copy` 拼接、NVENC、写 mp4 全靠这些）；
   - **`avfilter` 缺失** → 没有 `concat`/`scale` 滤镜；
   - **无 `nvenc`/`cuvid`** → 没有硬件加速。
4. **没有 CLI**：`-i / -vf / -f rawvideo / pipe:1 / -c copy` 这套接口是编译进 `ffmpeg.exe` 的，
   DLL 里不存在"命令行参数"这种东西。
5. **不能靠"拼库"变出 exe**：`ffmpeg.exe` 是**编译期**把 avcodec/avformat/avutil/swscale/avfilter…
   静态链接好、再套一个 main() 的程序；运行期没有"把 DLL 拼成 exe"这回事。
   （这就是为什么 Adobe 那套**完整**的 avcodec+avformat+avutil 也没用——它同样不是程序，
   而且实测里面只注册了 2 个解码器：mjpeg、qtrle。）

> 一句话：**`ffmpeg.dll` 是"浏览器播放器的一个零件"，`ffmpeg.exe` 是"一把完整的瑞士军刀"。**
> 工具要的是后者。自动发现时必须**只认 `ffmpeg.exe`**（还要它能 `-version` 跑通）。

---

## 6. 【实测】那它们是怎么播放视频的？

答案：**播放是一条"单向消费"的最小链路，ffmpeg 只占其中两环，而且它连 CLI 都不需要。**

### 6.1 解剖 Edge 的 `ffmpeg.dll`（2.97 MB）

| 指标 | 实测值 |
|---|---|
| 导入表 | **只有 `KERNEL32.dll`** → 各库静态链进来，单文件 |
| 导出符号 | **53 个** |
| 版本查询函数 | `avutil_version` / `avcodec_version` / `avformat_version` **全部未导出** |
| 内部注册的解码**描述符** | **541 个**（视频 279 / 音频 223 / 字幕 27） |
| 其中**真正有解码器实现**的 | **15 个** ← 用 `avcodec_find_decoder(id)` 逐个验证 |
| `swscale` / `avfilter` / 编码器 / 封装器 | 符号与字符串 **全 0 处** |
| `nvenc` / `cuvid` / `nvdec` / `scale_cuda` | **全 0 处** |

那 15 个有实现的解码器：

```
视频：h264                      ← 唯一一个
音频：aac, flac, mp3, opus, vorbis,
      pcm_alaw, pcm_f32le, pcm_mulaw, pcm_s16be, pcm_s16le,
      pcm_s24be, pcm_s24le, pcm_s32le, pcm_u8
字幕：（0 个）
```

> **描述符 ≠ 实现**：541 个描述符只是一张静态元数据表（用来识别容器里的流是什么），
> 真正编译进机器码的只有 15 个。这精确对上了 Chromium 的构建参数
> （`--disable-everything --enable-decoder=h264,aac,mp3,...`）。

### 6.2 那 VP9 / AV1 / HEVC 靠谁？——不在 ffmpeg 里

扫 `msedge.dll`（333.7 MB）找到全部答案：

| 能力 | 实测字符串 | 归属 |
|---|---|---|
| AV1 软解 | `dav1d` ×13、`av1_decode`、`aom_` ×5 | **dav1d / libaom**（独立库） |
| VP8 / VP9 软解 | `libvpx` ×6、`vp9_decode` ×3、`vp8_decode` | **libvpx**（独立库） |
| H.264 软解 | `ff_h264` 未命中 → 由 `ffmpeg.dll` 提供 | ffmpeg |
| **硬解** | `D3D11VideoDecoder` ×8、`ID3D11VideoDevice`、`CreateVideoDecoder`、`dxva2.dll`、`VideoDecoderService` | **系统 D3D11 Video / DXVA2** |
| 硬解（HEVC 等） | `IMFTransform`、`MFCreate`、`MediaFoundation`、`MFT_` ×7 | **系统 Media Foundation MFT** |
| 多进程解码 | `MojoVideoDecoder` | Chromium（GPU 进程解码，Mojo IPC 交帧） |
| 渲染 | `ANGLE`、`glTexImage2D` + 目录里的 `libEGL.dll`/`libGLESv2.dll`/`d3dcompiler_47.dll` | **ANGLE → D3D11**（微信 XPlayer 那份目录同样带齐这四件） |

**硬解完全不经 ffmpeg** —— 这就是为什么一个 `nvenc`/`cuvid` 都没有的 ffmpeg.dll，
浏览器照样能硬解 4K 视频。

### 6.3 完整播放链路（五环）

| # | 环节 | 谁干 | 在哪 |
|---|---|---|---|
| ① | 数据来源 | `avio_alloc_context` 自定义 IO 回调（**网络/Blob，不是文件路径**） | `ffmpeg.dll` |
| ② | 解封装 | `avformat_open_input` / `av_read_frame` / `av_seek_frame` | ✅ `ffmpeg.dll` |
| ③ | 解码 | 硬解 → 系统 D3D11 Video / MF MFT；软解 → h264=ffmpeg、vp9=libvpx、av1=dav1d | 系统 + 多库 |
| ④ | **YUV→RGB + 缩放** | **GPU shader**（ANGLE / D3D11），不是 swscale | ❌ 不是 ffmpeg |
| ⑤ | 呈现 | 纹理上屏；音频走 WASAPI，重采样用 Chromium 自带 SincResampler | ❌ 不是 ffmpeg |

### 6.4 四个"不需要"解释了全部

| 浏览器不需要 | 为什么 |
|---|---|
| `swscale` | YUV→RGB 和缩放在 GPU shader 里做，更快且零成本 |
| `swresample` | 音频输出设备普遍 48 kHz，Chromium 自带 `SincResampler` |
| 编码器 / 封装器 | **它不写文件**（`MediaRecorder`/WebCodecs 走另一条独立路径） |
| `avfilter` | 滤镜/合成在 GPU 合成管线里完成 |
| CLI | 它自己是 C++ 程序，直接调 C API；命令行参数这个概念根本不存在 |

### 6.5 与「剪暂停」的需求正好正交

| 「剪暂停」必须做 | 播放器 | DLL 里有没有 |
|---|---|---|
| 缩放到 400×225 + 转灰度 | ❌ 不做（shader 里顺手转） | **swscale 0** |
| 精确逐帧 / 关键帧定位 | 只需粗略 seek | 有 seek，但粒度不够剪辑 |
| 编码成片（H.264 / NVENC） | ❌ 不写文件 | **encoder 0** |
| 封装 mp4 / concat 拼接 | ❌ | **muxer/avfilter 0** |
| 命令行参数遥控 | ❌ 不需要 | **0** |
| 管道喂 rawvideo 给外部程序 | ❌ | 只有 `avio_alloc_context`，不是 stdout 管道 |

### 6.6 结论

- **播放 = 消费已有画面**：拿到的就是"要显示的帧"，只需要 解容器 + 解码，剩下的交给 GPU 和系统。
- **剪辑 = 生产新文件**：要缩放、要转灰度、要精确切、要编码、要封装 —— 全是被省略掉的那部分。
- 所以 **53 个符号够播放，但干活必须那 83 MB 的完整 CLI**。反过来，如果你的程序本身就是
  C++（像浏览器那样），也完全可以只链 C API 自己搭一条链路 —— 只是那等于重写 Chromium 的 media 层，
  而且要自己解决编码与封装，性价比远不如直接带一个 `ffmpeg.exe`。

> 相关交叉印证：PR 的 `avcodec-59.dll` 也是"完整 C API 但只注册 2 个解码器（mjpeg/qtrle）"——
> Adobe 同样是把 demux 交给 FFmpeg、把解码交给自己的 `Importer*.prm`。
> 见 `PR组件复用可行性评估.md`。

