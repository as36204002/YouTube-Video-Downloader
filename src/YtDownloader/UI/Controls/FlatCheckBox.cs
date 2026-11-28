using System.Drawing.Drawing2D;

namespace YtDownloader.UI.Controls;

public sealed class FlatCheckBox : Control
{
    private bool _checked;

    public event EventHandler? CheckedChanged;

    public FlatCheckBox(string text)
    {
        SetStyle(
            ControlStyles.UserPaint |
            ControlStyles.AllPaintingInWmPaint |
            ControlStyles.OptimizedDoubleBuffer |
            ControlStyles.ResizeRedraw |
            ControlStyles.Selectable,
            true);
        SetStyle(ControlStyles.StandardDoubleClick, false);

        Text = text;
        Font = Theme.UiFont;
        Cursor = Cursors.Hand;
        TabStop = true;
        AccessibleRole = AccessibleRole.CheckButton;
        AccessibleName = text;
        RecalculateSize();
    }

    public bool Checked
    {
        get => _checked;
        set
        {
            if (_checked != value)
            {
                _checked = value;
                Invalidate();
                CheckedChanged?.Invoke(this, EventArgs.Empty);
            }
        }
    }

    public void RecalculateSize()
    {
        Height = Theme.Scale(24);
        const TextFormatFlags flags = TextFormatFlags.NoPadding | TextFormatFlags.SingleLine | TextFormatFlags.NoPrefix;
        int textWidth;
        if (IsHandleCreated)
        {
            using Graphics g = CreateGraphics();
            textWidth = TextRenderer.MeasureText(g, Text, Font, new Size(2000, 100), flags).Width;
        }
        else
        {
            textWidth = TextRenderer.MeasureText(Text, Font, new Size(2000, 100), flags).Width;
        }

        Width = Theme.Scale(16) + Theme.Scale(8) + textWidth + Theme.Scale(4);
    }

    protected override void OnEnabledChanged(EventArgs e)
    {
        base.OnEnabledChanged(e);
        Invalidate();
    }

    protected override void OnClick(EventArgs e)
    {
        Focus();
        Checked = !_checked;
        base.OnClick(e);
    }

    protected override void OnKeyDown(KeyEventArgs e)
    {
        if (e.KeyCode == Keys.Space)
        {
            Checked = !_checked;
            e.Handled = true;
        }

        base.OnKeyDown(e);
    }

    protected override void OnGotFocus(EventArgs e)
    {
        base.OnGotFocus(e);
        Invalidate();
    }

    protected override void OnLostFocus(EventArgs e)
    {
        base.OnLostFocus(e);
        Invalidate();
    }

    protected override void OnPaint(PaintEventArgs e)
    {
        Graphics g = e.Graphics;
        g.Clear(Theme.Background);

        int boxSize = Theme.Scale(16);
        int y = (Height - boxSize) / 2;
        var box = new Rectangle(0, y, boxSize - 1, boxSize - 1);

        Color edge = !Enabled ? Theme.Border : (_checked ? Theme.Ink : Theme.Muted);
        Color fill = _checked && Enabled ? Theme.Ink : (Enabled ? Color.White : Theme.Background);

        using (var brush = new SolidBrush(fill))
        {
            g.FillRectangle(brush, box);
        }

        using (var pen = new Pen(Focused ? Theme.Accent : edge))
        {
            g.DrawRectangle(pen, box);
        }

        if (_checked)
        {
            SmoothingMode previousMode = g.SmoothingMode;
            g.SmoothingMode = SmoothingMode.AntiAlias;
            using (var checkPen = new Pen(Enabled ? Color.White : Theme.Disabled, Math.Max(1.6f, Theme.DpiScale * 1.8f)))
            {
                g.DrawLines(checkPen,
                [
                    new PointF(box.Left + boxSize * 0.22f, y + boxSize * 0.52f),
                    new PointF(box.Left + boxSize * 0.43f, y + boxSize * 0.72f),
                    new PointF(box.Left + boxSize * 0.78f, y + boxSize * 0.28f)
                ]);
            }

            g.SmoothingMode = previousMode;
        }

        var textRect = new Rectangle(boxSize + Theme.Scale(8), 0, Width - boxSize - Theme.Scale(8), Height);
        TextRenderer.DrawText(
            g,
            Text,
            Font,
            textRect,
            Enabled ? Theme.Ink : Theme.Disabled,
            TextFormatFlags.Left |
            TextFormatFlags.VerticalCenter |
            TextFormatFlags.SingleLine |
            TextFormatFlags.NoPadding |
            TextFormatFlags.NoPrefix);
    }
}
