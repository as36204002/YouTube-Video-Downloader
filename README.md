<div align="center">

<img src="docs/images/logo.png" alt="YouTube Video Downloader Logo" width="88" height="88" />

<h1>YouTube Video Downloader</h1>

<p><strong>免安裝的 YouTube / Bilibili 多平台原生桌面影音下載器</strong></p>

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
  <a href="LICENSE">
    <img src="https://img.shields.io/github/license/as36204002/YouTube-Video-Downloader?style=flat-square&label=License" alt="MIT License" />
  </a>
  <img src="https://img.shields.io/badge/Platform-Windows%2010%20%2F%2011%20(x64)-0078D4?style=flat-square" alt="Windows 10 / 11 (x64)" />
  <img src="https://img.shields.io/badge/Rust-iced%200.14%20%C2%B7%20M3-DEA584?style=flat-square" alt="Rust iced 0.14 · M3" />
  <img src="https://img.shields.io/badge/Platforms-YouTube%20%C2%B7%20Bilibili%20%C2%B7%20%E5%A4%9A%E5%B9%B3%E5%8F%B0-FF0033?style=flat-square" alt="YouTube · Bilibili · 多平台" />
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
| **🎨 Material Design 3 原生介面**<br />正統藍調 Baseline Tonal Surface 色彩層級，內嵌 Google 官方 **Noto Sans TC（思源黑體）**，支援 **淺色 / 深色 / 跟隨系統** 60fps 漸變切換、工作列進度條（`ITaskbarList3`）、圖示工具提示與動態開關，閒置時 0% CPU 佔用。 | **🌐 YouTube / Bilibili / 多平台整合**<br />除了 YouTube 與 Bilibili（含分 P、合集、`b23.tv`、裸 `BV` 號），新增支援 **X (Twitter)**、**Twitch**、**Instagram**、**TikTok** 與 **Niconico**，剪貼簿智慧偵測只針對有效影音網址提示。 |
| **⚡ 並行下載與佇列持久化**<br />純 **Rust + iced 0.14** 免安裝單一執行檔（無需 .NET 或 WebView2）。可調整 **1–3 個任務並行下載**，並透過原子寫入 `queue.json` 自動保存未完成佇列，重開後可一鍵續傳或重試。 | **✂️ 片段裁切與進階網路控制**<br />內建 **片段裁切**（`--download-sections` 指定起迄時間，支援 `HH:MM:SS` 或秒數），並提供 **下載限速** 與 **代理伺服器**（`--proxy`）設定，滿足大檔與跨境下載需求。 |
| **🎬 高畫質影音與字幕細項**<br />最高 4K / 8K MP4（含 H.264 + AAC 相容模式）與最佳 VBR / 320K MP3。支援嵌入繁簡中／英文字幕、自動排除 B 站 XML 彈幕，並可獨立切換 **自動生成字幕** 與 **保留外掛 `.srt`**。 | **🛡️ 自動維護、更新提醒與 `cookies.txt`**<br />支援瀏覽器 Cookies 與 **`cookies.txt` 檔案匯入**（繞過 Chrome / Edge DPAPI 鎖定）；首次下載校驗 SHA-256 與 PE 標頭、並行安全批量 `yt-dlp -U` 自癒、背景靜默檢查 GitHub 新版本與即時日誌搜尋／自動捲底。 |

---

<a id="介面預覽"></a>
## 📸 介面預覽

<table>
  <tr>
    <td align="center" width="50%">
      <img src="docs/images/screenshot-light.png" alt="淺色模式主介面" width="100%" /><br />
      <sub><b>淺色模式主介面</b> — 剪貼簿 Bilibili 辨識橫幅、片段裁切列、TikTok / Bilibili 徽章與即時進度條</sub>
    </td>
    <td align="center" width="50%">
      <img src="docs/images/screenshot-dark.png" alt="深色模式主介面" width="100%" /><br />
      <sub><b>深色模式主介面</b> — M3 Dark Baseline、雙任務並行下載（YouTube / Twitch）與 X 排隊佇列</sub>
    </td>
  </tr>
  <tr>
    <td align="center" width="50%">
      <img src="docs/images/screenshot-settings.png" alt="設定彈出面板" width="100%" /><br />
      <sub><b>設定彈出面板</b> — 同時下載數、<code>cookies.txt</code> 檔案匯入、字幕細項、限速與代理設定</sub>
    </td>
    <td align="center" width="50%">
      <img src="docs/images/screenshot-logs.png" alt="即時執行記錄面板" width="100%" /><br />
      <sub><b>即時執行記錄面板</b> — 關鍵字搜尋、自動捲底、版本檢查與完整 yt-dlp 命令輸出</sub>
    </td>
  </tr>
</table>

---

<a id="支援平台與輸出規格"></a>
## 🌐 支援平台與輸出規格

### 平台支援與特殊處理

| 平台 | 支援網址與輸入格式 | 專屬最佳化與相容處理 |
| :--- | :--- | :--- |
| **YouTube** | 影片 (`watch?v=` / `youtu.be`)、Shorts、YouTube Music、播放清單 | 支援登入／年齡限制 Cookies（含 `cookies.txt`）；可嵌入繁簡中／英文與自動生成字幕 |
| **Bilibili** | `bilibili.com`（影片、分 P、合集、番劇、UP 主空間）、海外跳轉 `/zh-Hant/` · `/zh-Hans/` · `/en/` 網址、`b23.tv`、`bili2233.cn`、`bilibili.tv`、手機分享文字、裸 **BV 號**（如 `BV1GJ411x7h7`） | 自動啟用 `--http-chunk-size 10M` 繞過海外 CDN（Tencent EdgeOne）**HTTP 567** 限制；額外支援 `zh-CN`／`ai-zh` 字幕並排除 XML 彈幕 (`-danmaku` / `.xml`)；支援 `412`／`567` 友善錯誤提示與自動更新自癒 |
| **X (Twitter)** | `x.com`、`twitter.com`、`fxtwitter.com`、`vxtwitter.com`、`fixupx.com`（貼文 `status/`、直播 `broadcasts/`、語音空間 `spaces/`） | 剪貼簿僅辨識有效媒體貼文網址，避免一般首頁誤觸提示；顯示專屬 M3 色調徽章 |
| **Twitch** | `clips.twitch.tv`、`twitch.tv/videos/`、頻道剪輯 (`/*/clip/`) | 剪貼簿過濾非影音頻道頁面；支援片段裁切與高畫質 VOD／剪輯下載 |
| **Instagram** | `instagram.com` 貼文 (`/p/`)、Reels (`/reel/` · `/reels/`)、IGTV (`/tv/`)、限時動態 (`/stories/`) | 支援搭配 `cookies.txt` 或瀏覽器 Cookies 下載登入限定內容 |
| **TikTok** | `tiktok.com/@user/video/`、`vm.tiktok.com`、`vt.tiktok.com` 短網址 | 自動忽略一般首頁與帳號頁，僅於有效影片連結顯示剪貼簿橫幅 |
| **Niconico** | `nicovideo.jp/watch/`、`nico.ms/` 短網址 | 支援專屬 M3 色調徽章與高畫質影音封裝 |

### 輸出格式與畫質規格

| 模式 | 畫質／音質選項 | 編碼與附加功能 |
| :--- | :--- | :--- |
| **MP4 影片** | 最高畫質（4K / 8K，視來源而定）、2160p、1440p、1080p、720p、480p、360p | 視來源合併最佳影音串流（MP4 / MKV 封裝）；可選嵌入多語字幕、自動生成字幕與保留外掛 `.srt`；支援片段裁切 |
| **MP4 相容模式** | 最高 1080p（720p / 480p / 360p 依選擇限制上限） | 強制 **H.264 + AAC** 編碼，確保 Windows 內建播放器、手機與電視皆可流暢播放 |
| **MP3 音訊** | 最佳 VBR、320K、256K、192K、128K | 自動嵌入影片封面縮圖與中繼標籤；支援片段裁切（自動忽略字幕選項） |

---

<a id="快速開始"></a>
## 🚀 快速開始

> **系統需求**：Windows 10 / 11（64 位元）。原生 Rust 單一執行檔，**無需安裝 .NET Runtime 或 WebView2**。

1. 前往 [Releases](https://github.com/as36204002/YouTube-Video-Downloader/releases/latest) 下載 `YT-Downloader.exe`，放到任一可寫入的資料夾。
2. 雙擊執行。首次啟動會自動下載 `yt-dlp.exe`、`ffmpeg.exe`、`ffprobe.exe`、`deno.exe` 到旁邊的 `bin/`（約 250 MB，僅需一次），並完成 **SHA-256** 與 **PE 標頭**完整性校驗。
3. 貼上 YouTube / Bilibili / X / Twitch / Instagram / TikTok / Niconico 網址（或 B 站 `BV` 號／手機分享文字），按 `Enter` 加入佇列即會自動開始下載；需要時可開啟「**片段裁切**」指定起迄時間，或在「**設定**」調整 **1–3 個同時下載任務數**。檔案預設儲存在 `Downloads/` 資料夾，完成的任務卡片可**雙擊直接開啟**。

### 免安裝目錄結構

```text
YT-Downloader/
├── YT-Downloader.exe       # 原生單一執行檔
├── settings.ini            # 偏好設定（100% 向下相容舊版）
├── queue.json              # 未完成下載佇列（原子寫入，重啟自動還原）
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
| 雙擊完成卡片 | 直接開啟已下載的影音檔案（僅允許安全的影音副檔名，否則改為開啟所在資料夾） |
| `Delete` | 移除目前選取的佇列任務 |
| `Esc` | 關閉目前開啟的「設定」或「執行記錄」彈出面板 |
| 拖曳 `.txt` 檔 | 將純文字連結清單（上限 512 KB）直接拖曳進視窗，批次解析並加入佇列 |

---

<a id="技術架構與安全設計"></a>
## 🛡️ 技術架構與安全設計

```mermaid
flowchart LR
    A["網址 / 剪貼簿 / BV 號 / .txt 拖曳"] --> B["url_extractor 解析與正規化"]
    B --> C["下載佇列 + queue.json 持久化"]
    C --> D["yt-dlp 並行子行程 (1–3 項 / 匿名管線 + Win32 Job Object)"]
    D --> E{"偵測 403 / 412 / 567 或網站改版?"}
    E -- 是 --> F["並行安全批量 yt-dlp -U 並統一重試"]
    F --> D
    E -- 否 --> G["FFmpeg 影音合併 / 裁切 / 字幕封裝 / MP3 轉檔"]
    G --> H["Downloads 輸出 + ITaskbarList3 工作列進度"]
```

- **SHA-256 與 PE 標頭校驗（含暫時性重試）**：首次下載與更新元件時，驗證 GitHub Release 官方 SHA-256 雜湊值、Windows PE 執行檔標頭及 `ffprobe.exe` 完整性；雜湊清單抓取失敗時自動重試一次並記錄警告。
- **Windows 工作列原生進度（`ITaskbarList3`）**：直接透過 Win32 COM 介面在工作列圖示同步顯示平均下載進度、不確定狀態、暫停黃條與錯誤紅條。
- **並行安全批量自癒**：多個並行任務同時遭遇 `403`／`412`／`567` 或網站改版錯誤時，合併觸發單次 `yt-dlp -U`，完成後統一重試受影響任務，避免重複執行更新相互衝突。
- **原子性佇列持久化（`queue.json`）**：結束程式或佇列變更時以暫存檔原子替換寫入 `queue.json`；重啟後自動還原未完成任務並標記為「上次中斷（可重試或繼續）」，佇列清空時自動移除檔案。
- **Win32 Job Object 生命週期隔離**：下載與更新子行程皆掛載 `KILL_ON_JOB_CLOSE`，關閉主程式時確保所有子行程一併徹底清除，杜絕背景殘留與 PID 重用風險。
- **同資料夾單一執行個體保護**：透過具名 Mutex 避免同時在相同目錄雙開而相互覆寫 `bin/`、`settings.ini` 或 `queue.json`。
- **原生匿名管線與跨語系編碼修復**：改採 `std::io::pipe`（Win32 `CreatePipe`）逐行讀取原始位元組，優先以 UTF-8 解碼並於 Windows 自動回退 `CP_ACP`，徹底解決中文 Windows 輸出 Big5／CP950 字元引發 `yt-dlp.exe` `[Errno 22] Invalid argument` 的問題。
- **設定完全向下相容**：自 `v1.x` C# 與 `v2.0`／`v2.1` 升級至 `v2.2.0` 可直接沿用既有 `settings.ini`，無須重新設定。

---

<a id="常見問題"></a>
## ❓ 常見問題

<details>
<summary><b>Chrome / Edge 讀取瀏覽器 Cookies 失敗（DPAPI 解密錯誤或資料庫鎖定）怎麼辦？</b></summary>

新版 Chromium 瀏覽器啟用 App-Bound Encryption／DPAPI 保護，且執行期間會鎖定 Cookies 資料庫。建議改用 **`cookies.txt` 檔案匯入**：
1. 在瀏覽器安裝開源擴充功能（如 *Get cookies.txt LOCALLY*），登入目標網站後匯出 Netscape 格式的 `cookies.txt`。
2. 開啟本程式右上角「設定 → 驗證與 Cookies」，選取 **`cookies.txt`** 並按下「選擇檔案」匯入即可穩定解鎖高畫質與登入限定內容。
</details>

<details>
<summary><b>Bilibili 只能下載到 480p，或出現 412 錯誤？</b></summary>

B 站對未登入連線限制最高畫質為 480p，且偶爾觸發 412 風控。請先在 Chrome / Edge / Firefox / Brave 登入 Bilibili，**完全關閉該瀏覽器**後於「設定 → 驗證與 Cookies」選擇對應瀏覽器，或直接匯入 **`cookies.txt`**，即可解鎖 1080p+／4K 並降低 412 機率。
</details>

<details>
<summary><b>如何只下載影片中的某一段精彩片段？</b></summary>

在主介面選項列點擊開啟「**片段裁切**」，輸入起始與結束時間（支援 `HH:MM:SS`、`MM:SS` 或純秒數，留空代表從頭或到尾），加入佇列後即會透過 `--download-sections` 僅擷取指定區間。
</details>

<details>
<summary><b>下載速度太快佔滿頻寬，或需要透過代理伺服器連線怎麼設定？</b></summary>

開啟右上角「設定」，在「下載限速」選擇預設上限（如 `5M`、`10M`、`20M`），或於「代理伺服器 (`--proxy`)」填入 `http://127.0.0.1:7890`、`socks5://127.0.0.1:1080` 等位址即可套用至後續任務。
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
<summary><b>出現「請登入」或年齡限制提示？</b></summary>

請至右上角「設定 → 驗證與 Cookies」選擇已登入的瀏覽器（使用前需完全關閉瀏覽器），或改用 **`cookies.txt`** 檔案匯入。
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
├── LICENSE                             # MIT 開源授權
├── app.ico
├── assets/fonts/                       # 內嵌 Noto Sans TC Regular / Medium 與 OFL 授權
├── docs/images/                        # README 圖示與實機介面截圖
├── publish.cmd / publish.ps1           # 一鍵執行單元測試並編譯原生單一執行檔
├── .github/workflows/build-and-release.yml
└── src/
    ├── main.rs                         # 單實例保護、視窗還原與應用程式啟動
    ├── core/                           # 設定、佇列持久化、工作列進度、參數組裝、輸出解析、更新與安全啟動
    └── ui/                             # Material Design 3 色彩系統、緩動動畫、自繪元件
        └── app/                        # 模組化主介面（mod / queue / tasks / view_main / view_sheets）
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
- 推送版本標籤（例如 `git tag v2.2.0 && git push origin v2.2.0`）時，GitHub Actions 會自動執行測試、Clippy 靜態檢查、編譯並建立 Release，附上 `YT-Downloader.exe` 與 `SHA256SUMS.txt`。

---

<a id="版本紀錄"></a>
## 📋 版本紀錄

### v2.2.0
- 新增：擴充多平台支援，新增 **X (Twitter)**、**Twitch**、**Instagram**、**TikTok** 與 **Niconico** 網址辨識、M3 專屬色調徽章與剪貼簿媒體連結精準過濾（略過非影音首頁）
- 新增：支援 **1–3 個任務並行下載**（於設定面板調整），並補齊並行安全的批量 `yt-dlp -U` 自癒機制與 `停止全部 (N)` 操作
- 新增：**片段裁切**功能（`--download-sections` 指定起始／結束時間，支援 `HH:MM:SS`、`MM:SS` 或純秒數，並於任務卡片顯示裁切區間徽章）
- 新增：**`cookies.txt` 檔案匯入**（支援檔案對話框選取），解決新版 Chrome / Edge DPAPI 解密失敗與資料庫鎖定問題
- 新增：字幕細項開關（**包含自動生成字幕** `--write-auto-subs` 與 **同時保留外掛 `.srt` 字幕檔**，關閉時自動附加 `--compat-options no-keep-subs`）
- 新增：**下載限速**預設選項（`--limit-rate`）與 **代理伺服器**設定（`--proxy`）
- 新增：**原子性佇列持久化**（`queue.json`），程式關閉時自動保存未完成任務，重啟後可一鍵繼續或重試
- 新增：**Windows 工作列原生進度條**（COM `ITaskbarList3`），即時反映並行平均進度、不確定狀態、暫停與錯誤狀態
- 新增：啟動時背景靜默檢查 **GitHub Releases 新版本**（支援 `settings` 手動檢查與主介面更新提醒膠囊）
- 改進：執行記錄面板加入**關鍵字即時搜尋**、**自動捲底**切換與緩衝修訂版快取（`snapshot_if_changed`），大量日誌依然流暢
- 改進：完成之任務卡片支援**雙擊開啟檔案**；所有圖示按鈕補齊 Material Design 3 工具提示（`m3_tooltip`）
- 改進：將原本單一龐大的 `src/ui/app.rs` 模組化拆分為 `src/ui/app/{mod,queue,tasks,view_main,view_sheets}.rs`，並強化 Bootstrap 雜湊清單抓取的單次自動重試與錯誤記錄
- 改進：新增 **MIT** [`LICENSE`](LICENSE) 授權檔，並將 GitHub Actions 升級至 Node.js 24 原生版本（`checkout@v7`、`upload-artifact@v7`、`action-gh-release@v3`）

<details>
<summary>檢視歷史版本紀錄 (v1.0.0 – v2.1.0)</summary>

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

</details>

---

<a id="注意事項"></a>
## ⚠️ 注意事項

請只下載你有權下載的內容，並遵守各平台服務條款與著作權規定。本工具僅提供本機圖形介面，不託管或散佈任何影音內容。

---

<a id="授權與致謝"></a>
## 📄 授權與致謝

本專案以 **MIT 授權條款**釋出（詳見 [`LICENSE`](LICENSE)）。本工具僅提供圖形介面，核心下載能力、轉檔引擎、介面框架與字體圖示皆感謝以下開源專案：

| 專案 | 用途 |
| :--- | :--- |
| [yt-dlp](https://github.com/yt-dlp/yt-dlp) | 影音資訊解析與下載核心引擎 |
| [FFmpeg](https://ffmpeg.org/) | 影音串流合併、字幕封裝與 MP3 轉檔 |
| [Deno](https://deno.com/) | JavaScript 執行環境支援 |
| [iced](https://github.com/iced-rs/iced) | Rust 跨平台原生 GUI 框架（`0.14`） |
| [Noto Sans TC](https://github.com/notofonts/noto-cjk) | 內嵌繁體中文無襯線字體（SIL Open Font License 1.1，見 [`assets/fonts/OFL-LICENSE.txt`](assets/fonts/OFL-LICENSE.txt)） |
| [Material Symbols Rounded](https://fonts.google.com/icons) | 內嵌 24×24 向量 SVG 介面圖示路徑 |
