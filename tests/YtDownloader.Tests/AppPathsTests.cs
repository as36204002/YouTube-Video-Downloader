using YtDownloader.Core;

namespace YtDownloader.Tests;

public sealed class AppPathsTests : IDisposable
{
    private readonly string _tempDir;

    public AppPathsTests()
    {
        _tempDir = Path.Combine(Path.GetTempPath(), $"ytd_paths_{Guid.NewGuid():N}");
        Directory.CreateDirectory(_tempDir);
    }

    [Fact]
    public void AreAllToolsPresent_RequiresAllFourExecutablesIncludingFfprobe()
    {
        var paths = new AppPaths(_tempDir);
        Directory.CreateDirectory(paths.BinDirectory);

        File.WriteAllText(paths.YtDlpPath, "stub");
        File.WriteAllText(paths.FfmpegPath, "stub");
        File.WriteAllText(paths.DenoPath, "stub");

        // 缺少 ffprobe.exe 時必須回傳 false
        Assert.False(paths.AreAllToolsPresent());

        File.WriteAllText(paths.FfprobePath, "stub");
        Assert.True(paths.AreAllToolsPresent());
    }

    [Fact]
    public void TryCheckWritable_ReturnsTrueForWritableDirectory()
    {
        var paths = new AppPaths(_tempDir);
        bool ok = paths.TryCheckWritable(out string? error);

        Assert.True(ok);
        Assert.Null(error);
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
