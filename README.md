<div align="center">

<img src="docs/images/logo.png" alt="YouTube Video Downloader Logo" width="88" height="88" />

<h1>YouTube Video Downloader</h1>

<p><strong>免安裝的 YouTube / Bilibili 原生桌面影音下載器</strong></p>

<p>純 Rust + iced 0.14 · Material Design 3 · 內建 yt-dlp / FFmpeg 自動管理 · 雙擊即用</p>

<p>
  <a href="https://github.com/as36204002/YouTube-Video-Downloader/releases/latest">
    <img src="https://img.shields.io/github/v/release/as36204002/YouTube-Video-Downloader?style=flat-square&label=Release&color=0B57D0" alt="Latest Release" />
  </a>
  <a href="https://github.com/as36204002/YouTube-Video-Downloader/releases">
    <img src="https://img.shields.io/github/downloads/as36204002/YouTube-Video-Downloader/total?style=flat-square&label=Downloads&color=1E8E3E" alt="Total Downloads" />
  </a>
  <a href="https://github.com/as36204002/YouTube-Video-Downloader/actions/workflows/build-and-release.yml">
    <img src="https://img.shields.io/github/actions/workflow/status/as36204002/YouTube-Video-Downloader/build-and-release.yml?branch=main&style=flat-square&label=Windows%20CI" alt="Windows CI Build" />
  </a>
  <img src="https://img.shields.io/badge/Platform-Windows%2010%20%2F%2011%20(x64)-0078D4?style=flat-square" alt="Windows 10 / 11 (x64)" />
  <img src="https://img.shields.io/badge/Rust-iced%200.14%20%C2%B7%20M3-DEA584?style=flat-square" alt="Rust iced 0.14 · M3" />
  <img src="https://img.shields.io/badge/Platforms-YouTube%20%26%20Bilibili-FF0033?style=flat-square" alt="YouTube & Bilibili" />
</p>

<p>
  <a href="https://github.com/as36204002/YouTube-Video-Downloader/releases/latest">
    <strong>立即下載最新版本 (Windows x64)</strong>
  </a>
</p>

<p>
  <a href="#核心亮點">核心亮點</a> ·
  <a href="#介面預覽">介面預覽</a> ·
  <a href="#支援平台與輸出規格">支援平台</a> ·
  <a href="#快速開始">快速開始</a> ·
  <a href="#技術架構與安全設計">技術架構</a> ·
  <a href="#常見問題">常見問題</a> ·
  <a href="#自行編譯與發佈">自行編譯</a> ·
  <a href="#版本紀錄">版本紀錄</a>
</p>

<br />

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/screenshot-dark.png" />
  <source media="(prefers-color-scheme: light)" srcset="docs/images/screenshot-light.png" />
  <img src="docs/images/screenshot-light.png" alt="YouTube Video Downloader 主介面預覽" width="900" />
</picture>

</div>

---

<a id="核心亮點"></a>
## ✨ 核心亮點

| | |
| :--- | :--- |
| **🎨 Material Design 3 原生介面**<br />正統藍調 Baseline Tonal Surface 色彩層級，內嵌 Google 官方 **Noto Sans TC（思源黑體）**，支援 **淺色 / 深色 / 跟隨系統** 60fps 漸變切換、動態進度條與彈性開關，閒置時 0% CPU 佔用。 | **🌐 YouTube & Bilibili 雙平台整合**<br />支援影片、Shorts、Music、播放清單，以及 Bilibili 影片／分 P／合集／番劇／UP 主空間、`b23.tv`、`bili2233.cn`、`bilibili.tv`、手機分享文字與直接貼上裸 `BV` 號。 |
| **⚡ 免安裝原生單一執行檔**<br />純 **Rust + iced 0.14** 編譯（GPU 硬體加速，含自動軟體渲染備援），無需 .NET 或 WebView2。所有元件集中於 `bin/`，整個資料夾可直接帶著走。 | **📥 智慧佇列與批次操作**<br />支援一次貼上多筆連結或 `BV` 號、剪貼簿平台連結智慧偵測橫幅、全域 `Ctrl+V`、拖曳 `.txt` 文字檔批次匯入、重複網址去重提醒，以及即時速度與剩餘時間顯示。 |
| **🎬 高畫質影音與字幕封裝**<br />最高 4K / 8K MP4（可切換 H.264 + AAC 相容模式）與最佳 VBR / 320K MP3（自動嵌入封面與標籤）。內建繁簡中／英文字幕嵌入，並自動排除 B 站 XML 彈幕避免破壞封裝。 | **🛡️ 自動維護與安全防護**<br />首次啟動自動下載 `yt-dlp`、`ffmpeg`、`ffprobe`、`deno` 並執行 SHA-256 與 PE 標頭校驗；每兩天自動更新核心，遭遇網站改版或 `403`／`412`／`567` 錯誤時自動更新並重試一次。 |

---

<a id="介面預覽"></a>
## 📸 介面預覽

<table>
  <tr>
    <td align="center" width="50%">
      <img src="docs/images/screenshot-light.png" alt="淺色模式主介面" width="100%" /><br />
      <sub><b>淺色模式主介面</b> — 剪貼簿 Bilibili 辨識橫幅、雙平台徽章與即時進度條</sub>
    </td>
    <td align="center" width="50%">
      <img src="docs/images/screenshot-dark.png" alt="深色模式主介面" width="100%" /><br />
      <sub><b>深色模式主介面</b> — M3 Dark Baseline 配色與分 P 合集佇列</sub>
    </td>
  </tr>
  <tr>
    <td align="center" width="50%">
      <img src="docs/images/screenshot-settings.png" alt="設定彈出面板" width="100%" /><br />
      <sub><b>設定彈出面板</b> — 外觀主題、瀏覽器 Cookies、字幕嵌入與手動更新核心</sub>
    </td>
    <td align="center" width="50%">
      <img src="docs/images/screenshot-logs.png" alt="即時執行記錄面板" width="100%" /><br />
      <sub><b>即時執行記錄面板</b> — 完整 SHA-256 校驗與 yt-dlp 命令／輸出追蹤</sub>
    </td>
  </tr>
</table>

---

<a id="支援平台與輸出規格"></a>
## 🌐 支援平台與輸出規格

### 平台支援與特殊處理

| 平台 | 支援網址與輸入格式 | 專屬最佳化與相容處理 |
| :--- | :--- | :--- |
| **YouTube** | 影片 (`watch?v=` / `youtu.be`)、Shorts、YouTube Music、播放清單 | 支援登入／年齡限制 Cookies 讀取；自動嵌入繁簡中與英文字幕 |
| **Bilibili** | `bilibili.com`（影片、分 P、合集、番劇、UP 主空間）、海外跳轉 `/zh-Hant/` · `/zh-Hans/` · `/en/` 網址、`b23.tv`、`bili2233.cn`、`bilibili.tv`、手機分享文字、裸 **BV 號**（如 `BV1GJ411x7h7`） | 自動啟用 `--http-chunk-size 10M` 繞過海外 CDN（Tencent EdgeOne）**HTTP 567** 限制；額外支援 `zh-CN`／`ai-zh` 字幕並排除 XML 彈幕 (`-danmaku` / `.xml`)；支援 `412`／`567` 友善錯誤提示與自動更新自癒 |

### 輸出格式與畫質規格

| 模式 | 畫質／音質選項 | 編碼與附加功能 |
| :--- | :--- | :--- |
| **MP4 影片** | 最高畫質（4K / 8K，視來源而定）、2160p、1440p、1080p、720p、480p、360p | 視來源合併最佳影音串流（MP4 / MKV 封裝）；可選嵌入多語字幕 |
| **MP4 相容模式** | 最高 1080p（720p / 480p / 360p 依選擇限制上限） | 強制 **H.264 + AAC** 編碼，確保 Windows 內建播放器、手機與電視皆可流暢播放 |
| **MP3 音訊** | 最佳 VBR、320K、256K、192K、128K | 自動嵌入影片封面縮圖與中繼標籤 |

---

<a id="快速開始"></a>
## 🚀 快速開始

> **系統需求**：Windows 10 / 11（64 位元）。原生 Rust 單一執行檔，**無需安裝 .NET Runtime 或 WebView2**。

1. 前往 [Releases](https://github.com/as36204002/YouTube-Video-Downloader/releases/latest) 下載 `YT-Downloader.exe`，放到任一可寫入的資料夾。
2. 雙擊執行。首次啟動會自動下載 `yt-dlp.exe`、`ffmpeg.exe`、`ffprobe.exe`、`deno.exe` 到旁邊的 `bin/`（約 250 MB，僅需一次），並完成 **SHA-256** 與 **PE 標頭**完整性校驗。
3. 貼上 YouTube / Bilibili 網址（或 B 站 `BV` 號／手機分享文字），按 `Enter` 加入佇列即會自動開始下載；檔案預設儲存在 `Downloads/` 資料夾。

### 免安裝目錄結構

```text
YT-Downloader/
├── YT-Downloader.exe       # 原生單一執行檔
├── settings.ini            # 偏好設定（100% 向下相容舊版）
├── bin/                    # 自動下載與校驗的核心元件
│   ├── yt-dlp.exe
│   ├── ffmpeg.exe
│   ├── ffprobe.exe
│   └── deno.exe
└── Downloads/              # 預設下載輸出資料夾（可自由變更）
```

### 快捷鍵與拖曳操作

| 操作 | 功能說明 |
| :--- | :--- |
| `Enter` | 於網址輸入框中立即將連結或 `BV` 號加入下載佇列 |
| `Ctrl+V` | 全域貼上剪貼簿內的網址、分享文字或 `BV` 號（即使焦點不在輸入框） |
| `Delete` | 移除目前選取的佇列任務 |
| `Esc` | 關閉目前開啟的「設定」或「執行記錄」彈出面板 |
| 拖曳 `.txt` 檔 | 將純文字連結清單（上限 512 KB）直接拖曳進視窗，批次解析並加入佇列 |

---

<a id="技術架構與安全設計"></a>
## 🛡️ 技術架構與安全設計

```mermaid
flowchart LR
    A["網址 / 剪貼簿 / BV 號 / .txt 拖曳"] --> B["url_extractor 解析與正規化"]
    B --> C["下載佇列與重複去重"]
    C --> D["yt-dlp 子行程 (原生匿名管線 UTF-8 / CP950 + Win32 Job Object)"]
    D --> E{"偵測 403 / 412 / 567 或網站改版?"}
    E -- 是 --> F["自動執行 yt-dlp -U 並重試一次"]
    F --> D
    E -- 否 --> G["FFmpeg 影音合併 / 字幕嵌入 / MP3 轉檔"]
    G --> H["Downloads 輸出檔案"]
```

- **SHA-256 與 PE 標頭校驗**：首次下載與更新元件時，驗證 GitHub Release 官方 SHA-256 雜湊值、Windows PE 執行檔標頭及 `ffprobe.exe` 完整性，避免下載損毀或遭竄改檔案。
- **Win32 Job Object 生命週期隔離**：下載與更新子行程皆掛載 `KILL_ON_JOB_CLOSE`，關閉主程式時確保所有子行程一併徹底清除，杜絕背景殘留與 PID 重用風險。
- **同資料夾單一執行個體保護**：透過具名 Mutex 避免同時在相同目錄雙開而相互覆寫 `bin/` 或 `settings.ini`。
- **原生匿名管線與跨語系編碼修復**：改採 `std::io::pipe`（Win32 `CreatePipe`）逐行讀取原始位元組，優先以 UTF-8 解碼並於 Windows 自動回退 `CP_ACP`，徹底解決中文 Windows 輸出 Big5／CP950 字元引發 `yt-dlp.exe` `[Errno 22] Invalid argument` 的問題。
- **設定完全向下相容**：自 `v1.x` C# 版本升級至 `v2.x` Rust 版本可直接沿用既有 `settings.ini`，無須重新設定。

---

<a id="常見問題"></a>
## ❓ 常見問題

<details>
<summary><b>Bilibili 只能下載到 480p，或出現 412 錯誤？</b></summary>

B 站對未登入連線限制最高畫質為 480p，且偶爾觸發 412 風控。請先在 Chrome / Edge / Firefox / Brave 登入 Bilibili，**完全關閉該瀏覽器**後，至右上角「設定 → 瀏覽器 Cookies」選擇對應瀏覽器，即可解鎖 1080p+／4K 並降低 412 機率。
</details>

<details>
<summary><b>Bilibili 多分 P 影片或合集如何一次全下載？</b></summary>

在主介面選項列開啟「清單／分P」後再加入網址，即會自動建立資料夾並依序編號下載全部集數。
</details>

<details>
<summary><b>最高畫質的 MP4 在某些播放器沒有畫面？</b></summary>

4K 以上或高畫質串流通常是 VP9 / HEVC / AV1 編碼，Windows 內建播放器可能缺乏解碼器。請改用 VLC 或 PotPlayer 播放，或於選項列開啟「相容模式」（H.264 + AAC，最高 1080p）。
</details>

<details>
<summary><b>出現「請登入」、年齡限制或 Cookies 讀取失敗？</b></summary>

請至右上角「設定 → 瀏覽器 Cookies」選擇你平常登入該平台的瀏覽器。由於 Chromium 系列瀏覽器執行期間會鎖定 Cookies 資料庫，使用前請先**完全關閉該瀏覽器**（含背景常駐行程）再重試。
</details>

<details>
<summary><b>下載突然失敗怎麼辦？</b></summary>

影音平台改版頻繁，程式雖會在啟動時自動更新並在特定錯誤下自動重試，但你也可直接至右上角「設定 → 立即更新」手動執行 `yt-dlp -U`。
</details>

<details>
<summary><b>首次啟動跳出 Windows SmartScreen 警告？</b></summary>

本專案為免費開源工具，執行檔未購買商業數位簽章，屬於正常提示。點選「其他資訊 → 仍要執行」即可正常啟動。
</details>

---

<a id="自行編譯與發佈"></a>
## 🛠️ 自行編譯與發佈

本專案採用純 **Rust + iced 0.14（GPU 加速，內建軟體渲染備援）** 架構：

```text
├── Cargo.toml / build.rs
├── app.ico
├── assets/fonts/                       # 內嵌 Noto Sans TC Regular / Medium 與 OFL 授權
├── docs/images/                        # README 圖示與實機介面截圖
├── publish.cmd / publish.ps1           # 一鍵執行單元測試並編譯原生單一執行檔
├── .github/workflows/build-and-release.yml
└── src/
    ├── main.rs                         # 單實例保護、視窗還原與應用程式啟動
    ├── core/                           # 設定、佇列、參數組裝、輸出解析、行程、啟動安裝與更新
    └── ui/                             # Material Design 3 色彩系統、緩動動畫、自繪元件與主介面
```

安裝 [Rust 工具鏈 (rustup)](https://rustup.rs/) 後：

```powershell
# 執行單元測試與靜態檢查
cargo test
cargo clippy --all-targets -- -D warnings

# 一鍵測試並編譯免安裝單一執行檔（輸出至 dist\YT-Downloader.exe）
.\publish.ps1
```

- Windows 環境亦可直接雙擊 `publish.cmd`。
- 推送版本標籤（例如 `git tag v2.1.0 && git push origin v2.1.0`）時，GitHub Actions 會自動執行測試、Clippy 靜態檢查、編譯並建立 Release，附上 `YT-Downloader.exe` 與 `SHA256SUMS.txt`。

---

<a id="版本紀錄"></a>
## 📋 版本紀錄

### v2.1.0
- 新增：完整支援 **Bilibili** 影片與音訊下載，涵蓋 `bilibili.com`（影片、分 P、合集、番劇、空間與海外自動跳轉之 `/zh-Hant/`／`/zh-Hans/`／`/en/` 語系網址）、`b23.tv`、`bili2233.cn`、`bilibili.tv` 與手機分享文字
- 新增：支援直接貼上裸 **BV 號**（如 `BV1GJ411x7h7`）自動展開為 Bilibili 影片網址，並與剪貼簿智慧偵測整合
- 修正：針對 B 站海外 CDN（Tencent EdgeOne）對無 `Range` 標頭串流回傳 **HTTP 567** 的防護限制，Bilibili 下載自動啟用 `--http-chunk-size 10M` 分塊請求，確保媒體串流攜帶標準 `Range` 標頭順利下載
- 修正：改用原生匿名管線 (`std::io::pipe` / Win32 `CreatePipe`) 並以原始位元組逐行解碼（優先 UTF-8、Windows 自動回退 `CP_ACP`），徹底修復 `yt-dlp.exe` 在中文 Windows 輸出 Big5／CP950 字元（如 B 站畫質說明或中文檔名）時中斷管線造成 `[Errno 22] Invalid argument` 的問題
- 改進：Bilibili 字幕嵌入自動支援 `zh-CN` 與 `ai-zh`，同時排除 XML 彈幕 (`-danmaku`) 與忽略 `.xml` 輔助檔，避免影響 MP4 封裝與進度解析
- 改進：針對 B 站常見狀況新增友善錯誤提示（`412`／`567` 風控、大會員權限、地區限制、瀏覽器 Cookies 資料庫鎖定），並將 `412`／`567` 納入核心自動更新自癒機制
- 改進：介面新增任務卡片平台徽章（YouTube／Bilibili M3 色調標籤）、剪貼簿平台辨識橫幅、「清單／分P」選項與首次未開 Cookies 的輕量提醒

<details>
<summary>檢視歷史版本紀錄 (v1.0.0 – v2.0.0)</summary>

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

</details>

---

<a id="注意事項"></a>
## ⚠️ 注意事項

請只下載你有權下載的內容，並遵守各平台服務條款與著作權規定。本工具僅提供本機圖形介面，不託管或散佈任何影音內容。

---

<a id="授權與致謝"></a>
## 📄 授權與致謝

本專案只提供圖形介面，核心下載能力、轉檔引擎、介面框架與字體圖示皆感謝以下開源專案：

| 專案 | 用途 |
| :--- | :--- |
| [yt-dlp](https://github.com/yt-dlp/yt-dlp) | 影音資訊解析與下載核心引擎 |
| [FFmpeg](https://ffmpeg.org/) | 影音串流合併、字幕封裝與 MP3 轉檔 |
| [Deno](https://deno.com/) | JavaScript 執行環境支援 |
| [iced](https://github.com/iced-rs/iced) | Rust 跨平台原生 GUI 框架（`0.14`） |
| [Noto Sans TC](https://github.com/notofonts/noto-cjk) | 內嵌繁體中文無襯線字體（SIL Open Font License 1.1，見 [`assets/fonts/OFL-LICENSE.txt`](assets/fonts/OFL-LICENSE.txt)） |
| [Material Symbols Rounded](https://fonts.google.com/icons) | 內嵌 24×24 向量 SVG 介面圖示路徑 |
