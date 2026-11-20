namespace YtDownloader.Core;

/// <summary>
/// 管理免安裝（Portable）架構下，相對於執行檔所在目錄的所有路徑。
/// 使用 <see cref="AppContext.BaseDirectory"/> 確保在 .NET 單檔發佈（PublishSingleFile）時仍指向實際 .exe 旁邊。
/// </summary>
public sealed class AppPaths
{
    public AppPaths(string? baseDirectory = null)
    {
        AppDirectory = Path.GetFullPath(
            string.IsNullOrWhiteSpace(baseDirectory) ? AppContext.BaseDirectory : baseDirectory)
            .TrimEnd(Path.DirectorySeparatorChar, Path.AltDirectorySeparatorChar);

        BinDirectory = Path.Combine(AppDirectory, "bin");
        YtDlpPath = Path.Combine(BinDirectory, "yt-dlp.exe");
        FfmpegPath = Path.Combine(BinDirectory, "ffmpeg.exe");
        FfprobePath = Path.Combine(BinDirectory, "ffprobe.exe");
        DenoPath = Path.Combine(BinDirectory, "deno.exe");
        SettingsPath = Path.Combine(AppDirectory, "settings.ini");
        DefaultDownloadDirectory = Path.Combine(AppDirectory, "Downloads");
    }

    public string AppDirectory { get; }
    public string BinDirectory { get; }
    public string YtDlpPath { get; }
    public string FfmpegPath { get; }
    public string FfprobePath { get; }
    public string DenoPath { get; }
    public string SettingsPath { get; }
    public string DefaultDownloadDirectory { get; }

    public bool AreAllToolsPresent() =>
        File.Exists(YtDlpPath) &&
        File.Exists(FfmpegPath) &&
        File.Exists(FfprobePath) &&
        File.Exists(DenoPath);

    /// <summary>
    /// 測試程式目錄是否可寫入（免安裝程式若放在 Program Files 等唯讀目錄會無法存放 bin 與設定）。
    /// </summary>
    public bool TryCheckWritable(out string? errorMessage)
    {
        string probePath = Path.Combine(AppDirectory, $".write-test-{Guid.NewGuid():N}.tmp");
        try
        {
            Directory.CreateDirectory(AppDirectory);
            using (File.Create(probePath, 1, FileOptions.DeleteOnClose))
            {
            }

            errorMessage = null;
            return true;
        }
        catch (Exception ex) when (ex is UnauthorizedAccessException or IOException)
        {
            errorMessage = $"程式所在資料夾無法寫入：\n{AppDirectory}\n\n請將整個資料夾移到桌面、文件或非系統磁碟後再執行。\n({ex.Message})";
            return false;
        }
    }
}
