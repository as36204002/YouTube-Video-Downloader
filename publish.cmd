@echo off
chcp 65001 >nul
powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0publish.ps1" %*
if errorlevel 1 (
    echo.
    echo 發佈失敗，請查看上方訊息。
    pause
    exit /b 1
)
pause
