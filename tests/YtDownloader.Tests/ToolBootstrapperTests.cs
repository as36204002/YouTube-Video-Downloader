using System.IO.Compression;
using YtDownloader.Core;

namespace YtDownloader.Tests;

public sealed class ToolBootstrapperTests : IDisposable
{
    private readonly string _tempDir;
    private static readonly byte[] FakePeBytes = [(byte)'M', (byte)'Z', 0x90, 0x00, 0x03, 0x00];

    public ToolBootstrapperTests()
    {
        _tempDir = Path.Combine(Path.GetTempPath(), $"ytd_bootstrap_{Guid.NewGuid():N}");
        Directory.CreateDirectory(_tempDir);
    }

    [Theory]
    [InlineData("yt-dlp/yt-dlp", null, "https://github.com/yt-dlp/yt-dlp/releases/latest/download/")]
    [InlineData("yt-dlp/yt-dlp", "", "https://github.com/yt-dlp/yt-dlp/releases/latest/download/")]
    [InlineData("yt-dlp/yt-dlp", "2026.11.20", "https://github.com/yt-dlp/yt-dlp/releases/download/2026.11.20/")]
    [InlineData("denoland/deno", "v2.5.0+build", "https://github.com/denoland/deno/releases/download/v2.5.0%2Bbuild/")]
    public void BuildReleaseDownloadBaseUrl_FormatsLatestAndTaggedUrls(string repo, string? tag, string expected)
    {
        Assert.Equal(expected, ToolBootstrapper.BuildReleaseDownloadBaseUrl(repo, tag));
    }

    [Fact]
    public void ExtractExecutablesAtomically_ExtractsNestedExecutablesAndNeutralizesZipSlip()
    {
        string binDir = Path.Combine(_tempDir, "nested", "bin");
        Directory.CreateDirectory(binDir);
        string zipPath = Path.Combine(_tempDir, "bundle.zip");

        using (var archive = ZipFile.Open(zipPath, ZipArchiveMode.Create))
        {
            WriteEntry(archive, "../../escaped/ffmpeg.exe", FakePeBytes);
            WriteEntry(archive, "ffmpeg-master/bin/ffprobe.exe", FakePeBytes);
            WriteEntry(archive, "ffmpeg-master/README.txt", "ignored"u8.ToArray());
        }

        ToolBootstrapper.ExtractExecutablesAtomically(
            zipPath,
            binDir,
            ["ffmpeg.exe", "ffprobe.exe"],
            CancellationToken.None);

        Assert.True(File.Exists(Path.Combine(binDir, "ffmpeg.exe")));
        Assert.True(File.Exists(Path.Combine(binDir, "ffprobe.exe")));
        Assert.False(File.Exists(Path.Combine(binDir, "README.txt")));
        Assert.False(Directory.Exists(Path.Combine(_tempDir, "escaped")));
    }

    [Fact]
    public void ExtractExecutablesAtomically_RejectsInvalidPeHeaderAndCleansPartFiles()
    {
        string binDir = Path.Combine(_tempDir, "bin");
        Directory.CreateDirectory(binDir);
        string zipPath = Path.Combine(_tempDir, "corrupt.zip");

        using (var archive = ZipFile.Open(zipPath, ZipArchiveMode.Create))
        {
            WriteEntry(archive, "deno.exe", "<html>Not an executable</html>"u8.ToArray());
        }

        Assert.Throws<InvalidDataException>(() =>
            ToolBootstrapper.ExtractExecutablesAtomically(zipPath, binDir, ["deno.exe"], CancellationToken.None));

        Assert.False(File.Exists(Path.Combine(binDir, "deno.exe")));
        Assert.Empty(Directory.GetFiles(binDir, "*.part"));
    }

    [Fact]
    public void ExtractExecutablesAtomically_ThrowsWhenRequiredExecutableMissing()
    {
        string binDir = Path.Combine(_tempDir, "bin");
        Directory.CreateDirectory(binDir);
        string zipPath = Path.Combine(_tempDir, "incomplete.zip");

        using (var archive = ZipFile.Open(zipPath, ZipArchiveMode.Create))
        {
            WriteEntry(archive, "ffmpeg.exe", FakePeBytes);
        }

        InvalidDataException ex = Assert.Throws<InvalidDataException>(() =>
            ToolBootstrapper.ExtractExecutablesAtomically(
                zipPath,
                binDir,
                ["ffmpeg.exe", "ffprobe.exe"],
                CancellationToken.None));

        Assert.Contains("ffprobe.exe", ex.Message);
    }

    private static void WriteEntry(ZipArchive archive, string entryPath, byte[] bytes)
    {
        ZipArchiveEntry entry = archive.CreateEntry(entryPath);
        using Stream stream = entry.Open();
        stream.Write(bytes, 0, bytes.Length);
    }

    public void Dispose()
    {
        try
        {
            if (Directory.Exists(_tempDir))
            {
                Directory.Delete(_tempDir, recursive: true);
            }
        }
        catch (IOException)
        {
        }
    }
}
