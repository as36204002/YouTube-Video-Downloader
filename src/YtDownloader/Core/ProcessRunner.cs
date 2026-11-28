using System.Diagnostics;
using System.Text;

namespace YtDownloader.Core;

public readonly record struct ProcessCaptureResult(int ExitCode, string CombinedOutput);

/// <summary>
/// 統一管理外部工具（yt-dlp）的執行：強制 UTF-8 編碼、ArgumentList 安全傳參、
/// 並行非同步讀取串流、並以 Win32 Job Object 確保完整終止子行程樹。
/// </summary>
public static class ProcessRunner
{
    public static async Task<int> RunStreamingAsync(
        string executablePath,
        IReadOnlyList<string> arguments,
        string binDirectory,
        Action<string> onOutputLine,
        CancellationToken cancellationToken,
        bool useJobObject = true)
    {
        ArgumentException.ThrowIfNullOrWhiteSpace(executablePath);
        ArgumentNullException.ThrowIfNull(arguments);
        ArgumentNullException.ThrowIfNull(onOutputLine);

        if (cancellationToken.IsCancellationRequested)
        {
            return -1;
        }

        var psi = CreateStartInfo(executablePath, arguments, binDirectory);

        using var jobObject = useJobObject ? new ProcessJobObject() : null;
        using var process = new Process { StartInfo = psi };

        if (!process.Start())
        {
            throw new InvalidOperationException($"無法啟動外部程式：{executablePath}");
        }

        // 在讀取串流前即加入 Job Object，確保即使啟動瞬間被取消也能清乾淨
        jobObject?.TryAssignProcess(process);

        using var registration = cancellationToken.Register(() => TerminateTree(jobObject, process));

        Task stdoutTask = ReadLinesAsync(process.StandardOutput, onOutputLine);
        Task stderrTask = ReadLinesAsync(process.StandardError, onOutputLine);

        try
        {
            if (cancellationToken.IsCancellationRequested)
            {
                TerminateTree(jobObject, process);
            }

            await WaitForExitSafeAsync(process, cancellationToken).ConfigureAwait(false);
        }
        finally
        {
            if (cancellationToken.IsCancellationRequested)
            {
                TerminateTree(jobObject, process);
            }

            // 等待兩個管線讀完（取消時給短暫上限避免任何異常阻擋）
            Task allStreams = Task.WhenAll(stdoutTask, stderrTask);
            if (cancellationToken.IsCancellationRequested)
            {
                await Task.WhenAny(allStreams, Task.Delay(1500)).ConfigureAwait(false);
            }
            else
            {
                await allStreams.ConfigureAwait(false);
            }
        }

        return process.HasExited ? process.ExitCode : -1;
    }

    public static async Task<ProcessCaptureResult> RunCaptureAsync(
        string executablePath,
        IReadOnlyList<string> arguments,
        string binDirectory,
        CancellationToken cancellationToken,
        bool useJobObject = true)
    {
        var sb = new StringBuilder();
        var sync = new object();

        int code = await RunStreamingAsync(
            executablePath,
            arguments,
            binDirectory,
            line =>
            {
                lock (sync)
                {
                    sb.AppendLine(line);
                }
            },
            cancellationToken,
            useJobObject).ConfigureAwait(false);

        return new ProcessCaptureResult(code, sb.ToString().Trim());
    }

    private static ProcessStartInfo CreateStartInfo(
        string executablePath,
        IReadOnlyList<string> arguments,
        string binDirectory)
    {
        var psi = new ProcessStartInfo
        {
            FileName = executablePath,
            UseShellExecute = false,
            CreateNoWindow = true,
            RedirectStandardOutput = true,
            RedirectStandardError = true,
            StandardOutputEncoding = Encoding.UTF8,
            StandardErrorEncoding = Encoding.UTF8
        };

        foreach (string arg in arguments)
        {
            psi.ArgumentList.Add(arg);
        }

        string existingPath = Environment.GetEnvironmentVariable("PATH") ?? string.Empty;
        psi.Environment["PATH"] = string.IsNullOrEmpty(existingPath)
            ? binDirectory
            : binDirectory + ";" + existingPath;

        // 強制 Python（yt-dlp）與子工具使用 UTF-8 輸出，徹底根治跨語系標題與路徑亂碼
        psi.Environment["PYTHONUTF8"] = "1";
        psi.Environment["PYTHONIOENCODING"] = "utf-8";

        return psi;
    }

    private static async Task ReadLinesAsync(StreamReader reader, Action<string> onLine)
    {
        try
        {
            while (await reader.ReadLineAsync().ConfigureAwait(false) is { } line)
            {
                onLine(line);
            }
        }
        catch (IOException)
        {
            // 行程遭強制終止時管線可能中斷，屬預期行為
        }
        catch (ObjectDisposedException)
        {
        }
    }

    private static async Task WaitForExitSafeAsync(Process process, CancellationToken cancellationToken)
    {
        try
        {
            await process.WaitForExitAsync(cancellationToken).ConfigureAwait(false);
        }
        catch (OperationCanceledException)
        {
            // 取消觸發後給行程樹短暫時間結束，不把 WaitForExitAsync 的取消往上拋為失敗例外
            using var killWaitCts = new CancellationTokenSource(TimeSpan.FromSeconds(3));
            try
            {
                await process.WaitForExitAsync(killWaitCts.Token).ConfigureAwait(false);
            }
            catch (OperationCanceledException)
            {
            }
        }
    }

    private static void TerminateTree(ProcessJobObject? jobObject, Process process)
    {
        try
        {
            jobObject?.Terminate();
        }
        catch (Exception)
        {
        }

        try
        {
            if (!process.HasExited)
            {
                process.Kill(entireProcessTree: true);
            }
        }
        catch (InvalidOperationException)
        {
        }
        catch (System.ComponentModel.Win32Exception)
        {
        }
    }
}
