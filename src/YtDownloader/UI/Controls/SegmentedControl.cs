namespace YtDownloader.UI.Controls;

public sealed class SegmentedControl : Control
{
    private string[] _items = Array.Empty<string>();
    private int[] _widths = Array.Empty<int>();
    private int _selectedIndex;
    private int _hoveredIndex = -1;

    public event EventHandler? SelectedIndexChanged;

    public SegmentedControl()
    {
        SetStyle(
            ControlStyles.UserPaint |
            ControlStyles.AllPaintingInWmPaint |
            ControlStyles.OptimizedDoubleBuffer |
            ControlStyles.ResizeRedraw |
            ControlStyles.Selectable,
            true);
        SetStyle(ControlStyles.StandardDoubleClick, false);

        Font = Theme.UiFont;
        Cursor = Cursors.Hand;
        Height = Theme.Scale(32);
        TabStop = true;
        AccessibleRole = AccessibleRole.Grouping;
    }

    public int Count => _items.Length;

    public int SelectedIndex
    {
        get => _selectedIndex;
        set
        {
            if (value != _selectedIndex && value >= 0 && value < _items.Length)
            {
                _selectedIndex = value;
                UpdateAccessibility();
                Invalidate();
                SelectedIndexChanged?.Invoke(this, EventArgs.Empty);
            }
        }
    }

    public void SetItems(string[] items, int selectedIndex)
    {
        _items = items ?? Array.Empty<string>();
        _selectedIndex = _items.Length > 0 ? Math.Clamp(selectedIndex, 0, _items.Length - 1) : 0;
        RecalculateSize();
        UpdateAccessibility();
        Invalidate();
    }

    public void RecalculateSize()
    {
        Height = Theme.Scale(32);
        _widths = new int[_items.Length];
        int totalWidth = 0;

        const TextFormatFlags flags = TextFormatFlags.NoPadding | TextFormatFlags.SingleLine | TextFormatFlags.NoPrefix;
        using Graphics? g = IsHandleCreated ? CreateGraphics() : null;

        for (int i = 0; i < _items.Length; i++)
        {
            Size measured = g is not null
                ? TextRenderer.MeasureText(g, _items[i], Font, new Size(1000, 100), flags)
                : TextRenderer.MeasureText(_items[i], Font, new Size(1000, 100), flags);

            _widths[i] = measured.Width + Theme.Scale(26);
            totalWidth += _widths[i];
        }

        Width = totalWidth + 2;
    }

    private void UpdateAccessibility()
    {
        if (_items.Length > 0 && _selectedIndex >= 0 && _selectedIndex < _items.Length)
        {
            AccessibleDescription = _items[_selectedIndex];
        }
    }

    private int HitTest(int mouseX)
    {
        int x = 1;
        for (int i = 0; i < _items.Length; i++)
        {
            if (mouseX >= x && mouseX < x + _widths[i])
            {
                return i;
            }

            x += _widths[i];
        }

        return -1;
    }

    protected override bool IsInputKey(Keys keyData) =>
        keyData is Keys.Left or Keys.Right || base.IsInputKey(keyData);

    protected override void OnKeyDown(KeyEventArgs e)
    {
        if (e.KeyCode == Keys.Left)
        {
            SelectedIndex = _selectedIndex - 1;
            e.Handled = true;
        }
        else if (e.KeyCode == Keys.Right)
        {
            SelectedIndex = _selectedIndex + 1;
            e.Handled = true;
        }

        base.OnKeyDown(e);
    }

    protected override void OnMouseMove(MouseEventArgs e)
    {
        int hit = HitTest(e.X);
        if (hit != _hoveredIndex)
        {
            _hoveredIndex = hit;
            Invalidate();
        }

        base.OnMouseMove(e);
    }

    protected override void OnMouseLeave(EventArgs e)
    {
        if (_hoveredIndex != -1)
        {
            _hoveredIndex = -1;
            Invalidate();
        }

        base.OnMouseLeave(e);
    }

    protected override void OnMouseDown(MouseEventArgs e)
    {
        if (e.Button == MouseButtons.Left)
        {
            Focus();
            int hit = HitTest(e.X);
            if (hit >= 0)
            {
                SelectedIndex = hit;
            }
        }

        base.OnMouseDown(e);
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
        g.Clear(Theme.Panel);

        int x = 1;
        for (int i = 0; i < _items.Length; i++)
        {
            var rect = new Rectangle(x, 1, _widths[i], Height - 2);
            bool selected = i == _selectedIndex;

            if (selected)
            {
                using var brush = new SolidBrush(Theme.Ink);
                g.FillRectangle(brush, rect);
            }
            else if (i == _hoveredIndex)
            {
                using var brush = new SolidBrush(Theme.SecondaryHover);
                g.FillRectangle(brush, rect);
            }

            TextRenderer.DrawText(
                g,
                _items[i],
                Font,
                rect,
                selected ? Color.White : Theme.Ink,
                TextFormatFlags.HorizontalCenter |
                TextFormatFlags.VerticalCenter |
                TextFormatFlags.SingleLine |
                TextFormatFlags.NoPadding |
                TextFormatFlags.NoPrefix);

            x += _widths[i];

            if (i < _items.Length - 1 && i != _selectedIndex && i + 1 != _selectedIndex)
            {
                using var sepPen = new Pen(Theme.Hairline);
                g.DrawLine(sepPen, x - 1, Theme.Scale(7), x - 1, Height - Theme.Scale(8));
            }
        }

        using var borderPen = new Pen(Focused ? Theme.Accent : Theme.Border);
        g.DrawRectangle(borderPen, 0, 0, Width - 1, Height - 1);
    }
}
