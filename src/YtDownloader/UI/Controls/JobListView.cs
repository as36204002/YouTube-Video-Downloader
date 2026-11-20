using YtDownloader.Core;

namespace YtDownloader.UI.Controls;

public sealed class JobListView : ListView
{
    private readonly Dictionary<DownloadJob, ListViewItem> _itemMap = new();
    private ImageList? _rowHeightImageList;
    private bool _isFittingColumns;

    public JobListView()
    {
        View = View.Details;
        FullRowSelect = true;
        OwnerDraw = true;
        BorderStyle = BorderStyle.None;
        HeaderStyle = ColumnHeaderStyle.Nonclickable;
        MultiSelect = true;
        HideSelection = false;
        BackColor = Color.White;
        Font = Theme.UiFont;
        DoubleBuffered = true;
        AccessibleName = "下載佇列清單";

        UpdateRowHeight();

        Columns.Add("名稱", 300);
        Columns.Add("格式", 100);
        Columns.Add("進度", 150);
        Columns.Add("狀態", 170);

        Resize += (_, _) => FitColumns();
    }

    public void UpdateRowHeight()
    {
        ImageList? old = _rowHeightImageList;
        _rowHeightImageList = new ImageList { ImageSize = new Size(1, Theme.Scale(52)) };
        SmallImageList = _rowHeightImageList;
        old?.Dispose();
    }

    public void AddJob(DownloadJob job)
    {
        var item = new ListViewItem(job.DisplayTitle) { Tag = job };
        item.SubItems.Add(job.FormatBadge);
        item.SubItems.Add(string.Empty);
        item.SubItems.Add(GetStatusDisplay(job).Text);

        _itemMap[job] = item;
        Items.Add(item);
    }

    public void RefreshJob(DownloadJob job)
    {
        if (!_itemMap.TryGetValue(job, out ListViewItem? item) || item.ListView is null)
        {
            return;
        }

        // 同步文字給輔助技術（螢幕閱讀器），僅在變更時寫入避免多餘重繪
        string displayTitle = job.DisplayTitle;
        if (!string.Equals(item.Text, displayTitle, StringComparison.Ordinal))
        {
            item.Text = displayTitle;
        }

        string statusText = GetStatusDisplay(job).Text;
        if (item.SubItems.Count > 3 && !string.Equals(item.SubItems[3].Text, statusText, StringComparison.Ordinal))
        {
            item.SubItems[3].Text = statusText;
        }

        int index = item.Index;
        if (index >= 0 && index < Items.Count)
        {
            RedrawItems(index, index, false);
        }
    }

    public void RemoveJob(DownloadJob job)
    {
        if (_itemMap.Remove(job, out ListViewItem? item))
        {
            Items.Remove(item);
        }
    }

    public DownloadJob? SelectedJob =>
        SelectedItems.Count > 0 ? SelectedItems[0].Tag as DownloadJob : null;

    public List<DownloadJob> GetSelectedJobs()
    {
        var result = new List<DownloadJob>(SelectedItems.Count);
        foreach (ListViewItem item in SelectedItems)
        {
            if (item.Tag is DownloadJob job)
            {
                result.Add(job);
            }
        }

        return result;
    }

    public void FitColumns()
    {
        if (_isFittingColumns || Columns.Count < 4)
        {
            return;
        }

        _isFittingColumns = true;
        try
        {
            int formatWidth = Theme.Scale(110);
            int progressWidth = Theme.Scale(150);
            int statusWidth = Theme.Scale(190);
            int titleWidth = Math.Max(Theme.Scale(160), ClientSize.Width - formatWidth - progressWidth - statusWidth);

            Columns[1].Width = formatWidth;
            Columns[2].Width = progressWidth;
            Columns[3].Width = statusWidth;
            Columns[0].Width = titleWidth;
        }
        finally
        {
            _isFittingColumns = false;
        }
    }

    protected override void OnColumnWidthChanging(ColumnWidthChangingEventArgs e)
    {
        if (!_isFittingColumns && e.ColumnIndex >= 0 && e.ColumnIndex < Columns.Count)
        {
            e.Cancel = true;
            e.NewWidth = Columns[e.ColumnIndex].Width;
        }

        base.OnColumnWidthChanging(e);
    }

    protected override void OnDrawColumnHeader(DrawListViewColumnHeaderEventArgs e)
    {
        Graphics g = e.Graphics;
        using (var brush = new SolidBrush(Theme.Panel))
        {
            g.FillRectangle(brush, e.Bounds);
        }

        using (var pen = new Pen(Theme.Border))
        {
            g.DrawLine(pen, e.Bounds.Left, e.Bounds.Bottom - 1, e.Bounds.Right, e.Bounds.Bottom - 1);
        }

        var rect = new Rectangle(
            e.Bounds.Left + Theme.Scale(12),
            e.Bounds.Top,
            e.Bounds.Width - Theme.Scale(12),
            e.Bounds.Height);

        TextRenderer.DrawText(
            g,
            e.Header?.Text ?? string.Empty,
            Theme.SmallFont,
            rect,
            Theme.Muted,
            TextFormatFlags.Left |
            TextFormatFlags.VerticalCenter |
            TextFormatFlags.SingleLine |
            TextFormatFlags.NoPrefix);
    }

    protected override void OnDrawItem(DrawListViewItemEventArgs e)
    {
        // 所有欄位皆由 OnDrawSubItem 繪製
    }

    protected override void OnDrawSubItem(DrawListViewSubItemEventArgs e)
    {
        if (e.Item?.Tag is not DownloadJob job)
        {
            return;
        }

        Graphics g = e.Graphics;
        Rectangle bounds = e.ColumnIndex == 0
            ? new Rectangle(e.Bounds.Left, e.Bounds.Top, Columns[0].Width, e.Bounds.Height)
            : e.Bounds;

        using (var bgBrush = new SolidBrush(e.Item.Selected ? Theme.Selection : Color.White))
        {
            g.FillRectangle(bgBrush, bounds);
        }

        using (var sepPen = new Pen(Theme.Hairline))
        {
            g.DrawLine(sepPen, bounds.Left, bounds.Bottom - 1, bounds.Right, bounds.Bottom - 1);
        }

        int pad = Theme.Scale(12);
        const TextFormatFlags flags =
            TextFormatFlags.Left |
            TextFormatFlags.VerticalCenter |
            TextFormatFlags.EndEllipsis |
            TextFormatFlags.NoPrefix |
            TextFormatFlags.SingleLine;

        switch (e.ColumnIndex)
        {
            case 0:
                DrawTitleCell(g, bounds, pad, job, flags);
                break;

            case 1:
                TextRenderer.DrawText(
                    g,
                    job.FormatBadge,
                    Theme.SmallFont,
                    new Rectangle(bounds.Left + pad, bounds.Top, bounds.Width - pad, bounds.Height),
                    Theme.Muted,
                    flags);
                break;

            case 2:
                DrawProgressCell(g, bounds, pad, job);
                break;

            default:
                (string statusText, Color statusColor) = GetStatusDisplay(job);
                TextRenderer.DrawText(
                    g,
                    statusText,
                    Theme.SmallFont,
                    new Rectangle(bounds.Left + pad, bounds.Top, bounds.Width - pad - Theme.Scale(4), bounds.Height),
                    statusColor,
                    flags);
                break;
        }
    }

    private static void DrawTitleCell(Graphics g, Rectangle bounds, int pad, DownloadJob job, TextFormatFlags flags)
    {
        if (string.IsNullOrEmpty(job.Title))
        {
            TextRenderer.DrawText(
                g,
                job.Url,
                Theme.UiFont,
                new Rectangle(bounds.Left + pad, bounds.Top, bounds.Width - pad * 2, bounds.Height),
                Theme.Ink,
                flags);
            return;
        }

        int half = (bounds.Height - 1) / 2;
        var titleRect = new Rectangle(bounds.Left + pad, bounds.Top + Theme.Scale(4), bounds.Width - pad * 2, half - Theme.Scale(2));
        var urlRect = new Rectangle(bounds.Left + pad, bounds.Top + half, bounds.Width - pad * 2, half - Theme.Scale(4));

        TextRenderer.DrawText(g, job.Title, Theme.UiFont, titleRect, Theme.Ink, flags);
        TextRenderer.DrawText(g, job.Url, Theme.SmallFont, urlRect, Theme.Muted, flags);
    }

    private static void DrawProgressCell(Graphics g, Rectangle bounds, int pad, DownloadJob job)
    {
        int barWidth = bounds.Width - pad * 2;
        if (barWidth <= 0)
        {
            return;
        }

        int barHeight = Theme.Scale(5);
        int y = bounds.Top + (bounds.Height - barHeight) / 2;

        using (var trackBrush = new SolidBrush(Theme.Track))
        {
            g.FillRectangle(trackBrush, bounds.Left + pad, y, barWidth, barHeight);
        }

        if (job.State == JobState.Pending)
        {
            return;
        }

        double value = job.State == JobState.Completed ? 1.0 : job.Progress;
        Color fillColor = job.State switch
        {
            JobState.Completed => Theme.Success,
            JobState.Failed => Theme.Danger,
            _ => Theme.Accent
        };

        int fillWidth = (int)(barWidth * Math.Clamp(value, 0.0, 1.0));
        if (fillWidth > 0)
        {
            using var fillBrush = new SolidBrush(fillColor);
            g.FillRectangle(fillBrush, bounds.Left + pad, y, fillWidth, barHeight);
        }
    }

    private static (string Text, Color Color) GetStatusDisplay(DownloadJob job) => job.State switch
    {
        JobState.Pending => ("等待中", Theme.Muted),
        JobState.Downloading => (job.StatusText, Theme.Ink),
        JobState.UpdatingTool => (job.StatusText, Theme.Ink),
        JobState.Completed => ("完成", Theme.Success),
        JobState.Failed => (job.StatusText, Theme.Danger),
        JobState.Stopped => ("已停止", Theme.Muted),
        _ => (string.Empty, Theme.Muted)
    };

    protected override void Dispose(bool disposing)
    {
        if (disposing)
        {
            SmallImageList = null;
            _rowHeightImageList?.Dispose();
            _rowHeightImageList = null;
            _itemMap.Clear();
        }

        base.Dispose(disposing);
    }
}
