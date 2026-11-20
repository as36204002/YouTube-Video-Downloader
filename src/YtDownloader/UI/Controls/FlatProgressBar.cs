namespace YtDownloader.UI.Controls;

public sealed class FlatProgressBar : Control
{
    private double _value;
    private Color _fillColor = Theme.Accent;

    public FlatProgressBar()
    {
        SetStyle(
            ControlStyles.UserPaint |
            ControlStyles.AllPaintingInWmPaint |
            ControlStyles.OptimizedDoubleBuffer |
            ControlStyles.ResizeRedraw,
            true);

        Height = Theme.Scale(6);
        AccessibleRole = AccessibleRole.ProgressBar;
    }

    public double Value
    {
        get => _value;
        set
        {
            double clamped = Math.Clamp(value, 0.0, 1.0);
            if (Math.Abs(_value - clamped) > 0.0001)
            {
                _value = clamped;
                Invalidate();
            }
        }
    }

    public Color FillColor
    {
        get => _fillColor;
        set
        {
            if (_fillColor != value)
            {
                _fillColor = value;
                Invalidate();
            }
        }
    }

    protected override void OnPaint(PaintEventArgs e)
    {
        e.Graphics.Clear(Theme.Track);
        int fillWidth = (int)(Width * _value);
        if (fillWidth > 0)
        {
            using var brush = new SolidBrush(_fillColor);
            e.Graphics.FillRectangle(brush, 0, 0, fillWidth, Height);
        }
    }
}
