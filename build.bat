@echo off
rem Build YT-Downloader.exe using the C# compiler built into Windows (no install needed)
cd /d "%~dp0"
set CSC=%windir%\Microsoft.NET\Framework64\v4.0.30319\csc.exe
if not exist "%CSC%" set CSC=%windir%\Microsoft.NET\Framework\v4.0.30319\csc.exe
if not exist "%CSC%" (
  echo csc.exe not found. Please enable .NET Framework 4.x.
  pause
  exit /b 1
)
"%CSC%" /nologo /codepage:65001 /target:winexe /out:YT-Downloader.exe /win32icon:app.ico /r:System.Windows.Forms.dll /r:System.Drawing.dll /r:System.IO.Compression.dll /r:System.IO.Compression.FileSystem.dll YTDownloader.cs
if errorlevel 1 (
  echo Build failed.
  pause
  exit /b 1
)
echo Build OK: YT-Downloader.exe
pause
