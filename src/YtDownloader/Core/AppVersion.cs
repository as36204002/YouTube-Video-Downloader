using System.Reflection;

namespace YtDownloader.Core;

/// <summary>
/// 統一由組件中繼資料取得應用程式版本號與 HTTP User-Agent，避免多處硬編碼不一致。
/// </summary>
public static class AppVersion
{
    public static string Display { get; } = ResolveDisplayVersion();

    public static string UserAgent => $"Mozilla/5.0 YT-Downloader/{Display}";

    private static string ResolveDisplayVersion()
    {
        Assembly assembly = typeof(AppVersion).Assembly;
        string? infoVersion = assembly
            .GetCustomAttribute<AssemblyInformationalVersionAttribute>()
            ?.InformationalVersion;

        string normalized = NormalizeVersion(infoVersion);
        if (normalized.Length > 0)
        {
            return normalized;
        }

        Version? version = assembly.GetName().Version;
        return version is null ? "0.0.0" : $"{version.Major}.{version.Minor}.{Math.Max(0, version.Build)}";
    }

    internal static string NormalizeVersion(string? rawVersion)
    {
        if (string.IsNullOrWhiteSpace(rawVersion))
        {
            return string.Empty;
        }

        string trimmed = rawVersion.Trim();
        int metadataIdx = trimmed.IndexOf('+');
        if (metadataIdx >= 0)
        {
            trimmed = trimmed[..metadataIdx];
        }

        return trimmed.Trim();
    }
}
