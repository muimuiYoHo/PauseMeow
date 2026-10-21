# 暂停喵 · 本地检查（编译 + 单元测试 + 打包）
# 用法：双击根目录「检查.bat」，或执行
#   powershell -NoProfile -ExecutionPolicy Bypass -File 开发工具\检查.ps1
# 约定：cargo check 必须 0 警告（历史债已清零，新增警告视为回归）。

if (-not $env:CARGO_HOME -and (Test-Path 'D:\ProgramData\cargo')) {
    $env:CARGO_HOME = 'D:\ProgramData\cargo'
}
$根 = Join-Path $PSScriptRoot '..'
Push-Location $根
try {
    # ⚠️ PS 5.1：native 命令的 stderr（cargo 的进度行）会被 ErrorActionPreference=Stop
    #    当成终止错误 —— 所以统一用 cmd.exe 包装并合并输出，只在退出码上判成败。
    Write-Host '[1/3] cargo check --release（要求 0 警告）' -ForegroundColor Cyan
    $输出 = cmd /c "cargo check --release 2>&1"
    $码 = $LASTEXITCODE
    $输出 | Write-Host
    if ($码 -ne 0) { throw 'cargo check 失败' }
    if (($输出 | Out-String) -match 'warning:') { throw '出现编译警告：请先清零（本次改动引入了新警告）' }

    Write-Host '[2/3] cargo test --release（单元测试，不联网）' -ForegroundColor Cyan
    cmd /c "cargo test --release 2>&1"
    if ($LASTEXITCODE -ne 0) { throw 'cargo test 失败' }

    Write-Host '[3/3] cargo build --release' -ForegroundColor Cyan
    cmd /c "cargo build --release 2>&1"
    if ($LASTEXITCODE -ne 0) { throw 'cargo build 失败' }

    Write-Host '全部通过 OK' -ForegroundColor Green
} finally {
    Pop-Location
}