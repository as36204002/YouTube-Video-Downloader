using System.Runtime.InteropServices;

namespace YtDownloader.UI.Controls;

public sealed class TextField : Panel
{
    private const int EmSetCueBanner = 0x1501;

    private readonly string _placeholder;
    private bool _hasError;

    [DllImport("user32.dll", CharSet = CharSet.Unicode)]
    private static extern IntPtr SendMessage(IntPtr hWnd, int msg, IntPtr wParam, string lParam);

    public TextField(string placeholder)
    {
        _placeholder = placeholder;
        SetStyle(ControlStyles.OptimizedDoubleBuffer | ControlStyles.ResizeRedraw, true);

        BackColor = Color.White;
        Cursor = Cursors.IBeam;
        Height = Theme.Scale(36);

        InputBox = new TextBox
        {
            BorderStyle = BorderStyle.None,
            Font = Theme.UiFont,
            BackColor = Color.White,
            ForeColor = Theme.Ink,
            AccessibleName = placeholder
        };

        Controls.Add(InputBox);

        InputBox.GotFocus += (_, _) => Invalidate();
        InputBox.LostFocus += (_, _) => Invalidate();
        InputBox.HandleCreated += (_, _) => ApplyCueBanner();
        Click += (_, _) => InputBox.Focus();
        Resize += (_, _) => RelayoutInput();

        RelayoutInput();
    }

    public TextBox InputBox { get; }

    public bool HasError
    {
        get => _hasError;
        set
        {
            if (_hasError != value)
            {
                _hasError = value;
                Invalidate();
            }
        }
    }

    public void ApplyDpi()
    {
        Height = Theme.Scale(36);
        RelayoutInput();
    }

    private void ApplyCueBanner()
    {
        if (InputBox.IsHandleCreated)
        {
            SendMessage(InputBox.Handle, EmSetCueBanner, (IntPtr)1, _placeholder);
        }
    }

    private void RelayoutInput()
    {
        int horizontalPad = Theme.Scale(10);
        InputBox.Left = horizontalPad;
        InputBox.Width = Math.Max(10, Width - horizontalPad * 2);
        InputBox.Top = Math.Max(0, (Height - InputBox.Height) / 2);
    }

    protected override void OnPaint(PaintEventArgs e)
    {
        Color borderColor = _hasError ? Theme.Danger : (InputBox.Focused ? Theme.Ink : Theme.Border);
        using var pen = new Pen(borderColor);
        e.Graphics.DrawRectangle(pen, 0, 0, Width - 1, Height - 1);
    }
}
