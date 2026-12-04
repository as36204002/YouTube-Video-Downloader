# YouTube Video Downloader

免安裝的 **YouTube / Bilibili** 影音下載工具，使用純 **Rust** 與 **Material Design 3** 打造的 [yt-dlp](https://github.com/yt-dlp/yt-dlp) 原生圖形介面，雙擊即用。

## 功能

- **多平台支援**：完整支援 **YouTube**（影片、Shorts、Music、播放清單）與 **Bilibili**（`bilibili.com` 影片／分 P／合集／番劇／UP 主空間、`b23.tv`、`bili2233.cn`、`bilibili.tv`、手機分享文字與直接貼上 `BV` 號）
- **Material Design 3 原生介面**：正統藍調 Baseline Tonal Surface 層級，支援 **淺色 / 深色 / 跟隨系統** 60fps 平滑切換動畫、M3 動態線性與不確定進度條、M3 實體動畫開關、平台來源徽章、Snackbar 輕通知與 Modal Sheet 彈出面板
- **MP4 影片**：最高畫質（4K / 8K，視影片而定）或指定 2160p、1440p、1080p、720p、480p、360p
- **MP3 音訊**：最佳 VBR 或 320K、256K、192K、128K，自動嵌入封面與標籤
- **下載佇列**：支援一次貼上多個連結或 BV 號、全域 `Ctrl+V`、剪貼簿 YouTube / Bilibili 連結智慧偵測、拖曳文字檔加入、下載整個播放清單／分 P 合集
- **相容模式**：H.264 + AAC（最高 1080p），任何播放器都能播
- **智慧字幕嵌入**：自動下載並嵌入繁簡中／英文字幕（Bilibili 額外支援 `zh-CN`／`ai-zh` 並自動排除 XML 彈幕以免破壞 MP4 封裝）
- **即時進度與控制**：平滑插值進度條、速度、剩餘時間即時顯示，支援中途停止、單項重試與開啟檔案位置
- **Cookies 來源**：支援 Chrome / Edge / Firefox / Brave，處理 Bilibili 1080p+／4K／防 412 風控或 YouTube 登入／年齡限制影片
- **自動維護**：啟動時每兩天於背景檢查並更新 `yt-dlp`；下載因網站改版或 403／412 失敗時，自動更新核心並重試一次
- **完整防呆與安全**：重複網址去重提醒、同資料夾單一執行個體 Mutex 保護、Win32 Job Object 確保關閉時徹底清除子行程、SHA-256 與 PE 標頭校驗、100% 向下相容舊版 `settings.ini`
- **免安裝**：原生單一執行檔，無需 .NET 或 WebView2；所有元件都放在 exe 旁的 `bin` 資料夾，整個資料夾可直接帶著走

## 使用方式

1. 從 [Releases](../../releases) 下載 `YT-Downloader.exe`，放在任何可寫入的資料夾。
2. 雙擊執行。第一次會自動下載 `yt-dlp`、`ffmpeg`、`ffprobe`、`deno` 到 `bin`（約 250 MB，只需一次），並進行 SHA-256 完整性校驗。
3. 貼上 YouTube / Bilibili 網址（或 B 站 `BV` 號／手機分享文字），按 Enter 加入佇列，會自動開始下載。檔案預設存在 `Downloads` 資料夾。

需求：Windows 10 / 11（64 位元，原生 Rust 單檔執行檔，免安裝任何 Runtime）。

## 自行編譯與發佈

本專案採用純 **Rust + iced 0.14（GPU 加速，內建軟體渲染備援）** 架構：

```text
├── Cargo.toml / build.rs
├── app.ico
├── publish.cmd / publish.ps1           # 一鍵執行單元測試並編譯原生單一執行檔
├── .github/workflows/build-and-release.yml
└── src/
    ├── main.rs                         # 單實例保護、視窗還原與應用程式啟動
    ├── core/                           # 設定、佇列、參數組裝、輸出解析、行程、啟動安裝與更新
    └── ui/                             # Material Design 3 色彩系統、緩動動畫、自繪元件與主介面
```

安裝 [Rust 工具鏈 (rustup)](https://rustup.rs/) 後：
- 雙擊 `publish.cmd`（或執行 `.\publish.ps1`）會自動執行 `cargo test`，並於 `dist\YT-Downloader.exe` 產出免安裝單一執行檔。
- 推送版本標籤（例如 `git tag v2.1.0 && git push origin v2.1.0`）時，GitHub Actions 會自動執行測試、Clippy 靜態檢查、編譯並建立 Release 附上 `YT-Downloader.exe` 與 `SHA256SUMS.txt`。

## 常見問題

- **Bilibili 只能下載到 480p 或出現 412 錯誤**：B 站對未登入連線限制畫質為 480p 且偶爾觸發 412 風控。請先於 Chrome / Edge / Firefox / Brave 登入 Bilibili，關閉該瀏覽器後，在右上角「設定 → 瀏覽器 Cookies」選擇對應瀏覽器，即可解鎖 1080p+／4K 並降低 412 機率。
- **Bilibili 多分 P 影片或合集如何一次全下載**：在選項列開啟「清單／分P」再加入網址，即會自動建立資料夾並依序編號下載全部集數。
- **最高畫質的 MP4 在某些播放器沒有畫面**：4K 以上或高畫質串流通常是 VP9 / HEVC / AV1 編碼，請改用 VLC 或 PotPlayer，或開啟「相容模式」（H.264 + AAC）。
- **出現「請登入」或年齡限制**：到右上角「設定 → 瀏覽器 Cookies」選你平常登入該平台的瀏覽器，並先完全關閉該瀏覽器再重試。
- **下載突然失敗**：網站改版頻繁，到右上角「設定 → 立即更新」更新 `yt-dlp`。
- **SmartScreen 警告**：程式沒有數位簽章，選「其他資訊 → 仍要執行」。

## 版本紀錄

### v2.1.0
- 新增：完整支援 **Bilibili** 影片與音訊下載，涵蓋 `bilibili.com`（影片、分 P、合集、番劇、空間與海外自動跳轉之 `/zh-Hant/`／`/zh-Hans/`／`/en/` 語系網址）、`b23.tv`、`bili2233.cn`、`bilibili.tv` 與手機分享文字
- 新增：支援直接貼上裸 **BV 號**（如 `BV1GJ411x7h7`）自動展開為 Bilibili 影片網址，並與剪貼簿智慧偵測整合
- 修正：針對 B 站海外 CDN（Tencent EdgeOne）對無 `Range` 標頭串流回傳 **HTTP 567** 的防護限制，Bilibili 下載自動啟用 `--http-chunk-size 10M` 分塊請求，確保媒體串流攜帶標準 `Range` 標頭順利下載
- 修正：改用原生匿名管線 (`std::io::pipe` / Win32 `CreatePipe`) 並以原始位元組逐行解碼（優先 UTF-8、Windows 自動回退 `CP_ACP`），徹底修復 `yt-dlp.exe` 在中文 Windows 輸出 Big5／CP950 字元（如 B 站畫質說明或中文檔名）時中斷管線造成 `[Errno 22] Invalid argument` 的問題
- 改進：Bilibili 字幕嵌入自動支援 `zh-CN` 與 `ai-zh`，同時排除 XML 彈幕 (`-danmaku`) 與忽略 `.xml` 輔助檔，避免影響 MP4 封裝與進度解析
- 改進：針對 B 站常見狀況新增友善錯誤提示（`412`／`567` 風控、大會員權限、地區限制、瀏覽器 Cookies 資料庫鎖定），並將 `412`／`567` 納入核心自動更新自癒機制
- 改進：介面新增任務卡片平台徽章（YouTube／Bilibili M3 色調標籤）、剪貼簿平台辨識橫幅、「清單／分P」選項與首次未開 Cookies 的輕量提醒

### v2.0.0
- 重構：全專案由 C# (.NET 8 WinForms) 重構為原生 **Rust + iced 0.14**，免安裝任何 Runtime 或 WebView，單檔更精簡且具備 GPU 硬體加速渲染（含自動軟體渲染備援）
- 設計：全面採用正統 **Material Design 3（Blue Baseline）** 介面語言，內嵌 Google 官方繁體中文無襯線字體 **Noto Sans TC（思源黑體 Regular / Medium）**，支援 **跟隨系統 / 淺色 / 深色** 主題與 60fps 色彩漸變過場動畫
- 動畫：加入 M3 規範線性進度條（含 4px 尾端停駐點、平滑阻尼進度插值與雙段不確定循環動畫）、M3 圓形載入旋轉器、M3 彈性滑動開關、任務卡片進場滑入、無效輸入震動回饋、Modal Sheet 淡入滑動與 M3 Snackbar 浮動通知，閒置時自動停止畫面重繪（0% 閒置 CPU 佔用）
- 體驗：新增剪貼簿 YouTube 連結智慧偵測提示條、全域 `Ctrl+V`、拖曳文字檔加入與 Material Symbols 向量圖示
- 相容性：100% 保留 `v1.2.1` 所有核心功能、防呆修正、安全校驗與 `settings.ini` 向下相容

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

請只下載你有權下載的內容，並遵守各平台服務條款與著作權規定。

## 授權與致謝

本專案只提供圖形介面，實際下載由 [yt-dlp](https://github.com/yt-dlp/yt-dlp)、[FFmpeg](https://ffmpeg.org/)、[Deno](https://deno.com/) 完成，介面字體採用 Google [Noto Sans TC](https://github.com/notofonts/noto-cjk)（SIL Open Font License 1.1，見 `assets/fonts/OFL-LICENSE.txt`），皆為各自的開源專案。
