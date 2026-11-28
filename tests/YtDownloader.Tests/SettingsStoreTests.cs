using YtDownloader.Core;

namespace YtDownloader.Tests;

public sealed class SettingsStoreTests : IDisposable
{
    private readonly string _tempDir;

    public SettingsStoreTests()
    {
        _tempDir = Path.Combine(Path.GetTempPath(), $"ytd_test_{Guid.NewGuid():N}");
        Directory.CreateDirectory(_tempDir);
    }

    [Fact]
    public void SaveAndLoad_RoundTripsAllSettingsInLegacyIniFormat()
    {
        string iniPath = Path.Combine(_tempDir, "settings.ini");
        string defaultDir = Path.Combine(_tempDir, "Downloads");

        var original = new AppSettings
        {
            SaveDirectory = Path.Combine(_tempDir, "我的影片"),
            Format = MediaFormat.Mp3,
            VideoQualityIndex = 3,
            AudioQualityIndex = 1,
            CompatMode = true,
            DownloadPlaylist = true,
            CookiesSource = "firefox",
            EmbedSubtitles = true,
            AutoUpdate = false,
            LastUpdateCheckUtcTicks = 638000000000000000,
            WindowWidth = 1024,
            WindowHeight = 700,
            WindowX = 120,
            WindowY = 80
        };

        SettingsStore.Save(iniPath, original);
        AppSettings loaded = SettingsStore.Load(iniPath, defaultDir);

        Assert.Equal(Path.GetFullPath(original.SaveDirectory), loaded.SaveDirectory);
        Assert.Equal(MediaFormat.Mp3, loaded.Format);
        Assert.Equal(3, loaded.VideoQualityIndex);
        Assert.Equal(1, loaded.AudioQualityIndex);
        Assert.True(loaded.CompatMode);
        Assert.True(loaded.DownloadPlaylist);
        Assert.Equal("firefox", loaded.CookiesSource);
        Assert.True(loaded.EmbedSubtitles);
        Assert.False(loaded.AutoUpdate);
        Assert.Equal(638000000000000000, loaded.LastUpdateCheckUtcTicks);
        Assert.Equal(1024, loaded.WindowWidth);
        Assert.Equal(700, loaded.WindowHeight);
        Assert.Equal(120, loaded.WindowX);
        Assert.Equal(80, loaded.WindowY);
    }

    [Fact]
    public void Load_SanitizesInvalidValuesAndEmptyDirectory()
    {
        string iniPath = Path.Combine(_tempDir, "settings.ini");
        string defaultDir = Path.Combine(_tempDir, "Downloads");

        File.WriteAllText(iniPath, """
            dir=
            qv=999
            qa=-5
            cookies=malicious;rm -rf
            """);

        AppSettings loaded = SettingsStore.Load(iniPath, defaultDir);

        Assert.Equal(Path.GetFullPath(defaultDir), loaded.SaveDirectory);
        Assert.Equal(QualityPresets.VideoLabels.Length - 1, loaded.VideoQualityIndex);
        Assert.Equal(0, loaded.AudioQualityIndex);
        Assert.Equal(QualityPresets.CookiesNone, loaded.CookiesSource);
    }

    [Fact]
    public void Load_ResolvesRelativeDirectoryAgainstSettingsDirectory()
    {
        string iniPath = Path.Combine(_tempDir, "settings.ini");
        string defaultDir = Path.Combine(_tempDir, "Downloads");
        File.WriteAllText(iniPath, "dir=MyVideos");

        AppSettings loaded = SettingsStore.Load(iniPath, defaultDir);

        Assert.Equal(Path.GetFullPath(Path.Combine(_tempDir, "MyVideos")), loaded.SaveDirectory);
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
