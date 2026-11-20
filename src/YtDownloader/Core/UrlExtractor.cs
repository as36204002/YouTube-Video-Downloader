using System.Text.RegularExpressions;

namespace YtDownloader.Core;

public static partial class UrlExtractor
{
    private static readonly char[] TrailingPunctuation =
    [
        '.', ',', ')', ']', ';', ':', '!', '?',
        '。', '，', '、', '；', '：', '！', '？', '）', '】', '》', '」', '』'
    ];

    [GeneratedRegex(@"https?://[^\s<>""'，。、；：！？（）【】《》「」『』]+", RegexOptions.CultureInvariant)]
    private static partial Regex UrlPattern();

    [GeneratedRegex(@"^https?://(www\.|m\.|music\.)?(youtube\.com|youtu\.be)/", RegexOptions.IgnoreCase | RegexOptions.CultureInvariant)]
    private static partial Regex YouTubePattern();

    /// <summary>
    /// 從任意貼上或拖放文字中擷取去重後的 HTTP/HTTPS 網址清單，並移除尾端常見中英文標點。
    /// </summary>
    public static IReadOnlyList<string> ExtractUrls(string? text)
    {
        if (string.IsNullOrWhiteSpace(text))
        {
            return Array.Empty<string>();
        }

        var seen = new HashSet<string>(StringComparer.Ordinal);
        var result = new List<string>();

        foreach (Match match in UrlPattern().Matches(text))
        {
            string cleaned = match.Value.TrimEnd(TrailingPunctuation);
            if (cleaned.Length > 0 &&
                Uri.TryCreate(cleaned, UriKind.Absolute, out Uri? uri) &&
                (uri.Scheme == Uri.UriSchemeHttp || uri.Scheme == Uri.UriSchemeHttps) &&
                seen.Add(cleaned))
            {
                result.Add(cleaned);
            }
        }

        return result;
    }

    public static bool IsYouTubeUrl(string? text) =>
        !string.IsNullOrWhiteSpace(text) && YouTubePattern().IsMatch(text.Trim());
}
