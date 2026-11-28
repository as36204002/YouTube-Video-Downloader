# YouTube Video Downloader

免安裝的 YouTube 下載工具，是 [yt-dlp](https://github.com/yt-dlp/yt-dlp) 的圖形介面，雙擊即用。

## 功能

- **MP4 影片**：最高畫質（4K / 8K，視影片而定）或指定 2160p、1440p、1080p、720p、480p、360p
- **MP3 音訊**：最佳 VBR 或 320K、256K、192K、128K，自動嵌入封面與標籤
- 下載佇列：可一次貼多個連結、拖曳連結進視窗、下載整個播放清單
- 相容模式：H.264 + AAC（最高 1080p），任何播放器都能播
- 進度、速度、剩餘時間即時顯示，可中途停止與重試
- 支援 Cookies 來源（Chrome / Edge / Firefox / Brave），處理登入或年齡限制影片
- 自動維護：啟動時每兩天檢查一次 yt-dlp 更新；下載因 YouTube 改版失敗時，會先更新再自動重試一次
- 防呆：重複的網址不會重複加入；在清單雙擊已完成的項目可直接開啟檔案；同資料夾防重複開啟衝突
- 選用功能：MP4 嵌入字幕（設定選單）、記住視窗大小與位置
- 免安裝，所有元件都放在 exe 旁的 `bin` 資料夾，整個資料夾可直接帶著走

## 使用方式

1. 從 [Releases](../../releases) 下載 `YT-Downloader.exe`，放在任何可寫入的資料夾。
2. 雙擊執行。第一次會自動下載 yt-dlp、ffmpeg、ffprobe、deno 到 `bin`（約 250 MB，只需一次），並進行檔案完整性校驗。
3. 貼上網址，按 Enter 加入佇列，會自動開始下載。檔案預設存在 `Downloads` 資料夾。

需求：Windows 10 / 11（64 位元，單檔發佈版已內含執行階段，免額外安裝 .NET）。

## 自行編譯與發佈

本專案採用標準 **.NET 8 WinForms** 架構（含 xUnit 單元測試）：

```text
├── YtDownloader.sln
├── app.ico
├── publish.cmd / publish.ps1           # 一鍵執行測試並發佈免安裝單一執行檔
├── .github/workflows/build-and-release.yml
├── src/YtDownloader/
│   ├── Core/                           # 設定、佇列、參數組裝、輸出解析、行程與元件管理
│   └── UI/                             # 主視窗、記錄視窗、主題與自繪控制項
└── tests/YtDownloader.Tests/           # xUnit 單元測試
```

安裝 [.NET 8 SDK](https://dotnet.microsoft.com/download/dotnet/8.0) 後：
- 雙擊 `publish.cmd`（或執行 `.\publish.ps1`）會自動執行單元測試，並於 `dist\YT-Downloader.exe` 產出完全免安裝單一執行檔。
- 推送版本標籤（例如 `git tag v1.2.0 && git push origin v1.2.0`）時，GitHub Actions 會自動測試、編譯並建立 Release 附上 `YT-Downloader.exe` 與 `SHA256SUMS.txt`。

## 常見問題

- **最高畫質的 MP4 在某些播放器沒有畫面**：4K 以上通常是 VP9 / AV1 編碼，請改用 VLC 或 PotPlayer，或勾選「相容模式」。
- **出現「請登入」或年齡限制**：到「設定 → Cookies 來源」選你平常登入 YouTube 的瀏覽器，並先關閉該瀏覽器。
- **下載突然失敗**：YouTube 常改版，到「設定 → 更新 yt-dlp」。
- **SmartScreen 警告**：程式沒有數位簽章，選「其他資訊 → 仍要執行」。

## 版本紀錄

### v1.2.1
- 修正：貼上重複網址時的「已在佇列中，略過 N 項」提示不再被佇列排程立即覆寫，且全為重複網址時不會意外解除暫停狀態
- 修正：`yt-dlp -U` 失敗或被中途取消時不再誤更新上次檢查時間（避免延後兩天重試），並補齊關閉視窗時的取消防護
- 修正：停止下載後晚到的子行程輸出不再覆蓋「已停止」狀態（加入 `RunId` 隔離與狀態守衛）
- 修正：改用 `yt-dlp -P` 傳遞目標資料夾，解決儲存路徑含 `%` 字元時被 `-o` 模板誤解析的問題
- 改進：統一從組件讀取版本號、右鍵多選「重試」啟用判斷一致化、相容模式在佇列直接顯示實際畫質上限（如 `MP4 · 1080p 相容`）
- 改進：修正跨螢幕 Per-Monitor V2 DPI 自繪控制項文字量測、強化相對設定路徑解析與 Job Object `SafeHandle` 生命週期管理，並補齊單元測試覆蓋率

### v1.2.0
- 重構：升級為標準現代 .NET 8 WinForms 專案架構（Core / UI 分離），並補上完整 xUnit 單元測試與 GitHub Actions 自動發佈流程
- 強化：發佈為免安裝單一執行檔（Self-Contained Single-File），目標電腦無需安裝 .NET Runtime，相容既有 `settings.ini`
- 強化：首次下載元件改用現代 `HttpClient`，加入 GitHub Release 官方 SHA-256 雜湊校驗、PE 標頭驗證與 `ffprobe.exe` 完整性檢查
- 強化：下載子行程掛載 Win32 Job Object（`KILL_ON_JOB_CLOSE`），避免殘留行程與 PID 重用風險；加入同資料夾單實例保護與寫入權限檢查
- 修正：強制子行程 UTF-8（`PYTHONUTF8=1`），徹底解決日／韓／Emoji 與跨語系路徑亂碼問題
- 修正：記錄視窗解除預設 32KB 截斷上限並加上緩衝上限防卡頓
- 修正：補齊所有非同步作業取消生命週期（關閉視窗安全中止）、`HealAndRetry` 狀態一致化、檔案解鎖輪詢取代寫死等待
- 修正：支援 Per-Monitor V2 DPI、補齊自繪控制項左鍵判定／無障礙屬性與 GDI／選單資源釋放、支援網址尾端中文全形標點清理

### v1.1.0
- 新增：啟動時自動檢查並更新 yt-dlp（每兩天一次，可在設定關閉）
- 新增：因 YouTube 改版失敗時，自動更新 yt-dlp 並重試一次
- 新增：重複網址偵測、標題列進度、雙擊開啟檔案、記住視窗大小與位置
- 新增：MP4 嵌入字幕（設定選單，預設關閉）
- 修正：嵌入字幕時，字幕與封面檔不再干擾進度與標題
- 修正：相容模式現在確實限制在 1080p 以內
- 修正：切換 MP4 / MP3 時，各自的畫質選擇會被正確記住
- 修正：記錄視窗不再阻擋程式結束；停止下載與更新程序更穩定（避免輸出緩衝造成卡住）

### v1.0.0
- 首次發佈

## 注意

請只下載你有權下載的內容，並遵守 YouTube 服務條款與著作權規定。

## 授權與致謝

本專案只提供圖形介面，實際下載由 [yt-dlp](https://github.com/yt-dlp/yt-dlp)、[FFmpeg](https://ffmpeg.org/)、[Deno](https://deno.com/) 完成，皆為各自的開源專案。
