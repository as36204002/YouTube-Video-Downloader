<#
.SYNOPSIS
    發佈「完全免安裝單檔版」YT 下載器（原生 Rust 執行檔，目標電腦免裝任何 runtime 或 WebView）。
.EXAMPLE
    .\publish.ps1
#>
[CmdletBinding()]
param(
    [string]$OutputDir = ""
)

$ErrorActionPreference = "Stop"

$repoRoot = Split-Path -Parent $MyInvocation.MyCommand.Path

if ([string]::IsNullOrWhiteSpace($OutputDir)) {
    $OutputDir = Join-Path $repoRoot "dist"
}

if (-not (Get-Command cargo -ErrorAction SilentlyContinue)) {
    throw "找不到 cargo，請先安裝 Rust 工具鏈：https://rustup.rs"
}

Push-Location $repoRoot
try {
    Write-Host "正在執行單元測試..." -ForegroundColor Cyan
    cargo test
    if ($LASTEXITCODE -ne 0) {
        throw "單元測試失敗，已中止發佈。"
    }

    Write-Host "正在編譯原生 Rust 免安裝單一執行檔 (Release)..." -ForegroundColor Cyan
    cargo build --release
    if ($LASTEXITCODE -ne 0) {
        throw "cargo build --release 失敗。"
    }

    New-Item -ItemType Directory -Force -Path $OutputDir | Out-Null
    $srcExe = Join-Path $repoRoot "target\release\YT-Downloader.exe"
    $dstExe = Join-Path $OutputDir "YT-Downloader.exe"
    Copy-Item -Force $srcExe $dstExe

    $sizeMb = [Math]::Round((Get-Item $dstExe).Length / 1MB, 1)
    Write-Host ""
    Write-Host "發佈完成：$dstExe ($sizeMb MB)" -ForegroundColor Green
    Write-Host "將此單一執行檔放到任何可寫入資料夾即可直接使用；bin/、settings.ini 與 Downloads/ 會自動建立在旁邊。"
}
finally {
    Pop-Location
}
