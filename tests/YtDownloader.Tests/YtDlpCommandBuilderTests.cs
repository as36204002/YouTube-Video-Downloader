using YtDownloader.Core;

namespace YtDownloader.Tests;

public sealed class YtDlpCommandBuilderTests
{
    [Fact]
    public void BuildArguments_Mp4CompatModeClampsHeightTo1080pAndAddsH264Sort()
    {
        var job = new DownloadJob(
            url: "https://youtu.be/dQw4w9WgXcQ",
            outputDirectory: @"D:\Downloads\",
            format: MediaFormat.Mp4,
            qualityLabel: "2160p",
            maxVideoHeight: 2160,
            audioBitrate: "0",
            compatMode: true,
            downloadPlaylist: false,
            embedSubtitles: true,
            cookiesSource: "chrome");

        IReadOnlyList<string> args = YtDlpCommandBuilder.BuildArguments(job, @"D:\App\bin");

        Assert.Contains("--no-playlist", args);
        Assert.Contains("--cookies-from-browser", args);
        Assert.Contains("chrome", args);
        Assert.Contains("bv*[height<=1080]+ba/b[height<=1080]/bv*+ba/b", args);
        Assert.Contains("vcodec:h264,res,acodec:m4a", args);
        Assert.Contains("--embed-subs", args);
        Assert.Equal(@"D:\Downloads", args[args.ToList().IndexOf("-P") + 1]);
        Assert.Equal("%(title)s [%(id)s].%(ext)s", args[args.ToList().IndexOf("-o") + 1]);

        // 確認 "--" 防禦性終止符緊接在 URL 前方
        Assert.Equal("--", args[^2]);
        Assert.Equal("https://youtu.be/dQw4w9WgXcQ", args[^1]);
    }

    [Fact]
    public void BuildArguments_Mp3PlaylistUsesAudioExtractionAndPlaylistTemplate()
    {
        var job = new DownloadJob(
            url: "https://www.youtube.com/playlist?list=PL123",
            outputDirectory: @"D:\Music",
            format: MediaFormat.Mp3,
            qualityLabel: "320K",
            maxVideoHeight: 0,
            audioBitrate: "320K",
            compatMode: true, // MP3 模式應忽略相容模式與字幕
            downloadPlaylist: true,
            embedSubtitles: true,
            cookiesSource: QualityPresets.CookiesNone);

        IReadOnlyList<string> args = YtDlpCommandBuilder.BuildArguments(job, @"D:\App\bin");

        Assert.Contains("--yes-playlist", args);
        Assert.Contains("-x", args);
        Assert.Contains("mp3", args);
        Assert.Contains("320K", args);
        Assert.DoesNotContain("--cookies-from-browser", args);
        Assert.DoesNotContain("--embed-subs", args);
        Assert.DoesNotContain("-S", args);
        Assert.Equal(@"D:\Music", args[args.ToList().IndexOf("-P") + 1]);
        Assert.Equal("%(playlist_title&{}/|)s%(playlist_index&{} - |)s%(title)s [%(id)s].%(ext)s", args[args.ToList().IndexOf("-o") + 1]);
    }

    [Theory]
    [InlineData(@"D:\", @"D:\")]
    [InlineData(@"D:\\", @"D:\")]
    [InlineData(@"D:/", @"D:\")]
    [InlineData(@"D:", @"D:\")]
    [InlineData(@"D:\Downloads\", @"D:\Downloads")]
    public void BuildArguments_NormalizesOutputDirectoryInPathsOption(string inputDir, string expectedDir)
    {
        var job = new DownloadJob(
            url: "https://youtu.be/abc",
            outputDirectory: inputDir,
            format: MediaFormat.Mp4,
            qualityLabel: "最高",
            maxVideoHeight: 0,
            audioBitrate: "0",
            compatMode: false,
            downloadPlaylist: false,
            embedSubtitles: false,
            cookiesSource: "invalid-browser");

        IReadOnlyList<string> args = YtDlpCommandBuilder.BuildArguments(job, @"D:\bin");

        Assert.Equal(expectedDir, args[args.ToList().IndexOf("-P") + 1]);
        Assert.Equal("%(title)s [%(id)s].%(ext)s", args[args.ToList().IndexOf("-o") + 1]);
        Assert.DoesNotContain("--cookies-from-browser", args);
    }

    [Fact]
    public void BuildArguments_DirectoryWithPercentSignsIsPassedViaPathsNotOutputTemplate()
    {
        var job = new DownloadJob(
            url: "https://youtu.be/abc12345",
            outputDirectory: @"D:\100% 音樂\%(not_a_token)s\",
            format: MediaFormat.Mp4,
            qualityLabel: "1080p",
            maxVideoHeight: 1080,
            audioBitrate: "0",
            compatMode: false,
            downloadPlaylist: false,
            embedSubtitles: false,
            cookiesSource: QualityPresets.CookiesNone);

        IReadOnlyList<string> args = YtDlpCommandBuilder.BuildArguments(job, @"D:\bin");
        var argList = args.ToList();

        Assert.Equal(@"D:\100% 音樂\%(not_a_token)s", argList[argList.IndexOf("-P") + 1]);
        Assert.Equal("%(title)s [%(id)s].%(ext)s", argList[argList.IndexOf("-o") + 1]);
    }
}
