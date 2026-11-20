using YtDownloader.Core;

namespace YtDownloader.Tests;

public sealed class UrlExtractorTests
{
    [Fact]
    public void ExtractUrls_ExtractsAndDeduplicatesMultipleUrls()
    {
        string input = """
            https://www.youtube.com/watch?v=dQw4w9WgXcQ
            https://youtu.be/abc12345678
            https://www.youtube.com/watch?v=dQw4w9WgXcQ
            """;

        IReadOnlyList<string> urls = UrlExtractor.ExtractUrls(input);

        Assert.Equal(2, urls.Count);
        Assert.Equal("https://www.youtube.com/watch?v=dQw4w9WgXcQ", urls[0]);
        Assert.Equal("https://youtu.be/abc12345678", urls[1]);
    }

    [Fact]
    public void ExtractUrls_StripsAsciiAndChinesePunctuation()
    {
        string input = "推薦你看這個（https://youtu.be/abc12345678），還有 https://www.youtube.com/watch?v=xyz98765432。超讚！";

        IReadOnlyList<string> urls = UrlExtractor.ExtractUrls(input);

        Assert.Equal(2, urls.Count);
        Assert.Equal("https://youtu.be/abc12345678", urls[0]);
        Assert.Equal("https://www.youtube.com/watch?v=xyz98765432", urls[1]);
    }

    [Theory]
    [InlineData("https://www.youtube.com/watch?v=abc", true)]
    [InlineData("https://youtu.be/abc", true)]
    [InlineData("https://music.youtube.com/watch?v=abc", true)]
    [InlineData("https://m.youtube.com/shorts/abc", true)]
    [InlineData("https://example.com/video", false)]
    [InlineData("not a url", false)]
    [InlineData("", false)]
    public void IsYouTubeUrl_DetectsCorrectly(string input, bool expected)
    {
        Assert.Equal(expected, UrlExtractor.IsYouTubeUrl(input));
    }
}
