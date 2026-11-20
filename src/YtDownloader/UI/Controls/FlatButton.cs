namespace YtDownloader.UI.Controls;

public sealed class FlatButton : Control
{
    private bool _hovered;
    private bool _pressed;
    private bool _isPrimary;

    public FlatButton(string text, bool isPrimary)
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
        _isPrimary = isPrimary;
        Font = Theme.UiFont;
        Cursor = Cursors.Hand;
        Height = Theme.Scale(34);
        AccessibleRole = AccessibleRole.PushButton;
        AccessibleName = text;
    }

    public bool IsPrimary
    {
        get => _isPrimary;
        set
        {
            if (_isPrimary != value)
            {
                _isPrimary = value;
                Invalidate();
            }
        }
    }

    protected override void OnTextChanged(EventArgs e)
    {
        base.OnTextChanged(e);
        AccessibleName = Text;
        Invalidate();
    }

    protected override void OnEnabledChanged(EventArgs e)
    {
        base.OnEnabledChanged(e);
        if (!Enabled)
        {
            _hovered = false;
            _pressed = false;
        }

        Invalidate();
    }

    protected override void OnMouseEnter(EventArgs e)
    {
        _hovered = true;
        Invalidate();
        base.OnMouseEnter(e);
    }

    protected override void OnMouseLeave(EventArgs e)
    {
        _hovered = false;
        _pressed = false;
        Invalidate();
        base.OnMouseLeave(e);
    }

    protected override void OnMouseDown(MouseEventArgs e)
    {
        if (e.Button == MouseButtons.Left)
        {
            _pressed = true;
            Focus();
            Invalidate();
        }

        base.OnMouseDown(e);
    }

    protected override void OnMouseMove(MouseEventArgs e)
    {
        if (_pressed)
        {
            bool inside = ClientRectangle.Contains(e.Location);
            if (_hovered != inside)
            {
                _hovered = inside;
                Invalidate();
            }
        }

        base.OnMouseMove(e);
    }

    protected override void OnMouseUp(MouseEventArgs e)
    {
        if (e.Button == MouseButtons.Left && _pressed)
        {
            _pressed = false;
            Invalidate();
        }

        base.OnMouseUp(e);
    }

    protected override void OnKeyDown(KeyEventArgs e)
    {
        if (e.KeyCode is Keys.Space or Keys.Enter)
        {
            OnClick(EventArgs.Empty);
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
        bool activePress = _pressed && _hovered;

        Color bg;
        Color border;
        Color fg;

        if (!Enabled)
        {
            bg = Theme.Background;
            border = Theme.Border;
            fg = Theme.Disabled;
        }
        else if (_isPrimary)
        {
            bg = activePress ? Color.Black : (_hovered ? Theme.InkHover : Theme.Ink);
            border = bg;
            fg = Color.White;
        }
        else
        {
            bg = activePress ? Theme.Track : (_hovered ? Theme.SecondaryHover : Theme.Panel);
            border = Theme.Border;
            fg = Theme.Ink;
        }

        using (var brush = new SolidBrush(bg))
        {
            g.FillRectangle(brush, ClientRectangle);
        }

        using (var pen = new Pen(border))
        {
            g.DrawRectangle(pen, 0, 0, Width - 1, Height - 1);
        }

        if (Focused && Enabled)
        {
            using var focusPen = new Pen(Theme.Accent);
            g.DrawRectangle(focusPen, 2, 2, Width - 5, Height - 5);
        }

        TextRenderer.DrawText(
            g,
            Text,
            Font,
            ClientRectangle,
            fg,
            TextFormatFlags.HorizontalCenter |
            TextFormatFlags.VerticalCenter |
            TextFormatFlags.SingleLine |
            TextFormatFlags.NoPrefix);
    }
}
