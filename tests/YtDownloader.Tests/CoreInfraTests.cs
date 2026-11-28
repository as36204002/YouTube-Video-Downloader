using System.Diagnostics;
using System.Runtime.InteropServices;
using YtDownloader.Core;

namespace YtDownloader.Tests;

public sealed class CoreInfraTests
{
    [Fact]
    public void LogBuffer_EnforcesMaxLinesAndPreservesOrder()
    {
        var buffer = new LogBuffer(maxLines: 3);
        buffer.Append("line-1");
        buffer.Append("line-2\r\nline-3");
        buffer.Append("line-4");

        Assert.Equal(3, buffer.LineCount);
        string snapshot = buffer.GetSnapshot();
        Assert.DoesNotContain("line-1", snapshot);
        Assert.Contains("line-2", snapshot);
        Assert.Contains("line-3", snapshot);
        Assert.Contains("line-4", snapshot);
    }

    [Fact]
    public void ParseSha256Sum_ParsesStandardAndSingleHashFormats()
    {
        string sample = """
            0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef  yt-dlp.exe
            fedcba9876543210fedcba9876543210fedcba9876543210fedcba9876543210  yt-dlp_linux
            """;

        string? hash = ToolBootstrapper.ParseSha256Sum(sample, "yt-dlp.exe");
        Assert.Equal("0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef", hash);

        string singleOnly = "ABCDEF0123456789ABCDEF0123456789ABCDEF0123456789ABCDEF0123456789";
        Assert.Equal(singleOnly.ToLowerInvariant(), ToolBootstrapper.ParseSha256Sum(singleOnly, "deno.zip"));
    }

    [Fact]
    public void ProcessJobObject_StructSizeMatchesWin32AbiAndTerminatesChild()
    {
        int expectedSize = IntPtr.Size == 8 ? 144 : 112;
        Assert.Equal(expectedSize, Marshal.SizeOf<ProcessJobObject.JOBOBJECT_EXTENDED_LIMIT_INFORMATION>());

        using var job = new ProcessJobObject();
        Assert.True(job.IsValid);

        using var proc = Process.Start(new ProcessStartInfo
        {
            FileName = "cmd.exe",
            Arguments = "/c ping -n 30 127.0.0.1 >nul",
            UseShellExecute = false,
            CreateNoWindow = true
        });
        Assert.NotNull(proc);

        bool assigned = job.TryAssignProcess(proc);
        Assert.True(assigned);

        job.Terminate();
        Assert.True(proc.WaitForExit(3000));
    }

    [Fact]
    public async Task ProcessRunner_PreCancelledToken_ReturnsWithoutStartingProcess()
    {
        using var cts = new CancellationTokenSource();
        cts.Cancel();

        bool receivedOutput = false;
        int exitCode = await ProcessRunner.RunStreamingAsync(
            executablePath: "non-existent-binary-should-never-start.exe",
            arguments: ["--version"],
            binDirectory: Path.GetTempPath(),
            onOutputLine: _ => receivedOutput = true,
            cancellationToken: cts.Token,
            useJobObject: false);

        Assert.Equal(-1, exitCode);
        Assert.False(receivedOutput);
    }

    [Theory]
    [InlineData("1.2.1", "1.2.1")]
    [InlineData("1.2.1+5d6f88ef1234", "1.2.1")]
    [InlineData(" 2.0.0-beta.1+abc ", "2.0.0-beta.1")]
    [InlineData("", "")]
    [InlineData(null, "")]
    public void AppVersion_NormalizeVersion_StripsBuildMetadata(string? raw, string expected)
    {
        Assert.Equal(expected, AppVersion.NormalizeVersion(raw));
        Assert.False(string.IsNullOrWhiteSpace(AppVersion.Display));
        Assert.DoesNotContain('+', AppVersion.Display);
        Assert.StartsWith("Mozilla/5.0 YT-Downloader/", AppVersion.UserAgent);
    }

    [Theory]
    [InlineData(@"D:\Downloads\video.mp4", true)]
    [InlineData(@"D:\Downloads\song.MP3", true)]
    [InlineData(@"D:\Downloads\clip.mkv", true)]
    [InlineData(@"D:\Downloads\payload.exe", false)]
    [InlineData(@"D:\Downloads\script.bat", false)]
    [InlineData(@"D:\Downloads\shortcut.lnk", false)]
    [InlineData(@"D:\Downloads\run.ps1", false)]
    [InlineData("", false)]
    [InlineData(null, false)]
    public void ShellLauncher_IsSafeMediaExtension_EnforcesWhitelist(string? path, bool expected)
    {
        Assert.Equal(expected, ShellLauncher.IsSafeMediaExtension(path));
    }
}
