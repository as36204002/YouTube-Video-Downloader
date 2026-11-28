using YtDownloader.Core;

namespace YtDownloader.Tests;

public sealed class ToolUpdaterTests : IDisposable
{
    private readonly string _tempDir;

    public ToolUpdaterTests()
    {
        _tempDir = Path.Combine(Path.GetTempPath(), $"ytd_updater_{Guid.NewGuid():N}");
        Directory.CreateDirectory(_tempDir);
    }

    [Fact]
    public async Task UpdateYtDlpCoreAsync_WhenAlreadyUpToDate_SucceedsAndSkipsReadyWait()
    {
        bool waitCalled = false;
        bool? usedJobObject = null;
        IReadOnlyList<string>? passedArgs = null;

        ToolUpdateResult result = await ToolUpdater.UpdateYtDlpCoreAsync(
            ytDlpPath: Path.Combine(_tempDir, "yt-dlp.exe"),
            binDirectory: _tempDir,
            runCapture: (_, args, _, _, useJob) =>
            {
                passedArgs = args;
                usedJobObject = useJob;
                return Task.FromResult(new ProcessCaptureResult(0, "yt-dlp is up to date (2026.11.01)"));
            },
            waitForReady: (_, _) =>
            {
                waitCalled = true;
                return Task.CompletedTask;
            },
            cancellationToken: CancellationToken.None);

        Assert.True(result.Succeeded);
        Assert.Equal(0, result.ExitCode);
        Assert.Contains("is up to date", result.Output);
        Assert.False(waitCalled);
        Assert.False(usedJobObject);
        Assert.Equal(["-U"], passedArgs);
    }

    [Fact]
    public async Task UpdateYtDlpCoreAsync_WhenUpdated_SucceedsAndWaitsForExecutableReady()
    {
        bool waitCalled = false;

        ToolUpdateResult result = await ToolUpdater.UpdateYtDlpCoreAsync(
            ytDlpPath: Path.Combine(_tempDir, "yt-dlp.exe"),
            binDirectory: _tempDir,
            runCapture: (_, _, _, _, _) =>
                Task.FromResult(new ProcessCaptureResult(0, "Updating to stable@2026.11.20 ... Updated yt-dlp")),
            waitForReady: (_, _) =>
            {
                waitCalled = true;
                return Task.CompletedTask;
            },
            cancellationToken: CancellationToken.None);

        Assert.True(result.Succeeded);
        Assert.Equal(0, result.ExitCode);
        Assert.True(waitCalled);
    }

    [Fact]
    public async Task UpdateYtDlpCoreAsync_WhenExitCodeNonZero_ReportsFailureAndSkipsReadyWait()
    {
        bool waitCalled = false;

        ToolUpdateResult result = await ToolUpdater.UpdateYtDlpCoreAsync(
            ytDlpPath: Path.Combine(_tempDir, "yt-dlp.exe"),
            binDirectory: _tempDir,
            runCapture: (_, _, _, _, _) =>
                Task.FromResult(new ProcessCaptureResult(100, "ERROR: Unable to obtain version info")),
            waitForReady: (_, _) =>
            {
                waitCalled = true;
                return Task.CompletedTask;
            },
            cancellationToken: CancellationToken.None);

        Assert.False(result.Succeeded);
        Assert.Equal(100, result.ExitCode);
        Assert.Contains("Unable to obtain version info", result.Output);
        Assert.False(waitCalled);
    }

    [Fact]
    public async Task UpdateYtDlpCoreAsync_WhenOutputEmpty_ProvidesExitCodeFallbackText()
    {
        ToolUpdateResult result = await ToolUpdater.UpdateYtDlpCoreAsync(
            ytDlpPath: Path.Combine(_tempDir, "yt-dlp.exe"),
            binDirectory: _tempDir,
            runCapture: (_, _, _, _, _) => Task.FromResult(new ProcessCaptureResult(1, "   ")),
            waitForReady: (_, _) => Task.CompletedTask,
            cancellationToken: CancellationToken.None);

        Assert.False(result.Succeeded);
        Assert.Equal(1, result.ExitCode);
        Assert.Contains("代碼 1", result.Output);
    }

    [Fact]
    public async Task UpdateYtDlpCoreAsync_WhenCancelledBeforeStart_ThrowsWithoutRunning()
    {
        using var cts = new CancellationTokenSource();
        cts.Cancel();

        bool runnerInvoked = false;
        await Assert.ThrowsAnyAsync<OperationCanceledException>(() =>
            ToolUpdater.UpdateYtDlpCoreAsync(
                ytDlpPath: Path.Combine(_tempDir, "yt-dlp.exe"),
                binDirectory: _tempDir,
                runCapture: (_, _, _, _, _) =>
                {
                    runnerInvoked = true;
                    return Task.FromResult(new ProcessCaptureResult(0, string.Empty));
                },
                waitForReady: (_, _) => Task.CompletedTask,
                cancellationToken: cts.Token));

        Assert.False(runnerInvoked);
    }

    [Fact]
    public async Task UpdateYtDlpCoreAsync_WhenCancelledDuringRun_ThrowsAndSkipsReadyWait()
    {
        using var cts = new CancellationTokenSource();
        bool waitCalled = false;

        // 模擬 ProcessRunner 在取消後終止行程並正常回傳退出碼的行為
        await Assert.ThrowsAnyAsync<OperationCanceledException>(() =>
            ToolUpdater.UpdateYtDlpCoreAsync(
                ytDlpPath: Path.Combine(_tempDir, "yt-dlp.exe"),
                binDirectory: _tempDir,
                runCapture: (_, _, _, _, _) =>
                {
                    cts.Cancel();
                    return Task.FromResult(new ProcessCaptureResult(-1, string.Empty));
                },
                waitForReady: (_, _) =>
                {
                    waitCalled = true;
                    return Task.CompletedTask;
                },
                cancellationToken: cts.Token));

        Assert.False(waitCalled);
    }

    [Fact]
    public async Task WaitForExecutableReadyAsync_WaitsUntilFileAppearsAndIsNonEmpty()
    {
        string exePath = Path.Combine(_tempDir, "yt-dlp.exe");
        Task writer = Task.Run(async () =>
        {
            await Task.Delay(40);
            await File.WriteAllBytesAsync(exePath, [(byte)'M', (byte)'Z', 0x90, 0x00]);
        });

        await ToolUpdater.WaitForExecutableReadyAsync(
            exePath,
            CancellationToken.None,
            initialDelayMs: 0,
            timeoutMs: 3000,
            pollIntervalMs: 20);

        await writer;
        Assert.True(File.Exists(exePath));
    }

    [Fact]
    public async Task WaitForExecutableReadyAsync_RespectsCancellationWhileWaiting()
    {
        string missingPath = Path.Combine(_tempDir, "missing.exe");
        using var cts = new CancellationTokenSource(TimeSpan.FromMilliseconds(60));

        await Assert.ThrowsAnyAsync<OperationCanceledException>(() =>
            ToolUpdater.WaitForExecutableReadyAsync(
                missingPath,
                cts.Token,
                initialDelayMs: 0,
                timeoutMs: 5000,
                pollIntervalMs: 20));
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
