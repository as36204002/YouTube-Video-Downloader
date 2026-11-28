using System.Text;

namespace YtDownloader.Core;

public enum MediaFormat
{
    Mp4 = 0,
    Mp3 = 1
}

public static class QualityPresets
{
    public static readonly string[] VideoLabels = ["最高", "2160p", "1440p", "1080p", "720p", "480p", "360p"];
    public static readonly int[] VideoHeights = [0, 2160, 1440, 1080, 720, 480, 360];

    public static readonly string[] AudioLabels = ["最佳", "320K", "256K", "192K", "128K"];
    public static readonly string[] AudioBitrates = ["0", "320K", "256K", "192K", "128K"];

    public const string CookiesNone = "不使用";
    public static readonly string[] CookieSources = [CookiesNone, "chrome", "edge", "firefox", "brave"];

    public static int ClampVideoIndex(int index) =>
        Math.Clamp(index, 0, VideoLabels.Length - 1);

    public static int ClampAudioIndex(int index) =>
        Math.Clamp(index, 0, AudioLabels.Length - 1);

    public static string SanitizeCookies(string? value)
    {
        if (string.IsNullOrWhiteSpace(value))
        {
            return CookiesNone;
        }

        string trimmed = value.Trim();
        foreach (string allowed in CookieSources)
        {
            if (string.Equals(allowed, trimmed, StringComparison.OrdinalIgnoreCase))
            {
                return allowed;
            }
        }

        return CookiesNone;
    }
}

public sealed class AppSettings
{
    public string SaveDirectory { get; set; } = string.Empty;
    public MediaFormat Format { get; set; } = MediaFormat.Mp4;
    public int VideoQualityIndex { get; set; }
    public int AudioQualityIndex { get; set; }
    public bool CompatMode { get; set; }
    public bool DownloadPlaylist { get; set; }
    public string CookiesSource { get; set; } = QualityPresets.CookiesNone;
    public bool EmbedSubtitles { get; set; }
    public bool AutoUpdate { get; set; } = true;
    public long LastUpdateCheckUtcTicks { get; set; }

    public int? WindowWidth { get; set; }
    public int? WindowHeight { get; set; }
    public int? WindowX { get; set; }
    public int? WindowY { get; set; }
}

/// <summary>
/// 讀寫免安裝設定檔 settings.ini，與既有版本格式 100% 相容，並採用暫存檔原子替換寫入。
/// </summary>
public static class SettingsStore
{
    private static readonly UTF8Encoding Utf8NoBom = new(encoderShouldEmitUTF8Identifier: false);

    public static AppSettings Load(string settingsPath, string defaultDownloadDirectory, Action<string>? onError = null)
    {
        var map = new Dictionary<string, string>(StringComparer.OrdinalIgnoreCase);

        try
        {
            if (File.Exists(settingsPath))
            {
                foreach (string line in File.ReadAllLines(settingsPath, Encoding.UTF8))
                {
                    int sep = line.IndexOf('=');
                    if (sep > 0)
                    {
                        string key = line[..sep].Trim();
                        string val = line[(sep + 1)..].Trim();
                        if (key.Length > 0)
                        {
                            map[key] = val;
                        }
                    }
                }
            }
        }
        catch (Exception ex) when (ex is IOException or UnauthorizedAccessException)
        {
            onError?.Invoke($"讀取設定檔失敗（改用預設值）：{ex.Message}");
        }

        string rawDir = GetString(map, "dir", defaultDownloadDirectory);
        string? settingsDirectory = Path.GetDirectoryName(Path.GetFullPath(settingsPath));
        string safeDir = SanitizeDirectory(rawDir, defaultDownloadDirectory, settingsDirectory);

        var settings = new AppSettings
        {
            SaveDirectory = safeDir,
            Format = GetString(map, "fmt", "0") == "1" ? MediaFormat.Mp3 : MediaFormat.Mp4,
            VideoQualityIndex = QualityPresets.ClampVideoIndex(GetInt(map, "qv", 0)),
            AudioQualityIndex = QualityPresets.ClampAudioIndex(GetInt(map, "qa", 0)),
            CompatMode = GetString(map, "compat", "0") == "1",
            DownloadPlaylist = GetString(map, "playlist", "0") == "1",
            CookiesSource = QualityPresets.SanitizeCookies(GetString(map, "cookies", QualityPresets.CookiesNone)),
            EmbedSubtitles = GetString(map, "subs", "0") == "1",
            AutoUpdate = GetString(map, "autoupdate", "1") == "1",
            LastUpdateCheckUtcTicks = GetLong(map, "lastcheck", 0),
            WindowWidth = GetNullableInt(map, "w"),
            WindowHeight = GetNullableInt(map, "h"),
            WindowX = GetNullableInt(map, "x"),
            WindowY = GetNullableInt(map, "y")
        };

        return settings;
    }

    public static void Save(string settingsPath, AppSettings settings, Action<string>? onError = null)
    {
        var sb = new StringBuilder();
        sb.AppendLine("dir=" + SanitizeSingleLine(settings.SaveDirectory));
        sb.AppendLine("fmt=" + (settings.Format == MediaFormat.Mp3 ? "1" : "0"));
        sb.AppendLine("qv=" + QualityPresets.ClampVideoIndex(settings.VideoQualityIndex));
        sb.AppendLine("qa=" + QualityPresets.ClampAudioIndex(settings.AudioQualityIndex));
        sb.AppendLine("compat=" + (settings.CompatMode ? "1" : "0"));
        sb.AppendLine("playlist=" + (settings.DownloadPlaylist ? "1" : "0"));
        sb.AppendLine("cookies=" + QualityPresets.SanitizeCookies(settings.CookiesSource));
        sb.AppendLine("subs=" + (settings.EmbedSubtitles ? "1" : "0"));
        sb.AppendLine("autoupdate=" + (settings.AutoUpdate ? "1" : "0"));
        sb.AppendLine("lastcheck=" + settings.LastUpdateCheckUtcTicks);

        if (settings.WindowWidth.HasValue) sb.AppendLine("w=" + settings.WindowWidth.Value);
        if (settings.WindowHeight.HasValue) sb.AppendLine("h=" + settings.WindowHeight.Value);
        if (settings.WindowX.HasValue) sb.AppendLine("x=" + settings.WindowX.Value);
        if (settings.WindowY.HasValue) sb.AppendLine("y=" + settings.WindowY.Value);

        string tempPath = settingsPath + $".{Guid.NewGuid():N}.tmp";
        try
        {
            string? dir = Path.GetDirectoryName(settingsPath);
            if (!string.IsNullOrEmpty(dir))
            {
                Directory.CreateDirectory(dir);
            }

            File.WriteAllText(tempPath, sb.ToString(), Utf8NoBom);
            File.Move(tempPath, settingsPath, overwrite: true);
        }
        catch (Exception ex) when (ex is IOException or UnauthorizedAccessException)
        {
            onError?.Invoke($"寫入設定檔失敗：{ex.Message}");
            TryDeleteSilent(tempPath);
        }
    }

    private static string SanitizeDirectory(string candidate, string fallback, string? baseDirectory)
    {
        if (string.IsNullOrWhiteSpace(candidate))
        {
            return fallback;
        }

        string cleaned = SanitizeSingleLine(candidate);
        if (cleaned.IndexOfAny(Path.GetInvalidPathChars()) >= 0)
        {
            return fallback;
        }

        try
        {
            if (!Path.IsPathRooted(cleaned) && !string.IsNullOrEmpty(baseDirectory))
            {
                return Path.GetFullPath(cleaned, baseDirectory);
            }

            return Path.GetFullPath(cleaned);
        }
        catch (Exception ex) when (ex is ArgumentException or NotSupportedException or PathTooLongException)
        {
            return fallback;
        }
    }

    private static string SanitizeSingleLine(string value) =>
        value.Replace("\r", string.Empty).Replace("\n", string.Empty).Trim();

    private static string GetString(Dictionary<string, string> map, string key, string fallback) =>
        map.TryGetValue(key, out string? value) ? value : fallback;

    private static int GetInt(Dictionary<string, string> map, string key, int fallback) =>
        map.TryGetValue(key, out string? value) && int.TryParse(value, out int parsed) ? parsed : fallback;

    private static int? GetNullableInt(Dictionary<string, string> map, string key) =>
        map.TryGetValue(key, out string? value) && int.TryParse(value, out int parsed) ? parsed : null;

    private static long GetLong(Dictionary<string, string> map, string key, long fallback) =>
        map.TryGetValue(key, out string? value) && long.TryParse(value, out long parsed) ? parsed : fallback;

    private static void TryDeleteSilent(string path)
    {
        try
        {
            if (File.Exists(path))
            {
                File.Delete(path);
            }
        }
        catch (IOException)
        {
        }
        catch (UnauthorizedAccessException)
        {
        }
    }
}
