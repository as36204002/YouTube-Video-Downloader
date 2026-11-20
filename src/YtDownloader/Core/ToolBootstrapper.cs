using System.Globalization;
using System.IO.Compression;
using System.Net;
using System.Security.Cryptography;

namespace YtDownloader.Core;

public readonly record struct BootstrapProgress(string Title, string Detail, double Fraction);

/// <summary>
/// 首次啟動時自動下載免安裝核心元件（yt-dlp、ffmpeg/ffprobe、deno），
/// 支援現代 HttpClient、取消權杖、PE 標頭驗證與官方 SHA-256 校驗。
/// </summary>
public sealed class ToolBootstrapper : IDisposable
{
    private const string YtDlpRepo = "yt-dlp/yt-dlp";
    private const string FfmpegRepo = "yt-dlp/FFmpeg-Builds";
    private const string DenoRepo = "denoland/deno";

    private const string YtDlpAsset = "yt-dlp.exe";
    private const string FfmpegAsset = "ffmpeg-master-latest-win64-gpl.zip";
    private const string DenoAsset = "deno-x86_64-pc-windows-msvc.zip";

    private readonly HttpClient _http;
    private readonly HttpClient _noRedirectHttp;
    private readonly Action<string> _log;

    public ToolBootstrapper(Action<string> log)
    {
        _log = log;

        var handler = new HttpClientHandler
        {
            AutomaticDecompression = DecompressionMethods.GZip | DecompressionMethods.Deflate
        };
        _http = new HttpClient(handler)
        {
            Timeout = TimeSpan.FromMinutes(15)
        };
        _http.DefaultRequestHeaders.UserAgent.ParseAdd("Mozilla/5.0 YT-Downloader/1.2");

        var noRedirectHandler = new HttpClientHandler
        {
            AllowAutoRedirect = false
        };
        _noRedirectHttp = new HttpClient(noRedirectHandler)
        {
            Timeout = TimeSpan.FromSeconds(20)
        };
        _noRedirectHttp.DefaultRequestHeaders.UserAgent.ParseAdd("Mozilla/5.0 YT-Downloader/1.2");
    }

    public async Task EnsureToolsAsync(
        AppPaths paths,
        IProgress<BootstrapProgress> progress,
        Action onYtDlpInstalled,
        CancellationToken cancellationToken)
    {
        if (paths.AreAllToolsPresent())
        {
            return;
        }

        if (!Environment.Is64BitOperatingSystem)
        {
            throw new PlatformNotSupportedException("目前核心元件（ffmpeg / deno）僅支援 64 位元 Windows 作業系統。");
        }

        Directory.CreateDirectory(paths.BinDirectory);

        if (!File.Exists(paths.YtDlpPath))
        {
            await InstallYtDlpAsync(paths, progress, cancellationToken).ConfigureAwait(false);
            onYtDlpInstalled();
        }

        if (!File.Exists(paths.FfmpegPath) || !File.Exists(paths.FfprobePath))
        {
            await InstallFfmpegAsync(paths, progress, cancellationToken).ConfigureAwait(false);
        }

        if (!File.Exists(paths.DenoPath))
        {
            await InstallDenoAsync(paths, progress, cancellationToken).ConfigureAwait(false);
        }
    }

    private async Task InstallYtDlpAsync(
        AppPaths paths,
        IProgress<BootstrapProgress> progress,
        CancellationToken cancellationToken)
    {
        const string title = "首次使用，正在準備元件 (1/3)  yt-dlp";
        string? tag = await TryResolveLatestTagAsync(YtDlpRepo, cancellationToken).ConfigureAwait(false);
        string baseUrl = BuildReleaseDownloadBaseUrl(YtDlpRepo, tag);

        string? expectedHash = await TryFetchChecksumAsync(
            baseUrl + "SHA2-256SUMS",
            YtDlpAsset,
            cancellationToken).ConfigureAwait(false);

        await DownloadFileAsync(
            baseUrl + YtDlpAsset,
            paths.YtDlpPath,
            title,
            expectedHash,
            expectExecutableHeader: true,
            progress,
            cancellationToken).ConfigureAwait(false);
    }

    private async Task InstallFfmpegAsync(
        AppPaths paths,
        IProgress<BootstrapProgress> progress,
        CancellationToken cancellationToken)
    {
        const string title = "首次使用，正在準備元件 (2/3)  ffmpeg";
        string? tag = await TryResolveLatestTagAsync(FfmpegRepo, cancellationToken).ConfigureAwait(false);
        string baseUrl = BuildReleaseDownloadBaseUrl(FfmpegRepo, tag);

        string? expectedHash = await TryFetchChecksumAsync(
            baseUrl + "checksums.sha256",
            FfmpegAsset,
            cancellationToken).ConfigureAwait(false);

        string zipPath = Path.Combine(Path.GetTempPath(), $"ytd_ffmpeg_{Guid.NewGuid():N}.zip");
        try
        {
            await DownloadFileAsync(
                baseUrl + FfmpegAsset,
                zipPath,
                title,
                expectedHash,
                expectExecutableHeader: false,
                progress,
                cancellationToken).ConfigureAwait(false);

            progress.Report(new BootstrapProgress(title, "解壓縮中，請稍候…", 1.0));
            await Task.Run(
                () => ExtractExecutablesAtomically(zipPath, paths.BinDirectory, ["ffmpeg.exe", "ffprobe.exe"], cancellationToken),
                cancellationToken).ConfigureAwait(false);
        }
        finally
        {
            TryDeleteFile(zipPath);
        }
    }

    private async Task InstallDenoAsync(
        AppPaths paths,
        IProgress<BootstrapProgress> progress,
        CancellationToken cancellationToken)
    {
        const string title = "首次使用，正在準備元件 (3/3)  deno";
        string? tag = await TryResolveLatestTagAsync(DenoRepo, cancellationToken).ConfigureAwait(false);
        string baseUrl = BuildReleaseDownloadBaseUrl(DenoRepo, tag);

        string? expectedHash = await TryFetchChecksumAsync(
            baseUrl + DenoAsset + ".sha256sum",
            DenoAsset,
            cancellationToken).ConfigureAwait(false);

        string zipPath = Path.Combine(Path.GetTempPath(), $"ytd_deno_{Guid.NewGuid():N}.zip");
        try
        {
            await DownloadFileAsync(
                baseUrl + DenoAsset,
                zipPath,
                title,
                expectedHash,
                expectExecutableHeader: false,
                progress,
                cancellationToken).ConfigureAwait(false);

            progress.Report(new BootstrapProgress(title, "解壓縮中，請稍候…", 1.0));
            await Task.Run(
                () => ExtractExecutablesAtomically(zipPath, paths.BinDirectory, ["deno.exe"], cancellationToken),
                cancellationToken).ConfigureAwait(false);
        }
        finally
        {
            TryDeleteFile(zipPath);
        }
    }

    private async Task<string?> TryResolveLatestTagAsync(string repo, CancellationToken cancellationToken)
    {
        try
        {
            using var req = new HttpRequestMessage(HttpMethod.Head, $"https://github.com/{repo}/releases/latest");
            using var resp = await _noRedirectHttp.SendAsync(req, cancellationToken).ConfigureAwait(false);
            Uri? location = resp.Headers.Location;
            if (location is null)
            {
                return null;
            }

            string path = location.IsAbsoluteUri ? location.AbsolutePath : location.OriginalString;
            const string marker = "/releases/tag/";
            int idx = path.IndexOf(marker, StringComparison.OrdinalIgnoreCase);
            if (idx >= 0)
            {
                string tag = path[(idx + marker.Length)..].Trim('/');
                if (!string.IsNullOrEmpty(tag))
                {
                    return tag;
                }
            }
        }
        catch (Exception ex) when (ex is HttpRequestException or TaskCanceledException)
        {
            if (cancellationToken.IsCancellationRequested)
            {
                throw;
            }

            _log($"[Bootstrap] 解析 {repo} 最新版本標籤失敗，改用 latest 連結：{ex.Message}");
        }

        return null;
    }

    private static string BuildReleaseDownloadBaseUrl(string repo, string? tag) =>
        string.IsNullOrEmpty(tag)
            ? $"https://github.com/{repo}/releases/latest/download/"
            : $"https://github.com/{repo}/releases/download/{Uri.EscapeDataString(tag)}/";

    private async Task<string?> TryFetchChecksumAsync(
        string checksumUrl,
        string targetFileName,
        CancellationToken cancellationToken)
    {
        try
        {
            using var resp = await _http.GetAsync(checksumUrl, cancellationToken).ConfigureAwait(false);
            if (!resp.IsSuccessStatusCode)
            {
                _log($"[Bootstrap] 未取得校驗檔 ({(int)resp.StatusCode})：{checksumUrl}");
                return null;
            }

            string content = await resp.Content.ReadAsStringAsync(cancellationToken).ConfigureAwait(false);
            string? parsed = ParseSha256Sum(content, targetFileName);
            if (parsed is not null)
            {
                _log($"[Bootstrap] 已取得 {targetFileName} SHA-256 校驗值。");
            }

            return parsed;
        }
        catch (Exception ex) when (ex is HttpRequestException or TaskCanceledException)
        {
            if (cancellationToken.IsCancellationRequested)
            {
                throw;
            }

            _log($"[Bootstrap] 讀取校驗檔略過：{ex.Message}");
            return null;
        }
    }

    internal static string? ParseSha256Sum(string content, string targetFileName)
    {
        if (string.IsNullOrWhiteSpace(content))
        {
            return null;
        }

        foreach (string rawLine in content.Split('\n'))
        {
            string line = rawLine.Trim();
            if (line.Length < 64)
            {
                continue;
            }

            string[] parts = line.Split((char[]?)null, 2, StringSplitOptions.RemoveEmptyEntries);
            if (parts.Length == 0 || !IsHexSha256(parts[0]))
            {
                continue;
            }

            // 支援「僅包含雜湊值」的單檔 .sha256sum 或「<hash>  <filename>」標準格式
            if (parts.Length == 1)
            {
                return parts[0].ToLowerInvariant();
            }

            string name = parts[1].Trim().TrimStart('*');
            if (string.Equals(Path.GetFileName(name), targetFileName, StringComparison.OrdinalIgnoreCase))
            {
                return parts[0].ToLowerInvariant();
            }
        }

        return null;
    }

    private static bool IsHexSha256(string candidate)
    {
        if (candidate.Length != 64)
        {
            return false;
        }

        foreach (char c in candidate)
        {
            bool hex = (c >= '0' && c <= '9') || (c >= 'a' && c <= 'f') || (c >= 'A' && c <= 'F');
            if (!hex)
            {
                return false;
            }
        }

        return true;
    }

    private async Task DownloadFileAsync(
        string url,
        string destinationPath,
        string title,
        string? expectedSha256,
        bool expectExecutableHeader,
        IProgress<BootstrapProgress> progress,
        CancellationToken cancellationToken)
    {
        progress.Report(new BootstrapProgress(title, "連線中…", 0));
        string tempPath = destinationPath + $".{Guid.NewGuid():N}.part";

        try
        {
            using var resp = await _http.GetAsync(url, HttpCompletionOption.ResponseHeadersRead, cancellationToken).ConfigureAwait(false);
            resp.EnsureSuccessStatusCode();

            long totalBytes = resp.Content.Headers.ContentLength ?? -1;
            using var hasher = IncrementalHash.CreateHash(HashAlgorithmName.SHA256);

            await using (Stream remoteStream = await resp.Content.ReadAsStreamAsync(cancellationToken).ConfigureAwait(false))
            await using (var fileStream = new FileStream(tempPath, FileMode.Create, FileAccess.Write, FileShare.None, 81920, useAsync: true))
            {
                byte[] buffer = new byte[81920];
                long received = 0;
                long lastReportTicks = 0;

                while (true)
                {
                    int read = await remoteStream.ReadAsync(buffer, cancellationToken).ConfigureAwait(false);
                    if (read == 0)
                    {
                        break;
                    }

                    await fileStream.WriteAsync(buffer.AsMemory(0, read), cancellationToken).ConfigureAwait(false);
                    hasher.AppendData(buffer, 0, read);
                    received += read;

                    long now = Environment.TickCount64;
                    if (now - lastReportTicks >= 80 || (totalBytes > 0 && received >= totalBytes))
                    {
                        lastReportTicks = now;
                        double fraction = totalBytes > 0 ? Math.Clamp((double)received / totalBytes, 0, 1) : 0;
                        string detail = totalBytes > 0
                            ? $"{FormatMegabytes(received)} / {FormatMegabytes(totalBytes)}"
                            : FormatMegabytes(received);
                        progress.Report(new BootstrapProgress(title, detail, fraction));
                    }
                }
            }

            if (expectedSha256 is not null)
            {
                string actual = Convert.ToHexString(hasher.GetHashAndReset()).ToLowerInvariant();
                if (!string.Equals(actual, expectedSha256, StringComparison.OrdinalIgnoreCase))
                {
                    throw new InvalidDataException($"下載檔案雜湊校驗失敗（預期 {expectedSha256[..12]}…，實際 {actual[..12]}…）。");
                }

                _log($"[Bootstrap] {Path.GetFileName(destinationPath)} SHA-256 校驗通過。");
            }

            if (expectExecutableHeader)
            {
                ValidatePeHeader(tempPath);
            }

            File.Move(tempPath, destinationPath, overwrite: true);
        }
        catch
        {
            TryDeleteFile(tempPath);
            throw;
        }
    }

    private static void ExtractExecutablesAtomically(
        string zipPath,
        string binDirectory,
        string[] requiredFileNames,
        CancellationToken cancellationToken)
    {
        var found = new HashSet<string>(StringComparer.OrdinalIgnoreCase);

        using var archive = ZipFile.OpenRead(zipPath);
        foreach (ZipArchiveEntry entry in archive.Entries)
        {
            cancellationToken.ThrowIfCancellationRequested();

            // 僅比對檔名（entry.Name），天然防禦 Zip Slip 路徑穿越攻擊
            if (Array.FindIndex(requiredFileNames, n => string.Equals(n, entry.Name, StringComparison.OrdinalIgnoreCase)) < 0)
            {
                continue;
            }

            string targetPath = Path.Combine(binDirectory, entry.Name);
            string tempPath = targetPath + $".{Guid.NewGuid():N}.part";
            try
            {
                entry.ExtractToFile(tempPath, overwrite: true);
                ValidatePeHeader(tempPath);
                File.Move(tempPath, targetPath, overwrite: true);
                found.Add(entry.Name);
            }
            catch
            {
                TryDeleteFile(tempPath);
                throw;
            }
        }

        foreach (string required in requiredFileNames)
        {
            if (!found.Contains(required))
            {
                throw new InvalidDataException($"壓縮檔內缺少必要元件：{required}");
            }
        }
    }

    private static void ValidatePeHeader(string exePath)
    {
        using var fs = new FileStream(exePath, FileMode.Open, FileAccess.Read, FileShare.Read);
        Span<byte> header = stackalloc byte[2];
        if (fs.Read(header) < 2 || header[0] != (byte)'M' || header[1] != (byte)'Z')
        {
            throw new InvalidDataException($"檔案格式無效（非有效 Windows 執行檔）：{Path.GetFileName(exePath)}");
        }
    }

    private static string FormatMegabytes(long bytes) =>
        (bytes / 1048576.0).ToString("0.0", CultureInfo.InvariantCulture) + " MB";

    private static void TryDeleteFile(string path)
    {
        try
        {
            if (File.Exists(path))
            {
                File.Delete(path);
            }
        }
        catch (IOException)
        {
        }
        catch (UnauthorizedAccessException)
        {
        }
    }

    public void Dispose()
    {
        _http.Dispose();
        _noRedirectHttp.Dispose();
    }
}
