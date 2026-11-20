<#
.SYNOPSIS
    發佈「完全免安裝單檔版」YT 下載器（內含 .NET 8 執行階段，目標電腦免裝任何 runtime）。
.EXAMPLE
    .\publish.ps1
#>
[CmdletBinding()]
param(
    [string]$Runtime = "win-x64",
    [string]$OutputDir = ""
)

$ErrorActionPreference = "Stop"

$repoRoot = Split-Path -Parent $MyInvocation.MyCommand.Path
$projectPath = Join-Path $repoRoot "src\YtDownloader\YtDownloader.csproj"

if ([string]::IsNullOrWhiteSpace($OutputDir)) {
    $OutputDir = Join-Path $repoRoot "dist"
}

Write-Host "正在執行單元測試..." -ForegroundColor Cyan
dotnet test (Join-Path $repoRoot "YtDownloader.sln") -c Release
if ($LASTEXITCODE -ne 0) {
    throw "單元測試失敗，已中止發佈。"
}

Write-Host "正在發佈免安裝單一執行檔 ($Runtime)..." -ForegroundColor Cyan
if (Test-Path $OutputDir) {
    Remove-Item (Join-Path $OutputDir "YT-Downloader.exe") -ErrorAction SilentlyContinue
}

dotnet publish $projectPath `
    -c Release `
    -r $Runtime `
    --self-contained true `
    -p:PublishSingleFile=true `
    -p:IncludeNativeLibrariesForSelfExtract=true `
    -p:EnableCompressionInSingleFile=true `
    -p:DebugType=none `
    -p:DebugSymbols=false `
    -o $OutputDir

if ($LASTEXITCODE -ne 0) {
    throw "dotnet publish 失敗。"
}

$exe = Join-Path $OutputDir "YT-Downloader.exe"
$sizeMb = [Math]::Round((Get-Item $exe).Length / 1MB, 1)
Write-Host ""
Write-Host "發佈完成：$exe ($sizeMb MB)" -ForegroundColor Green
Write-Host "將此單一執行檔放到任何可寫入資料夾即可直接使用；bin/、settings.ini 與 Downloads/ 會自動建立在旁邊。"
