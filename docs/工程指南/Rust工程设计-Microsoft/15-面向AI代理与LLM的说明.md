<!-- Copyright (c) Microsoft Corporation. Licensed under the MIT license. -->

# 面向智能代理与 LLM 的说明

> 本节译自 Microsoft《Pragmatic Rust Guidelines》之 Agents & LLMs。

这些指南虽是精心手工编写的，但编写时就考虑到了供 LLM 使用。我们提供精简版本，供你在编写或审查代码时引入到智能代理（agent）会话中。

## 可用资源

| 名称 | 大小 | 说明 |
|------|------|-------------|
| [all](https://microsoft.github.io/rust-guidelines/agents/all.txt) [📋](#) | ~133 kb，约 34k tokens | 整本《务实 Rust 指南》合并在一个文件中。 |

<script>
// Makes the paste buttons works
document.addEventListener('DOMContentLoaded', function() {
    document.querySelectorAll('a[href="#"]').forEach(function(copyIcon) {
        copyIcon.onclick = function(e) {
            e.preventDefault();
            const link = this.parentElement.querySelector('a[href*="microsoft.github.com"]');
            if (link) {
                navigator.clipboard.writeText(link.href);
            }
        };
    });
});
</script>
