# YouTube Video Downloader

免安裝的 YouTube 下載工具，是 [yt-dlp](https://github.com/yt-dlp/yt-dlp) 的圖形介面。單一 exe，雙擊即用。

## 功能

- **MP4 影片**：最高畫質（4K / 8K，視影片而定）或指定 2160p、1440p、1080p、720p、480p、360p
- **MP3 音訊**：最佳 VBR 或 320K、256K、192K、128K，自動嵌入封面與標籤
- 下載佇列：可一次貼多個連結、拖曳連結進視窗、下載整個播放清單
- 相容模式：H.264 + AAC（最高 1080p），任何播放器都能播
- 進度、速度、剩餘時間即時顯示，可中途停止與重試
- 支援 Cookies 來源（Chrome / Edge / Firefox / Brave），處理登入或年齡限制影片
- 免安裝，所有元件都放在 exe 旁的 `bin` 資料夾，整個資料夾可直接帶著走

## 使用方式

1. 從 [Releases](../../releases) 下載 `YT-Downloader.exe`，放在任何資料夾。
2. 雙擊執行。第一次會自動下載 yt-dlp、ffmpeg、deno 到 `bin`（約 250 MB，只需一次）。
3. 貼上網址，按 Enter 加入佇列，會自動開始下載。檔案預設存在 `Downloads` 資料夾。

需求：Windows 10 / 11（內建 .NET Framework 4.x）。

## 自行編譯

在 Windows 上雙擊 `build.bat`，會使用系統內建的 C# 編譯器產生 `YT-Downloader.exe`，不需要安裝任何東西。

## 常見問題

- **最高畫質的 MP4 在某些播放器沒有畫面**：4K 以上通常是 VP9 / AV1 編碼，請改用 VLC 或 PotPlayer，或勾選「相容模式」。
- **出現「請登入」或年齡限制**：到「設定 → Cookies 來源」選你平常登入 YouTube 的瀏覽器，並先關閉該瀏覽器。
- **下載突然失敗**：YouTube 常改版，到「設定 → 更新 yt-dlp」。
- **SmartScreen 警告**：程式沒有數位簽章，選「其他資訊 → 仍要執行」。

## 注意

請只下載你有權下載的內容，並遵守 YouTube 服務條款與著作權規定。

## 授權與致謝

本專案只提供圖形介面，實際下載由 [yt-dlp](https://github.com/yt-dlp/yt-dlp)、[FFmpeg](https://ffmpeg.org/)、[Deno](https://deno.com/) 完成，皆為各自的開源專案。
