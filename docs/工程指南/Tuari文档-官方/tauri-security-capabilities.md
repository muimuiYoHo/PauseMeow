<!-- Capabilities / 能力 -->
<!-- 来源: https://v2.tauri.app/security/capabilities/ -->
<!-- 官方中文站尚未提供此页译文，本文件为补充译文。 -->

# Capabilities（能力）

Tauri 为应用和插件开发者提供了一套 capabilities 系统，用来细粒度地启用和约束系统 WebView 中运行的应用前端所能触及的核心能力范围。

Capabilities 定义了哪些窗口或 webview 被授予或拒绝哪些权限。

一个 capability 可以作用于多个窗口和 webview，同一个窗口或 webview 也可以被多个 capability 引用。

Capability 文件以 JSON 或 TOML 形式放在 `src-tauri/capabilities` 目录下。

推荐做法是每个 capability 用单独的文件定义，在 `tauri.conf.json` 里只通过标识符引用；不过也可以直接在 `capabilities` 字段中内联定义。

`capabilities` 目录下的所有 capability 默认自动启用。一旦在 `tauri.conf.json` 中显式启用了 capability，应用构建时就只使用这些。

完整的配置方案参考请见参考章节。

下面的 JSON 示例定义了一个 capability，允许主窗口使用核心插件的默认功能以及 `window.setTitle` API。

```
{
  "$schema": "../gen/schemas/desktop-schema.json",
  "identifier": "main-capability",
  "description": "Capability for the main window",
  "windows": ["main"],
  "permissions": [
    "core:path:default",
    "core:event:default",
    "core:window:default",
    "core:app:default",
    "core:resources:default",
    "core:menu:default",
    "core:tray:default",
    "core:window:allow-set-title"
  ]
}
```

以下片段属于 Tauri 配置文件。

这大概是最常见的配置方式：把各个 capability 内联，而权限只通过标识符引用。

这种方式要求在 `capabilities` 目录中存在定义良好的 capability 文件。

```
{
  "app": {
    "security": {
      "capabilities": ["my-capability", "main-capability"]
    }
  }
}
```

内联的 capability 可以与预定义的 capability 混用。

```
{
  "app": {
    "security": {
      "capabilities": [
        {
          "identifier": "my-capability",
          "description": "My application capability used for all windows",
          "windows": ["*"],
          "permissions": ["fs:default", "allow-home-read-extended"]
        },
        "my-second-capability"
      ]
    }
  }
}
```

默认情况下，你在应用中注册的所有命令（通过 `tauri::Builder::invoke_handler` 函数注册）都允许被应用的所有窗口和 webview 使用。若要改变这一点，可以考虑使用 `AppManifest::commands`。

```
fn main() {
    tauri_build::try_build(
        tauri_build::Attributes::new()
            .app_manifest(tauri_build::AppManifest::new().commands(&["your_command"])),
    )
    .unwrap();
}
```

## 目标平台

Capability 可以通过 `platforms` 数组做成平台专属。默认情况下 capability 应用于所有目标，但你也可以只选择 `linux`、`macOS`、`windows`、`iOS` 和 `android` 中的一部分。

例如下面这个面向桌面操作系统的 capability，注意它启用的权限来自仅在桌面端可用的插件：

```
{
  "$schema": "../gen/schemas/desktop-schema.json",
  "identifier": "desktop-capability",
  "windows": ["main"],
  "platforms": ["linux", "macOS", "windows"],
  "permissions": ["global-shortcut:allow-register"]
}
```

再看一个面向移动端的 capability，注意它启用的权限来自仅在移动端可用的插件：

```
{
  "$schema": "../gen/schemas/mobile-schema.json",
  "identifier": "mobile-capability",
  "windows": ["main"],
  "platforms": ["iOS", "android"],
  "permissions": [
    "nfc:allow-scan",
    "biometric:allow-authenticate",
    "barcode-scanner:allow-scan"
  ]
}
```

## 远程 API 访问

默认情况下，API 只对 Tauri 应用自带的打包代码开放。若要允许远程来源访问某些 Tauri 命令，可以在 capability 配置文件中声明。

下面这个例子允许从 `tauri.app` 的所有子域名扫描 NFC 标签并使用条码扫描器。

```
{
  "$schema": "../gen/schemas/remote-schema.json",
  "identifier": "remote-tag-capability",
  "windows": ["main"],
  "remote": {
    "urls": ["https://*.tauri.app"]
  },
  "platforms": ["iOS", "android"],
  "permissions": ["nfc:allow-scan", "barcode-scanner:allow-scan"]
}
```

## 安全边界

它能防住什么？

取决于权限与 capability 的配置，它能够：

- 把前端被攻破的影响降到最低
- 防止或减少本地系统接口与数据被（意外）暴露
- 防止或减少从前端向后端／系统提权的可能

它防不住什么？

- 恶意或不安全的 Rust 代码
- 过于宽松的 scope 与配置
- 命令实现中错误的 scope 检查
- Rust 代码中蓄意的绕过
- 基本上凡是写在应用 Rust 核心里的东西
- 系统 WebView 中的 0-day 或未修补的 1-day 漏洞
- 供应链攻击，或以其他方式被攻陷的开发者机器

## Schema 文件

Tauri 通过 `tauri-build` 生成包含你应用全部可用权限的 JSON schema，从而在 IDE 中获得自动补全。要使用 schema，把配置文件中 `.json` 或 `.toml` 的 `$schema` 属性设为 `gen/schemas` 目录下某个平台专属 schema。通常你会设为 `../gen/schemas/desktop-schema.json` 或 `../gen/schemas/mobile-schema.json`，也可以为特定目标平台定义 capability。

## 配置文件

一个示例 Tauri 应用目录结构的简化示意：

```
tauri-app
├── index.html
├── package.json
├── src/
├── src-tauri/
│   ├── Cargo.toml
│   ├── capabilities/
│   │  └── <identifier>.json/toml
│   ├── src/
│   ├── tauri.conf.json
```

一切都可以内联进 `tauri.conf.json`，但哪怕稍微复杂一点的配置都会让这个文件膨胀；而这种拆分做法的目标是：尽可能把权限抽象出去，并且保持易于理解。

## 核心权限

所有核心权限的清单可以在「Core Permissions」页面找到。
