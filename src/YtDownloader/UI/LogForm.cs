using YtDownloader.Core;

namespace YtDownloader.UI;

public sealed class LogForm : Form
{
    private const int MaxDisplayedChars = 250_000;

    private readonly LogBuffer _logBuffer;
    private readonly TextBox _box;
    private bool _subscribed;

    public LogForm(LogBuffer logBuffer)
    {
        _logBuffer = logBuffer;

        Text = "下載記錄";
        Font = Theme.UiFont;
        BackColor = Theme.Background;
        ClientSize = new Size(Theme.Scale(760), Theme.Scale(440));
        StartPosition = FormStartPosition.CenterParent;

        _box = new TextBox
        {
            Multiline = true,
            ReadOnly = true,
            ScrollBars = ScrollBars.Vertical,
            Dock = DockStyle.Fill,
            BackColor = Color.White,
            ForeColor = Theme.Ink,
            Font = Theme.MonoFont,
            BorderStyle = BorderStyle.None,
            WordWrap = true,
            MaxLength = 0 // 解除預設 32KB 截斷上限
        };

        Controls.Add(_box);

        VisibleChanged += (_, _) => OnVisibilityUpdated();
        FormClosing += (_, e) =>
        {
            if (e.CloseReason == CloseReason.UserClosing)
            {
                e.Cancel = true;
                Hide();
            }
        };
    }

    public void ShowAndScrollToEnd(IWin32Window owner)
    {
        ReloadSnapshot();
        if (!Visible)
        {
            Show(owner);
        }
        else
        {
            Activate();
        }
    }

    private void ReloadSnapshot()
    {
        _box.Text = _logBuffer.GetSnapshot();
        _box.SelectionStart = _box.TextLength;
        _box.ScrollToCaret();
    }

    private void OnVisibilityUpdated()
    {
        if (Visible && !_subscribed)
        {
            _logBuffer.LineAppended += OnLogLineAppended;
            _subscribed = true;
        }
        else if (!Visible && _subscribed)
        {
            _logBuffer.LineAppended -= OnLogLineAppended;
            _subscribed = false;
        }
    }

    private void OnLogLineAppended(string line)
    {
        if (IsDisposed || !IsHandleCreated)
        {
            return;
        }

        if (InvokeRequired)
        {
            try
            {
                BeginInvoke(() => AppendLineOnUiThread(line));
            }
            catch (ObjectDisposedException)
            {
            }
            catch (InvalidOperationException)
            {
            }

            return;
        }

        AppendLineOnUiThread(line);
    }

    private void AppendLineOnUiThread(string line)
    {
        if (IsDisposed || !Visible)
        {
            return;
        }

        if (_box.TextLength > MaxDisplayedChars)
        {
            ReloadSnapshot();
            return;
        }

        _box.AppendText(line + Environment.NewLine);
    }

    protected override void Dispose(bool disposing)
    {
        if (disposing && _subscribed)
        {
            _logBuffer.LineAppended -= OnLogLineAppended;
            _subscribed = false;
        }

        base.Dispose(disposing);
    }
}
