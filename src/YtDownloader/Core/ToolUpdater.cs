namespace YtDownloader.Core;

public readonly record struct ToolUpdateResult(bool Succeeded, int ExitCode, string Output);

/// <summary>
/// 執行 yt-dlp -U 自我更新，回報明確成功狀態並正確傳遞取消訊號；
/// 在更新成功且實際替換執行檔時，以輪詢確認檔案解除鎖定，取代寫死的 Sleep(1500)。
/// </summary>
public static class ToolUpdater
{
    public static Task<ToolUpdateResult> UpdateYtDlpAsync(AppPaths paths, CancellationToken cancellationToken)
    {
        ArgumentNullException.ThrowIfNull(paths);
        return UpdateYtDlpCoreAsync(
            paths.YtDlpPath,
            paths.BinDirectory,
            ProcessRunner.RunCaptureAsync,
            (exePath, ct) => WaitForExecutableReadyAsync(exePath, ct),
            cancellationToken);
    }

    internal static async Task<ToolUpdateResult> UpdateYtDlpCoreAsync(
        string ytDlpPath,
        string binDirectory,
        Func<string, IReadOnlyList<string>, string, CancellationToken, bool, Task<ProcessCaptureResult>> runCapture,
        Func<string, CancellationToken, Task> waitForReady,
        CancellationToken cancellationToken)
    {
        cancellationToken.ThrowIfCancellationRequested();

        // yt-dlp -U 在 Windows 上會啟動分離式更新子行程來替換自身，不可套用 KILL_ON_JOB_CLOSE
        ProcessCaptureResult result = await runCapture(
            ytDlpPath,
            ["-U"],
            binDirectory,
            cancellationToken,
            false).ConfigureAwait(false);

        cancellationToken.ThrowIfCancellationRequested();

        string output = result.CombinedOutput;
        bool succeeded = result.ExitCode == 0;

        // 僅在更新成功且非「已是最新版」時，才等待 Windows 背景替換完成並確認執行檔可讀
        bool alreadyLatest = output.Contains("is up to date", StringComparison.OrdinalIgnoreCase);
        if (succeeded && !alreadyLatest)
        {
            await waitForReady(ytDlpPath, cancellationToken).ConfigureAwait(false);
        }

        string displayOutput = string.IsNullOrWhiteSpace(output)
            ? $"更新程序已結束（代碼 {result.ExitCode}）"
            : output;

        return new ToolUpdateResult(succeeded, result.ExitCode, displayOutput);
    }

    internal static async Task WaitForExecutableReadyAsync(
        string exePath,
        CancellationToken cancellationToken,
        int initialDelayMs = 400,
        int timeoutMs = 12_000,
        int pollIntervalMs = 250)
    {
        // 讓 yt-dlp Windows updater 子腳本有時間啟動並開始替換
        if (initialDelayMs > 0)
        {
            await Task.Delay(initialDelayMs, cancellationToken).ConfigureAwait(false);
        }

        long deadline = Environment.TickCount64 + timeoutMs;
        while (Environment.TickCount64 < deadline)
        {
            cancellationToken.ThrowIfCancellationRequested();

            if (CanOpenForRead(exePath))
            {
                return;
            }

            await Task.Delay(pollIntervalMs, cancellationToken).ConfigureAwait(false);
        }
    }

    private static bool CanOpenForRead(string path)
    {
        try
        {
            if (!File.Exists(path))
            {
                return false;
            }

            using var fs = new FileStream(path, FileMode.Open, FileAccess.Read, FileShare.Read);
            return fs.Length > 0;
        }
        catch (IOException)
        {
            return false;
        }
        catch (UnauthorizedAccessException)
        {
            return false;
        }
    }
}
