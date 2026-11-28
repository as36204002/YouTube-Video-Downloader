using System.Diagnostics;

namespace YtDownloader.Core;

/// <summary>
/// 安全開啟媒體檔案與檔案總管，明確設定 UseShellExecute 並以副檔名白名單防止誤執行非媒體檔。
/// </summary>
public static class ShellLauncher
{
    private static readonly HashSet<string> SafeMediaExtensions = new(StringComparer.OrdinalIgnoreCase)
    {
        ".mp4", ".mkv", ".webm", ".mov", ".avi", ".m4v",
        ".mp3", ".m4a", ".opus", ".ogg", ".flac", ".wav", ".aac", ".wma"
    };

    internal static bool IsSafeMediaExtension(string? filePath)
    {
        if (string.IsNullOrWhiteSpace(filePath))
        {
            return false;
        }

        try
        {
            string ext = Path.GetExtension(filePath);
            return !string.IsNullOrEmpty(ext) && SafeMediaExtensions.Contains(ext);
        }
        catch (ArgumentException)
        {
            return false;
        }
    }

    public static void OpenMediaFileOrLocation(string? filePath, string fallbackDirectory)
    {
        if (!string.IsNullOrEmpty(filePath) && File.Exists(filePath))
        {
            if (IsSafeMediaExtension(filePath))
            {
                using var _ = Process.Start(new ProcessStartInfo(filePath) { UseShellExecute = true });
                return;
            }

            SelectFileInExplorer(filePath, fallbackDirectory);
            return;
        }

        OpenDirectory(fallbackDirectory);
    }

    public static void SelectFileInExplorer(string? filePath, string fallbackDirectory)
    {
        if (!string.IsNullOrEmpty(filePath) && File.Exists(filePath))
        {
            string fullPath = Path.GetFullPath(filePath);
            using var _ = Process.Start(new ProcessStartInfo("explorer.exe", $"/select,\"{fullPath}\"")
            {
                UseShellExecute = false
            });
            return;
        }

        OpenDirectory(fallbackDirectory);
    }

    public static void OpenDirectory(string directory)
    {
        if (!Directory.Exists(directory))
        {
            Directory.CreateDirectory(directory);
        }

        using var _ = Process.Start(new ProcessStartInfo(directory) { UseShellExecute = true });
    }
}
