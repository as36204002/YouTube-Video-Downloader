using YtDownloader.Core;

namespace YtDownloader.Tests;

public sealed class YtDlpOutputParserTests
{
    private static DownloadJob CreateJob(MediaFormat format = MediaFormat.Mp4) => new(
        url: "https://youtu.be/test1234",
        outputDirectory: @"D:\Downloads",
        format: format,
        qualityLabel: format == MediaFormat.Mp4 ? "1080p" : "320K",
        maxVideoHeight: 1080,
        audioBitrate: "320K",
        compatMode: false,
        downloadPlaylist: false,
        embedSubtitles: false,
        cookiesSource: QualityPresets.CookiesNone);

    [Fact]
    public void ParseLine_UnescapesUnicodeAndEmojiFromJsonPrintTags()
    {
        DownloadJob job = CreateJob();
        job.ResetForRun();

        OutputParseResult r1 = YtDlpOutputParser.ParseLine(
            job,
            YtDlpCommandBuilder.TitlePrintPrefix + "\"\\u4e2d\\u6587\\u6a19\\u984c \\uD83D\\uDE00\\nLine2\"",
            elapsedMs: 100);

        Assert.True(r1.ShouldRedraw);
        Assert.Equal("中文標題 😀 Line2", job.Title);
        Assert.True(job.HasPrintedTitle);

        OutputParseResult r2 = YtDlpOutputParser.ParseLine(
            job,
            YtDlpCommandBuilder.PathPrintPrefix + "\"D:\\\\Downloads\\\\\\u65e5\\u672c\\u8a9e.mp4\"",
            elapsedMs: 200);

        Assert.True(r2.ShouldRedraw);
        Assert.Equal(@"D:\Downloads\日本語.mp4", job.FinalPath);
        Assert.True(job.HasPrintedPath);
    }

    [Fact]
    public void ParseLine_IgnoresAuxiliarySubtitleDownloadsForStageAndProgress()
    {
        DownloadJob job = CreateJob(MediaFormat.Mp4);
        job.ResetForRun();

        YtDlpOutputParser.ParseLine(job, @"[download] Destination: D:\Downloads\video [abc12345].zh-Hant.vtt", 100);
        Assert.True(job.InAuxiliaryFile);
        Assert.Equal(0, job.Stage);

        YtDlpOutputParser.ParseLine(job, "[download]  50.0% of 10.00KiB at 500KiB/s ETA 00:00", 300);
        Assert.Equal(0, job.Progress);

        YtDlpOutputParser.ParseLine(job, @"[download] Destination: D:\Downloads\video [abc12345].f137.mp4", 400);
        Assert.False(job.InAuxiliaryFile);
        Assert.Equal(1, job.Stage);

        OutputParseResult prog = YtDlpOutputParser.ParseLine(job, "[download]  50.0% of 100.00MiB at 5.20MiB/s ETA 00:10", 600);
        Assert.True(prog.ShouldRedraw);
        Assert.True(prog.ShouldUpdateTitle);
        Assert.Equal(0.25, job.Progress, precision: 3);
        Assert.Contains("25%", job.StatusText);
        Assert.Contains("5.20MiB/s", job.StatusText);
        Assert.Contains("00:10", job.StatusText);
    }

    [Fact]
    public void ParseLine_HandlesPlaylistProgressAndStageReset()
    {
        DownloadJob job = CreateJob(MediaFormat.Mp3);
        job.ResetForRun();

        YtDlpOutputParser.ParseLine(job, "[download] Downloading item 2 of 4", 100);
        Assert.Equal(2, job.ItemIndex);
        Assert.Equal(4, job.ItemTotal);

        YtDlpOutputParser.ParseLine(job, @"[download] Destination: D:\Downloads\track2 [xyz98765].webm", 200);
        YtDlpOutputParser.ParseLine(job, "[download] 100.0% of 5.00MiB at 2.00MiB/s ETA 00:00", 500);

        // 第 2/4 首完成 => (1 + 1.0) / 4 = 0.50
        Assert.Equal(0.50, job.Progress, precision: 3);
        Assert.StartsWith("2/4  50%", job.StatusText);
    }

    [Fact]
    public void ParseLine_DoesNotThrowOnMalformedHugeNumbers()
    {
        DownloadJob job = CreateJob();
        job.ResetForRun();

        YtDlpOutputParser.ParseLine(job, "[download] Downloading item 99999999999999999999 of 99999999999999999999", 100);
        Assert.Equal(1, job.ItemIndex);
        Assert.Equal(1, job.ItemTotal);
    }

    [Theory]
    [InlineData("HTTP Error 403: Forbidden", true, "被拒絕 (403)，請更新 yt-dlp")]
    [InlineData("Sign in to confirm you're not a bot", false, "需要登入驗證（設定 → Cookies）")]
    [InlineData("Private video. Sign in if you've been granted access", false, "需要登入驗證（設定 → Cookies）")]
    [InlineData("Private video", false, "這是私人影片")]
    [InlineData("ERROR: unable to extract nsig", true, "ERROR: unable to extract nsig")]
    public void FriendlyErrorAndNeedsUpdate_WorkAsExpected(string raw, bool expectedUpdate, string expectedFriendly)
    {
        Assert.Equal(expectedUpdate, YtDlpOutputParser.NeedsToolUpdate(raw));
        Assert.Equal(expectedFriendly, YtDlpOutputParser.FormatFriendlyError(raw));
    }

    [Fact]
    public void ParseLine_IgnoresLateOutputWhenStopRequestedOrNotDownloading()
    {
        DownloadJob job = CreateJob();
        job.ResetForRun();
        YtDlpOutputParser.ParseLine(job, @"[download] Destination: D:\Downloads\video [abc12345].f137.mp4", 100);
        YtDlpOutputParser.ParseLine(job, "[download]  40.0% of 100.00MiB at 5.00MiB/s ETA 00:12", 300);
        double progressBeforeStop = job.Progress;

        // 使用者按下停止後，尚未排空的輸出不得覆蓋狀態
        job.StopRequested = true;
        job.State = JobState.Stopped;
        job.StatusText = "已停止";

        OutputParseResult r1 = YtDlpOutputParser.ParseLine(job, "[download]  80.0% of 100.00MiB at 8.00MiB/s ETA 00:03", 600);
        OutputParseResult r2 = YtDlpOutputParser.ParseLine(job, @"[Merger] Merging formats into ""D:\Downloads\video.mp4""", 700);
        OutputParseResult r3 = YtDlpOutputParser.ParseLine(job, "ERROR: HTTP Error 403: Forbidden", 800);

        Assert.False(r1.ShouldRedraw);
        Assert.False(r1.ShouldUpdateTitle);
        Assert.False(r2.ShouldRedraw);
        Assert.False(r3.ShouldRedraw);
        Assert.Equal(JobState.Stopped, job.State);
        Assert.Equal("已停止", job.StatusText);
        Assert.Equal(progressBeforeStop, job.Progress);
        Assert.Null(job.LastError);
    }

    [Fact]
    public void ParseLine_IgnoresOutputWhileStopRequestedEvenBeforeStateTransitions()
    {
        DownloadJob job = CreateJob();
        job.ResetForRun();
        job.StopRequested = true;

        OutputParseResult result = YtDlpOutputParser.ParseLine(
            job,
            "[download]  50.0% of 100.00MiB at 5.00MiB/s ETA 00:10",
            elapsedMs: 500);

        Assert.False(result.ShouldRedraw);
        Assert.False(result.ShouldUpdateTitle);
        Assert.Equal(0, job.Progress);
        Assert.Equal("解析中…", job.StatusText);
    }

    [Fact]
    public void ResetForRun_IncrementsRunIdMonotonically()
    {
        DownloadJob job = CreateJob();
        Assert.Equal(0, job.RunId);

        job.ResetForRun();
        Assert.Equal(1, job.RunId);

        job.ResetForRetry();
        Assert.Equal(1, job.RunId);

        job.ResetForRun();
        Assert.Equal(2, job.RunId);
    }
}
