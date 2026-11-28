using System.Globalization;
using System.Text;

namespace YtDownloader.Core;

public static class YtDlpCommandBuilder
{
    public const string TitlePrintPrefix = "__YTD_TITLE__:";
    public const string PathPrintPrefix = "__YTD_PATH__:";

    public static IReadOnlyList<string> BuildArguments(DownloadJob job, string binDirectory)
    {
        ArgumentNullException.ThrowIfNull(job);
        ArgumentException.ThrowIfNullOrWhiteSpace(binDirectory);

        var args = new List<string>
        {
            "--newline",
            "--windows-filenames",
            "--trim-filenames", "180",
            "--no-mtime",
            "--retries", "10",
            "--fragment-retries", "10",
            "-N", "4",
            "--print", $"before_dl:{TitlePrintPrefix}%(title)j",
            "--print", $"after_move:{PathPrintPrefix}%(filepath)j",
            "--no-simulate",
            "--no-quiet",
            "--ffmpeg-location", binDirectory
        };

        string template = job.DownloadPlaylist
            ? "%(playlist_title&{}/|)s%(playlist_index&{} - |)s%(title)s [%(id)s].%(ext)s"
            : "%(title)s [%(id)s].%(ext)s";

        // 使用 -P 傳遞目標資料夾，避免資料夾名稱含 '%' 時被 -o 模板引擎誤解析
        args.Add("-P");
        args.Add(NormalizeOutputDirectory(job.OutputDirectory));
        args.Add("-o");
        args.Add(template);
        args.Add(job.DownloadPlaylist ? "--yes-playlist" : "--no-playlist");

        string cookies = QualityPresets.SanitizeCookies(job.CookiesSource);
        if (!string.Equals(cookies, QualityPresets.CookiesNone, StringComparison.Ordinal))
        {
            args.Add("--cookies-from-browser");
            args.Add(cookies);
        }

        if (job.IsMp3)
        {
            args.AddRange(
            [
                "-f", "bestaudio/best",
                "-x",
                "--audio-format", "mp3",
                "--audio-quality", job.AudioBitrate,
                "--embed-metadata",
                "--embed-thumbnail",
                "--convert-thumbnails", "jpg"
            ]);
        }
        else
        {
            int maxHeight = job.CompatMode
                ? (job.MaxVideoHeight > 0 ? Math.Min(job.MaxVideoHeight, 1080) : 1080)
                : job.MaxVideoHeight;

            string formatExpr = maxHeight > 0
                ? string.Format(CultureInfo.InvariantCulture, "bv*[height<={0}]+ba/b[height<={0}]/bv*+ba/b", maxHeight)
                : "bv*+ba/b";

            args.AddRange(["-f", formatExpr, "--merge-output-format", "mp4/mkv"]);

            if (job.CompatMode)
            {
                args.AddRange(["-S", "vcodec:h264,res,acodec:m4a"]);
            }

            if (job.EmbedSubtitles)
            {
                args.AddRange(["--write-subs", "--embed-subs", "--sub-langs", "zh-Hant,zh-TW,zh-Hans,zh,en"]);
            }
        }

        // 防禦性參數終止符，確保網址永遠不會被解讀為旗標
        args.Add("--");
        args.Add(job.Url);

        return args;
    }

    public static string FormatCommandForLog(string executableName, IEnumerable<string> arguments)
    {
        var sb = new StringBuilder();
        sb.Append("> ").Append(executableName);
        foreach (string arg in arguments)
        {
            sb.Append(' ').Append(QuoteForDisplay(arg));
        }

        return sb.ToString();
    }

    private static string QuoteForDisplay(string value)
    {
        if (value.Length == 0)
        {
            return "\"\"";
        }

        bool needsQuotes = false;
        foreach (char c in value)
        {
            if (char.IsWhiteSpace(c) || c == '"')
            {
                needsQuotes = true;
                break;
            }
        }

        if (!needsQuotes)
        {
            return value;
        }

        return "\"" + value.Replace("\"", "\\\"") + "\"";
    }

    internal static string NormalizeOutputDirectory(string outputDirectory)
    {
        string trimmed = outputDirectory.Trim();
        string withoutTrailing = trimmed.TrimEnd('\\', '/');

        // 保留 Windows 磁碟根目錄尾端斜線（"D:\" 不可裁成 "D:"，否則會指向該磁碟的目前工作目錄）
        if (withoutTrailing.Length == 2 &&
            char.IsAsciiLetter(withoutTrailing[0]) &&
            withoutTrailing[1] == ':')
        {
            return withoutTrailing + "\\";
        }

        return withoutTrailing.Length > 0 ? withoutTrailing : trimmed;
    }
}
