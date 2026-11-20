namespace YtDownloader.Core;

/// <summary>
/// 執行 yt-dlp -U 自我更新，並在更新實際替換執行檔時以輪詢確認檔案解除鎖定，取代寫死的 Sleep(1500)。
/// </summary>
public static class ToolUpdater
{
    public static async Task<string> UpdateYtDlpAsync(AppPaths paths, CancellationToken cancellationToken)
    {
        // yt-dlp -U 在 Windows 上會啟動分離式更新子行程來替換自身，不可套用 KILL_ON_JOB_CLOSE
        ProcessCaptureResult result = await ProcessRunner.RunCaptureAsync(
            paths.YtDlpPath,
            ["-U"],
            paths.BinDirectory,
            cancellationToken,
            useJobObject: false).ConfigureAwait(false);

        string output = result.CombinedOutput;

        // 若已是最新版，yt-dlp 不會啟動背景替換程式，可立即返回
        bool alreadyLatest = output.Contains("is up to date", StringComparison.OrdinalIgnoreCase);
        if (!alreadyLatest && !cancellationToken.IsCancellationRequested)
        {
            await WaitForExecutableReadyAsync(paths.YtDlpPath, cancellationToken).ConfigureAwait(false);
        }

        return string.IsNullOrWhiteSpace(output) ? $"更新程序已結束（代碼 {result.ExitCode}）" : output;
    }

    private static async Task WaitForExecutableReadyAsync(string exePath, CancellationToken cancellationToken)
    {
        // 讓 yt-dlp Windows updater 子腳本有時間啟動並開始替換
        await Task.Delay(400, cancellationToken).ConfigureAwait(false);

        long deadline = Environment.TickCount64 + 12_000;
        while (Environment.TickCount64 < deadline)
        {
            cancellationToken.ThrowIfCancellationRequested();

            if (CanOpenForRead(exePath))
            {
                return;
            }

            await Task.Delay(250, cancellationToken).ConfigureAwait(false);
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
