namespace YtDownloader.Core;

public enum JobState
{
    Pending = 0,
    Downloading = 1,
    Completed = 2,
    Failed = 3,
    Stopped = 4,
    UpdatingTool = 5
}

public sealed class DownloadJob
{
    public DownloadJob(
        string url,
        string outputDirectory,
        MediaFormat format,
        string qualityLabel,
        int maxVideoHeight,
        string audioBitrate,
        bool compatMode,
        bool downloadPlaylist,
        bool embedSubtitles,
        string cookiesSource)
    {
        Url = url;
        OutputDirectory = outputDirectory;
        Format = format;
        QualityLabel = qualityLabel;
        MaxVideoHeight = maxVideoHeight;
        AudioBitrate = audioBitrate;
        CompatMode = compatMode && format == MediaFormat.Mp4;
        DownloadPlaylist = downloadPlaylist;
        EmbedSubtitles = embedSubtitles && format == MediaFormat.Mp4;
        CookiesSource = cookiesSource;
    }

    public string Url { get; }
    public string OutputDirectory { get; }
    public MediaFormat Format { get; }
    public string QualityLabel { get; }
    public int MaxVideoHeight { get; }
    public string AudioBitrate { get; }
    public bool CompatMode { get; }
    public bool DownloadPlaylist { get; }
    public bool EmbedSubtitles { get; }
    public string CookiesSource { get; }

    public bool IsMp3 => Format == MediaFormat.Mp3;

    public string? Title { get; set; }
    public string? FinalPath { get; set; }
    public string? LastError { get; set; }

    public JobState State { get; set; } = JobState.Pending;
    public double Progress { get; set; }
    public string StatusText { get; set; } = string.Empty;

    public bool StopRequested { get; set; }
    public bool Removed { get; set; }
    public bool SelfHealAttempted { get; set; }
    public int RunId { get; private set; }

    // 解析進度用的內部階段狀態
    public int Stage { get; set; }
    public int ItemIndex { get; set; } = 1;
    public int ItemTotal { get; set; } = 1;
    public bool InAuxiliaryFile { get; set; }
    public bool HasPrintedTitle { get; set; }
    public bool HasPrintedPath { get; set; }
    public long LastRedrawTimestampMs { get; set; } = -1000;

    public string DisplayTitle => string.IsNullOrEmpty(Title) ? Url : Title;

    public int EffectiveMaxVideoHeight => CompatMode
        ? (MaxVideoHeight > 0 ? Math.Min(MaxVideoHeight, 1080) : 1080)
        : MaxVideoHeight;

    public string FormatBadge
    {
        get
        {
            if (IsMp3)
            {
                return "MP3 · " + QualityLabel;
            }

            if (CompatMode)
            {
                return $"MP4 · {EffectiveMaxVideoHeight}p 相容";
            }

            return "MP4 · " + QualityLabel;
        }
    }

    public bool IsActive => State is JobState.Downloading or JobState.UpdatingTool;
    public bool IsDuplicateCandidate => State is JobState.Pending or JobState.Downloading or JobState.UpdatingTool or JobState.Stopped;

    public void ResetForRun()
    {
        RunId++;
        State = JobState.Downloading;
        Progress = 0;
        StatusText = "解析中…";
        LastError = null;
        StopRequested = false;
        Stage = 0;
        ItemIndex = 1;
        ItemTotal = 1;
        InAuxiliaryFile = false;
        HasPrintedTitle = false;
        HasPrintedPath = false;
        LastRedrawTimestampMs = -1000;
    }

    public void ResetForRetry()
    {
        State = JobState.Pending;
        Progress = 0;
        StatusText = string.Empty;
        LastError = null;
        StopRequested = false;
        SelfHealAttempted = false;
    }
}
