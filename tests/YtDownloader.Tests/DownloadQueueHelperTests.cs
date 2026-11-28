using YtDownloader.Core;

namespace YtDownloader.Tests;

public sealed class DownloadQueueHelperTests
{
    private static DownloadJob CreateJob(string url, MediaFormat format = MediaFormat.Mp4, JobState state = JobState.Pending) => new(
        url: url,
        outputDirectory: @"D:\Downloads",
        format: format,
        qualityLabel: format == MediaFormat.Mp4 ? "1080p" : "320K",
        maxVideoHeight: format == MediaFormat.Mp4 ? 1080 : 0,
        audioBitrate: format == MediaFormat.Mp3 ? "320K" : "0",
        compatMode: false,
        downloadPlaylist: false,
        embedSubtitles: false,
        cookiesSource: QualityPresets.CookiesNone)
    {
        State = state
    };

    [Fact]
    public void PlanEnqueue_PureDuplicates_SkipsAllAndDoesNotRequestQueueStart()
    {
        var existing = new List<DownloadJob>
        {
            CreateJob("https://youtu.be/aaa11111", MediaFormat.Mp4, JobState.Stopped),
            CreateJob("https://youtu.be/bbb22222", MediaFormat.Mp4, JobState.Pending)
        };

        EnqueueBatchResult result = DownloadQueueHelper.PlanEnqueue(
            existing,
            ["https://youtu.be/aaa11111", "https://youtu.be/bbb22222"],
            MediaFormat.Mp4,
            url => CreateJob(url, MediaFormat.Mp4));

        Assert.Equal(0, result.AddedCount);
        Assert.Equal(2, result.DuplicateCount);
        Assert.True(result.HasAnyValidUrl);
        Assert.False(result.ShouldStartQueue);
    }

    [Fact]
    public void PlanEnqueue_MixedNewAndDuplicateUrls_AddsOnlyNewAndRequestsQueueStart()
    {
        var existing = new List<DownloadJob>
        {
            CreateJob("https://youtu.be/dup11111", MediaFormat.Mp4, JobState.Downloading),
            CreateJob("https://youtu.be/done2222", MediaFormat.Mp4, JobState.Completed),
            CreateJob("https://youtu.be/fail3333", MediaFormat.Mp4, JobState.Failed),
            CreateJob("https://youtu.be/audio444", MediaFormat.Mp3, JobState.Pending)
        };

        EnqueueBatchResult result = DownloadQueueHelper.PlanEnqueue(
            existing,
            [
                "https://youtu.be/dup11111",  // 重複（下載中）
                "https://youtu.be/done2222",  // 已完成允許重新加入
                "https://youtu.be/fail3333",  // 已失敗允許重新加入
                "https://youtu.be/audio444",  // 不同格式（原本為 MP3）允許以 MP4 加入
                "https://youtu.be/new55555",  // 新網址
                "https://youtu.be/new55555"   // 同批次內重複
            ],
            MediaFormat.Mp4,
            url => CreateJob(url, MediaFormat.Mp4));

        Assert.Equal(4, result.AddedCount);
        Assert.Equal(2, result.DuplicateCount);
        Assert.True(result.HasAnyValidUrl);
        Assert.True(result.ShouldStartQueue);
        Assert.Equal(
            [
                "https://youtu.be/done2222",
                "https://youtu.be/fail3333",
                "https://youtu.be/audio444",
                "https://youtu.be/new55555"
            ],
            result.AddedJobs.Select(j => j.Url).ToArray());
    }

    [Fact]
    public void FormatSummary_IncludesCountsAndOptionalSkippedDuplicateNoticeWithoutStacking()
    {
        Assert.Equal("佇列是空的", DownloadQueueHelper.FormatSummary(Array.Empty<DownloadJob>()));

        var jobs = new List<DownloadJob>
        {
            CreateJob("https://youtu.be/1", state: JobState.Completed),
            CreateJob("https://youtu.be/2", state: JobState.Failed),
            CreateJob("https://youtu.be/3", state: JobState.Pending)
        };

        Assert.Equal("共 3 項　完成 1　失敗 1", DownloadQueueHelper.FormatSummary(jobs));
        Assert.Equal(
            "共 3 項　完成 1　失敗 1　已在佇列中，略過 2 項",
            DownloadQueueHelper.FormatSummary(jobs, skippedDuplicates: 2));
    }

    [Theory]
    [InlineData(JobState.Pending, false)]
    [InlineData(JobState.Downloading, false)]
    [InlineData(JobState.UpdatingTool, false)]
    [InlineData(JobState.Completed, true)]
    [InlineData(JobState.Failed, true)]
    [InlineData(JobState.Stopped, true)]
    public void CanRetry_MatchesExpectedJobStates(JobState state, bool expected)
    {
        DownloadJob job = CreateJob("https://youtu.be/retry1", state: state);
        Assert.Equal(expected, DownloadQueueHelper.CanRetry(job));
    }

    [Theory]
    [InlineData(MediaFormat.Mp4, "最高", 0, false, 0, "MP4 · 最高")]
    [InlineData(MediaFormat.Mp4, "2160p", 2160, false, 2160, "MP4 · 2160p")]
    [InlineData(MediaFormat.Mp4, "最高", 0, true, 1080, "MP4 · 1080p 相容")]
    [InlineData(MediaFormat.Mp4, "2160p", 2160, true, 1080, "MP4 · 1080p 相容")]
    [InlineData(MediaFormat.Mp4, "720p", 720, true, 720, "MP4 · 720p 相容")]
    [InlineData(MediaFormat.Mp3, "320K", 0, true, 0, "MP3 · 320K")]
    public void DownloadJob_FormatBadgeAndEffectiveMaxVideoHeight_ReflectCompatModeCap(
        MediaFormat format,
        string qualityLabel,
        int maxVideoHeight,
        bool compatMode,
        int expectedHeight,
        string expectedBadge)
    {
        var job = new DownloadJob(
            url: "https://youtu.be/badge1",
            outputDirectory: @"D:\Downloads",
            format: format,
            qualityLabel: qualityLabel,
            maxVideoHeight: maxVideoHeight,
            audioBitrate: format == MediaFormat.Mp3 ? qualityLabel : "0",
            compatMode: compatMode,
            downloadPlaylist: false,
            embedSubtitles: false,
            cookiesSource: QualityPresets.CookiesNone);

        Assert.Equal(expectedHeight, job.EffectiveMaxVideoHeight);
        Assert.Equal(expectedBadge, job.FormatBadge);
    }
}
