using System.Globalization;
using System.Text.Json;
using System.Text.RegularExpressions;

namespace YtDownloader.Core;

public readonly record struct OutputParseResult(bool ShouldRedraw, bool ShouldUpdateTitle);

public static partial class YtDlpOutputParser
{
    public const int ProgressRedrawThrottleMs = 120;

    private static readonly HashSet<string> AuxiliaryExtensions = new(StringComparer.OrdinalIgnoreCase)
    {
        ".vtt", ".srt", ".ass", ".ssa", ".lrc", ".ttml", ".srv1", ".srv2", ".srv3", ".json3", ".sbv",
        ".jpg", ".jpeg", ".webp", ".png", ".json", ".description"
    };

    [GeneratedRegex(@"^\[download\]\s+(\d+(?:\.\d+)?)%(?:\s+of\s+~?\s*(\S+))?(?:\s+at\s+(\S+))?(?:\s+ETA\s+(\S+))?", RegexOptions.CultureInvariant)]
    private static partial Regex ProgressPattern();

    [GeneratedRegex(@"Downloading (?:item|video) (\d+) of (\d+)", RegexOptions.CultureInvariant)]
    private static partial Regex PlaylistItemPattern();

    [GeneratedRegex(@"^\[download\] Destination: (.+)$", RegexOptions.CultureInvariant)]
    private static partial Regex DestinationPattern();

    [GeneratedRegex(@"^\[Merger\] Merging formats into ""(.+)""$", RegexOptions.CultureInvariant)]
    private static partial Regex MergerPattern();

    [GeneratedRegex(@"^\[ExtractAudio\] Destination: (.+)$", RegexOptions.CultureInvariant)]
    private static partial Regex ExtractAudioPattern();

    [GeneratedRegex(@"^\[download\] (.+) has already been downloaded", RegexOptions.CultureInvariant)]
    private static partial Regex AlreadyDownloadedPattern();

    [GeneratedRegex(@"\s*\[[\w\-]{6,}\](?:\.f\w+)?$", RegexOptions.CultureInvariant)]
    private static partial Regex TrailingVideoIdPattern();

    public static OutputParseResult ParseLine(DownloadJob job, string line, long elapsedMs)
    {
        ArgumentNullException.ThrowIfNull(job);
        if (job.Removed || job.StopRequested || job.State != JobState.Downloading || string.IsNullOrEmpty(line))
        {
            return default;
        }

        if (line.StartsWith(YtDlpCommandBuilder.TitlePrintPrefix, StringComparison.Ordinal))
        {
            string? title = UnescapeJsonString(line[YtDlpCommandBuilder.TitlePrintPrefix.Length..]);
            if (!string.IsNullOrEmpty(title))
            {
                job.Title = title.Replace("\r", " ").Replace("\n", " ").Trim();
                job.HasPrintedTitle = true;
                return new OutputParseResult(ShouldRedraw: true, ShouldUpdateTitle: false);
            }

            return default;
        }

        if (line.StartsWith(YtDlpCommandBuilder.PathPrintPrefix, StringComparison.Ordinal))
        {
            string? filePath = UnescapeJsonString(line[YtDlpCommandBuilder.PathPrintPrefix.Length..]);
            if (!string.IsNullOrEmpty(filePath))
            {
                job.FinalPath = filePath;
                job.HasPrintedPath = true;
                return new OutputParseResult(ShouldRedraw: true, ShouldUpdateTitle: false);
            }

            return default;
        }

        Match match = ProgressPattern().Match(line);
        if (match.Success)
        {
            if (job.InAuxiliaryFile)
            {
                return default;
            }

            if (!double.TryParse(match.Groups[1].Value, NumberStyles.Float, CultureInfo.InvariantCulture, out double pct))
            {
                return default;
            }

            pct = Math.Clamp(pct, 0.0, 100.0);
            int expectedStages = job.IsMp3 ? 1 : 2;
            int currentStage = Math.Clamp(job.Stage, 1, expectedStages);
            double innerProgress = ((currentStage - 1) + pct / 100.0) / expectedStages;
            double overallProgress = ((job.ItemIndex - 1) + innerProgress) / Math.Max(1, job.ItemTotal);
            job.Progress = Math.Clamp(overallProgress, 0.0, 0.99);

            string speed = match.Groups[3].Success ? match.Groups[3].Value : string.Empty;
            string eta = match.Groups[4].Success ? match.Groups[4].Value : string.Empty;

            string status = $"{(int)(job.Progress * 100)}%";
            if (job.ItemTotal > 1)
            {
                status = $"{job.ItemIndex}/{job.ItemTotal}  {status}";
            }

            if (speed.Length > 0)
            {
                status += "  " + speed;
            }

            if (eta.Length > 0 && !eta.StartsWith("Unknown", StringComparison.OrdinalIgnoreCase))
            {
                status += "  " + eta;
            }

            job.StatusText = status;

            if (elapsedMs - job.LastRedrawTimestampMs >= ProgressRedrawThrottleMs)
            {
                job.LastRedrawTimestampMs = elapsedMs;
                return new OutputParseResult(ShouldRedraw: true, ShouldUpdateTitle: true);
            }

            return default;
        }

        match = PlaylistItemPattern().Match(line);
        if (match.Success &&
            int.TryParse(match.Groups[1].Value, NumberStyles.Integer, CultureInfo.InvariantCulture, out int itemIdx) &&
            int.TryParse(match.Groups[2].Value, NumberStyles.Integer, CultureInfo.InvariantCulture, out int itemTotal) &&
            itemIdx >= 1 && itemTotal >= 1)
        {
            job.ItemIndex = itemIdx;
            job.ItemTotal = itemTotal;
            job.Stage = 0;
            job.InAuxiliaryFile = false;
            job.HasPrintedTitle = false;
            job.HasPrintedPath = false;
            return new OutputParseResult(ShouldRedraw: true, ShouldUpdateTitle: false);
        }

        match = DestinationPattern().Match(line);
        if (match.Success)
        {
            string path = match.Groups[1].Value.Trim();
            job.InAuxiliaryFile = IsAuxiliaryFile(path);
            if (job.InAuxiliaryFile)
            {
                return default;
            }

            job.Stage++;
            if (job.Stage == 1 && !job.HasPrintedTitle)
            {
                job.Title = SafeTitleFromPath(path);
            }

            if (!job.HasPrintedPath)
            {
                job.FinalPath = path;
            }

            return new OutputParseResult(ShouldRedraw: true, ShouldUpdateTitle: false);
        }

        match = MergerPattern().Match(line);
        if (match.Success)
        {
            if (!job.HasPrintedPath)
            {
                job.FinalPath = match.Groups[1].Value;
            }

            job.StatusText = "合併影音…";
            return new OutputParseResult(ShouldRedraw: true, ShouldUpdateTitle: false);
        }

        match = ExtractAudioPattern().Match(line);
        if (match.Success)
        {
            if (!job.HasPrintedPath)
            {
                job.FinalPath = match.Groups[1].Value;
            }

            job.StatusText = "轉換 MP3…";
            return new OutputParseResult(ShouldRedraw: true, ShouldUpdateTitle: false);
        }

        match = AlreadyDownloadedPattern().Match(line);
        if (match.Success)
        {
            string path = match.Groups[1].Value.Trim();
            if (IsAuxiliaryFile(path))
            {
                return default;
            }

            if (!job.HasPrintedPath)
            {
                job.FinalPath = path;
            }

            if (string.IsNullOrEmpty(job.Title))
            {
                job.Title = SafeTitleFromPath(path);
            }

            return new OutputParseResult(ShouldRedraw: true, ShouldUpdateTitle: false);
        }

        if (line.StartsWith("[EmbedThumbnail]", StringComparison.Ordinal) ||
            line.StartsWith("[Metadata]", StringComparison.Ordinal))
        {
            job.StatusText = "寫入封面與標籤…";
            return new OutputParseResult(ShouldRedraw: true, ShouldUpdateTitle: false);
        }

        if (line.StartsWith("ERROR:", StringComparison.Ordinal))
        {
            job.LastError = line[6..].Trim();
        }

        return default;
    }

    public static string? UnescapeJsonString(string? raw)
    {
        if (string.IsNullOrWhiteSpace(raw))
        {
            return null;
        }

        string trimmed = raw.Trim();
        if (trimmed is "null" or "NA" || trimmed.Length < 2 || trimmed[0] != '"')
        {
            return null;
        }

        try
        {
            return JsonSerializer.Deserialize<string>(trimmed);
        }
        catch (JsonException)
        {
            return null;
        }
    }

    public static bool IsAuxiliaryFile(string? path)
    {
        if (string.IsNullOrWhiteSpace(path))
        {
            return false;
        }

        try
        {
            string ext = Path.GetExtension(path);
            return !string.IsNullOrEmpty(ext) && AuxiliaryExtensions.Contains(ext);
        }
        catch (ArgumentException)
        {
            return false;
        }
    }

    public static string SafeTitleFromPath(string path)
    {
        try
        {
            string name = Path.GetFileNameWithoutExtension(path);
            return TrailingVideoIdPattern().Replace(name, string.Empty);
        }
        catch (ArgumentException)
        {
            return path;
        }
    }

    public static string? FormatFriendlyError(string? error)
    {
        if (string.IsNullOrWhiteSpace(error))
        {
            return null;
        }

        string lower = error.ToLowerInvariant();
        if (lower.Contains("sign in", StringComparison.Ordinal) || lower.Contains("not a bot", StringComparison.Ordinal))
            return "需要登入驗證（設定 → Cookies）";
        if (lower.Contains("private video", StringComparison.Ordinal))
            return "這是私人影片";
        if (lower.Contains("unavailable", StringComparison.Ordinal) || lower.Contains("not available", StringComparison.Ordinal))
            return "影片無法使用";
        if (lower.Contains("unsupported url", StringComparison.Ordinal))
            return "不支援的網址";
        if (lower.Contains("403", StringComparison.Ordinal))
            return "被拒絕 (403)，請更新 yt-dlp";
        if (lower.Contains("ffmpeg", StringComparison.Ordinal))
            return "ffmpeg 發生錯誤";
        if (lower.Contains("urlopen", StringComparison.Ordinal) ||
            lower.Contains("timed out", StringComparison.Ordinal) ||
            lower.Contains("getaddrinfo", StringComparison.Ordinal))
            return "網路連線錯誤";

        return error.Length > 36 ? error[..36] + "…" : error;
    }

    public static bool NeedsToolUpdate(string? error)
    {
        if (string.IsNullOrWhiteSpace(error))
        {
            return false;
        }

        string lower = error.ToLowerInvariant();
        return lower.Contains("403", StringComparison.Ordinal) ||
               lower.Contains("unable to extract", StringComparison.Ordinal) ||
               lower.Contains("nsig", StringComparison.Ordinal) ||
               lower.Contains("player response", StringComparison.Ordinal) ||
               lower.Contains("no video formats", StringComparison.Ordinal);
    }
}
