using System.Text;

namespace YtDownloader.Core;

/// <summary>
/// 執行緒安全且具行數上限的記錄緩衝區，避免無限佔用記憶體或在字元中間截斷。
/// </summary>
public sealed class LogBuffer
{
    private readonly object _sync = new();
    private readonly Queue<string> _lines;
    private readonly int _maxLines;

    public LogBuffer(int maxLines = 3000)
    {
        ArgumentOutOfRangeException.ThrowIfNegativeOrZero(maxLines);
        _maxLines = maxLines;
        _lines = new Queue<string>(Math.Min(maxLines, 256));
    }

    public event Action<string>? LineAppended;

    public int LineCount
    {
        get
        {
            lock (_sync)
            {
                return _lines.Count;
            }
        }
    }

    public void Append(string? text)
    {
        if (text is null)
        {
            return;
        }

        // 若多行文字一次寫入，拆成逐行保存以精確控制行數上限
        string[] parts = text.Replace("\r\n", "\n").Split('\n');
        foreach (string line in parts)
        {
            lock (_sync)
            {
                while (_lines.Count >= _maxLines)
                {
                    _lines.Dequeue();
                }

                _lines.Enqueue(line);
            }

            LineAppended?.Invoke(line);
        }
    }

    public string GetSnapshot()
    {
        lock (_sync)
        {
            if (_lines.Count == 0)
            {
                return string.Empty;
            }

            var sb = new StringBuilder(_lines.Count * 48);
            foreach (string line in _lines)
            {
                sb.AppendLine(line);
            }

            return sb.ToString();
        }
    }
}
