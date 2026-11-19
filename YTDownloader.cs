using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.Drawing;
using System.Drawing.Drawing2D;
using System.IO;
using System.IO.Compression;
using System.Net;
using System.Reflection;
using System.Runtime.InteropServices;
using System.Text;
using System.Text.RegularExpressions;
using System.Threading.Tasks;
using System.Windows.Forms;

[assembly: AssemblyTitle("YT 下載器")]
[assembly: AssemblyProduct("YT 下載器")]
[assembly: AssemblyDescription("免安裝 YouTube 下載工具 (yt-dlp 圖形介面)")]
[assembly: AssemblyVersion("1.1.0.0")]
[assembly: AssemblyFileVersion("1.1.0.0")]

// =====================================================================
//  外觀：單一強調色、直角、無漸層、無陰影
// =====================================================================
static class T
{
    public static float K = 1f;
    public static int S(int v) { return (int)Math.Round(v * K); }

    static Color C(int rgb) { return Color.FromArgb((rgb >> 16) & 255, (rgb >> 8) & 255, rgb & 255); }

    public static Color Bg = C(0xEEECE7);      // 視窗底色
    public static Color Panel = C(0xF9F8F5);   // 面板 / 輸入框底
    public static Color Line = C(0xD3CFC6);    // 邊線
    public static Color Hair = C(0xE7E4DD);    // 列表分隔線
    public static Color Track = C(0xE4E0D8);   // 進度條底
    public static Color Sel = C(0xF3ECE6);     // 選取列
    public static Color Ink = C(0x1E1D1A);     // 主要文字 / 深色按鈕
    public static Color InkHi = C(0x3A3833);
    public static Color Mute = C(0x7A766D);    // 次要文字
    public static Color Faint = C(0xB5B1A8);   // 停用
    public static Color Accent = C(0xD95B30);  // 唯一強調色（進度條）
    public static Color Ok = C(0x3E7A3A);
    public static Color Bad = C(0xB02A2A);

    public static Font Ui, Bold, Small, Title, Mono;

    static string Pick(params string[] names)
    {
        var have = new HashSet<string>();
        foreach (var f in FontFamily.Families) have.Add(f.Name);
        foreach (var n in names) if (have.Contains(n)) return n;
        return names[names.Length - 1];
    }

    public static void Init()
    {
        using (var g = Graphics.FromHwnd(IntPtr.Zero)) K = g.DpiX / 96f;
        string fam = Pick("Microsoft JhengHei UI", "Microsoft JhengHei", "Segoe UI", "Microsoft YaHei UI", "Arial");
        Ui = new Font(fam, 9.5f);
        Bold = new Font(fam, 9.5f, FontStyle.Bold);
        Small = new Font(fam, 8.5f);
        Title = new Font(fam, 14f, FontStyle.Bold);
        Mono = new Font(Pick("Cascadia Mono", "Consolas", "Courier New"), 9f);
    }
}

// =====================================================================
//  自繪控制項
// =====================================================================
class Btn : Control
{
    bool hot, down;
    bool primary;
    public bool Primary { get { return primary; } set { primary = value; Invalidate(); } }

    public Btn(string text, bool primary)
    {
        SetStyle(ControlStyles.UserPaint | ControlStyles.AllPaintingInWmPaint | ControlStyles.OptimizedDoubleBuffer | ControlStyles.ResizeRedraw | ControlStyles.Selectable, true);
        Text = text; this.primary = primary; Font = T.Ui; Cursor = Cursors.Hand; Height = T.S(34);
    }
    protected override void OnTextChanged(EventArgs e) { base.OnTextChanged(e); Invalidate(); }
    protected override void OnEnabledChanged(EventArgs e) { base.OnEnabledChanged(e); Invalidate(); }
    protected override void OnMouseEnter(EventArgs e) { hot = true; Invalidate(); base.OnMouseEnter(e); }
    protected override void OnMouseLeave(EventArgs e) { hot = false; down = false; Invalidate(); base.OnMouseLeave(e); }
    protected override void OnMouseDown(MouseEventArgs e) { down = true; Focus(); Invalidate(); base.OnMouseDown(e); }
    protected override void OnMouseUp(MouseEventArgs e) { down = false; Invalidate(); base.OnMouseUp(e); }
    protected override void OnKeyDown(KeyEventArgs e)
    {
        if (e.KeyCode == Keys.Space || e.KeyCode == Keys.Enter) { OnClick(EventArgs.Empty); e.Handled = true; }
        base.OnKeyDown(e);
    }
    protected override void OnGotFocus(EventArgs e) { base.OnGotFocus(e); Invalidate(); }
    protected override void OnLostFocus(EventArgs e) { base.OnLostFocus(e); Invalidate(); }

    protected override void OnPaint(PaintEventArgs e)
    {
        var g = e.Graphics;
        Color bg, border, fg;
        if (!Enabled) { bg = T.Bg; border = T.Line; fg = T.Faint; }
        else if (primary)
        {
            bg = down ? Color.Black : (hot ? T.InkHi : T.Ink); border = bg; fg = Color.White;
        }
        else
        {
            bg = down ? T.Track : (hot ? Color.FromArgb(0xEC, 0xE9, 0xE2) : T.Panel); border = T.Line; fg = T.Ink;
        }
        using (var b = new SolidBrush(bg)) g.FillRectangle(b, ClientRectangle);
        using (var p = new Pen(border)) g.DrawRectangle(p, 0, 0, Width - 1, Height - 1);
        if (Focused && Enabled)
            using (var p = new Pen(T.Accent)) g.DrawRectangle(p, 2, 2, Width - 5, Height - 5);
        TextRenderer.DrawText(g, Text, Font, ClientRectangle, fg,
            TextFormatFlags.HorizontalCenter | TextFormatFlags.VerticalCenter | TextFormatFlags.SingleLine | TextFormatFlags.NoPrefix);
    }
}

class Seg : Control
{
    string[] items = new string[0];
    int[] w = new int[0];
    int idx, hover = -1;
    public event EventHandler Changed;

    public Seg()
    {
        SetStyle(ControlStyles.UserPaint | ControlStyles.AllPaintingInWmPaint | ControlStyles.OptimizedDoubleBuffer | ControlStyles.ResizeRedraw | ControlStyles.Selectable, true);
        Font = T.Ui; Cursor = Cursors.Hand; Height = T.S(32); TabStop = true;
    }

    public void SetItems(string[] it, int sel)
    {
        items = it; idx = Math.Max(0, Math.Min(sel, it.Length - 1));
        w = new int[it.Length];
        int tot = 0;
        for (int i = 0; i < it.Length; i++)
        {
            w[i] = TextRenderer.MeasureText(it[i], T.Ui, new Size(1000, 100), TextFormatFlags.NoPadding | TextFormatFlags.SingleLine).Width + T.S(26);
            tot += w[i];
        }
        Width = tot + 2;
        Invalidate();
    }

    public int Count { get { return items.Length; } }

    public int Index
    {
        get { return idx; }
        set { if (value != idx && value >= 0 && value < items.Length) { idx = value; Invalidate(); if (Changed != null) Changed(this, EventArgs.Empty); } }
    }

    int Hit(int mx)
    {
        int x = 1;
        for (int i = 0; i < items.Length; i++) { if (mx >= x && mx < x + w[i]) return i; x += w[i]; }
        return -1;
    }

    protected override bool IsInputKey(Keys k) { return k == Keys.Left || k == Keys.Right || base.IsInputKey(k); }
    protected override void OnKeyDown(KeyEventArgs e)
    {
        if (e.KeyCode == Keys.Left) Index = idx - 1;
        else if (e.KeyCode == Keys.Right) Index = idx + 1;
        base.OnKeyDown(e);
    }
    protected override void OnMouseMove(MouseEventArgs e) { int h = Hit(e.X); if (h != hover) { hover = h; Invalidate(); } base.OnMouseMove(e); }
    protected override void OnMouseLeave(EventArgs e) { hover = -1; Invalidate(); base.OnMouseLeave(e); }
    protected override void OnMouseDown(MouseEventArgs e) { Focus(); int h = Hit(e.X); if (h >= 0) Index = h; base.OnMouseDown(e); }
    protected override void OnGotFocus(EventArgs e) { base.OnGotFocus(e); Invalidate(); }
    protected override void OnLostFocus(EventArgs e) { base.OnLostFocus(e); Invalidate(); }

    protected override void OnPaint(PaintEventArgs e)
    {
        var g = e.Graphics;
        g.Clear(T.Panel);
        int x = 1;
        for (int i = 0; i < items.Length; i++)
        {
            var r = new Rectangle(x, 1, w[i], Height - 2);
            bool sel = i == idx;
            if (sel) using (var b = new SolidBrush(T.Ink)) g.FillRectangle(b, r);
            else if (i == hover) using (var b = new SolidBrush(Color.FromArgb(0xEC, 0xE9, 0xE2))) g.FillRectangle(b, r);
            TextRenderer.DrawText(g, items[i], Font, r, sel ? Color.White : T.Ink,
                TextFormatFlags.HorizontalCenter | TextFormatFlags.VerticalCenter | TextFormatFlags.SingleLine | TextFormatFlags.NoPadding);
            x += w[i];
            if (i < items.Length - 1 && i != idx && i + 1 != idx)
                using (var p = new Pen(T.Hair)) g.DrawLine(p, x - 1, T.S(7), x - 1, Height - T.S(8));
        }
        using (var p = new Pen(Focused ? T.Accent : T.Line)) g.DrawRectangle(p, 0, 0, Width - 1, Height - 1);
    }
}

class Chk : Control
{
    bool on;
    public event EventHandler Changed;
    public Chk(string text)
    {
        SetStyle(ControlStyles.UserPaint | ControlStyles.AllPaintingInWmPaint | ControlStyles.OptimizedDoubleBuffer | ControlStyles.ResizeRedraw | ControlStyles.Selectable, true);
        Text = text; Font = T.Ui; Cursor = Cursors.Hand; TabStop = true;
        Height = T.S(24);
        Width = T.S(16) + T.S(8) + TextRenderer.MeasureText(text, T.Ui, new Size(2000, 100), TextFormatFlags.NoPadding | TextFormatFlags.SingleLine).Width + T.S(4);
    }
    public bool Checked { get { return on; } set { if (on != value) { on = value; Invalidate(); if (Changed != null) Changed(this, EventArgs.Empty); } } }
    protected override void OnEnabledChanged(EventArgs e) { base.OnEnabledChanged(e); Invalidate(); }
    protected override void OnClick(EventArgs e) { Focus(); Checked = !on; base.OnClick(e); }
    protected override void OnKeyDown(KeyEventArgs e) { if (e.KeyCode == Keys.Space) { Checked = !on; e.Handled = true; } base.OnKeyDown(e); }
    protected override void OnGotFocus(EventArgs e) { base.OnGotFocus(e); Invalidate(); }
    protected override void OnLostFocus(EventArgs e) { base.OnLostFocus(e); Invalidate(); }
    protected override void OnPaint(PaintEventArgs e)
    {
        var g = e.Graphics;
        g.Clear(T.Bg);
        int b = T.S(16), y = (Height - b) / 2;
        var box = new Rectangle(0, y, b - 1, b - 1);
        Color edge = !Enabled ? T.Line : (on ? T.Ink : T.Mute);
        if (on && Enabled) using (var br = new SolidBrush(T.Ink)) g.FillRectangle(br, box);
        else using (var br = new SolidBrush(Enabled ? Color.White : T.Bg)) g.FillRectangle(br, box);
        using (var p = new Pen(Focused ? T.Accent : edge)) g.DrawRectangle(p, box);
        if (on)
        {
            g.SmoothingMode = SmoothingMode.AntiAlias;
            using (var p = new Pen(Enabled ? Color.White : T.Faint, Math.Max(1.6f, T.K * 1.8f)))
                g.DrawLines(p, new[] {
                    new PointF(box.Left + b * 0.22f, y + b * 0.52f),
                    new PointF(box.Left + b * 0.43f, y + b * 0.72f),
                    new PointF(box.Left + b * 0.78f, y + b * 0.28f) });
        }
        TextRenderer.DrawText(g, Text, Font, new Rectangle(b + T.S(8), 0, Width - b - T.S(8), Height), Enabled ? T.Ink : T.Faint,
            TextFormatFlags.Left | TextFormatFlags.VerticalCenter | TextFormatFlags.SingleLine | TextFormatFlags.NoPadding | TextFormatFlags.NoPrefix);
    }
}

class Bar : Control
{
    public double Value;
    public Color Fill = T.Accent;
    public Bar() { SetStyle(ControlStyles.UserPaint | ControlStyles.AllPaintingInWmPaint | ControlStyles.OptimizedDoubleBuffer, true); Height = T.S(6); }
    protected override void OnPaint(PaintEventArgs e)
    {
        e.Graphics.Clear(T.Track);
        int w = (int)(Width * Math.Max(0, Math.Min(1, Value)));
        if (w > 0) using (var b = new SolidBrush(Fill)) e.Graphics.FillRectangle(b, 0, 0, w, Height);
    }
}

class Field : Panel
{
    public TextBox Box;
    public bool Err;
    [DllImport("user32.dll", CharSet = CharSet.Unicode)]
    static extern IntPtr SendMessage(IntPtr h, int msg, IntPtr w, string l);

    public Field(string hint)
    {
        SetStyle(ControlStyles.OptimizedDoubleBuffer | ControlStyles.ResizeRedraw, true);
        BackColor = Color.White; Height = T.S(36);
        Box = new TextBox();
        Box.BorderStyle = BorderStyle.None; Box.Font = T.Ui; Box.BackColor = Color.White; Box.ForeColor = T.Ink;
        Controls.Add(Box);
        Box.GotFocus += delegate { Invalidate(); };
        Box.LostFocus += delegate { Invalidate(); };
        Box.HandleCreated += delegate { try { SendMessage(Box.Handle, 0x1501, (IntPtr)1, hint); } catch { } };
        Resize += delegate { Relayout(); };
        Relayout();
    }
    void Relayout()
    {
        Box.Left = T.S(10); Box.Width = Math.Max(10, Width - T.S(20));
        Box.Top = Math.Max(0, (Height - Box.Height) / 2);
    }
    protected override void OnPaint(PaintEventArgs e)
    {
        Color c = Err ? T.Bad : (Box.Focused ? T.Ink : T.Line);
        using (var p = new Pen(c)) e.Graphics.DrawRectangle(p, 0, 0, Width - 1, Height - 1);
    }
}

// =====================================================================
//  佇列資料與清單
// =====================================================================
class Job
{
    public string Url, Title, Dir, Cookies, Abr, QLabel;
    public bool Mp3, Compat, Playlist, StopReq, Removed, Healed, Subs, InAux;
    public int Height;
    public int State;                    // 0 等待  1 下載中  2 完成  3 失敗  4 已停止
    public double Pct;
    public string Info = "";
    public string FinalPath, Err;
    public int Stage, ItemIdx = 1, ItemTotal = 1;
    public long LastDraw = -1000;
    public ListViewItem Item;
    public string Display { get { return string.IsNullOrEmpty(Title) ? Url : Title; } }
}

class JobList : ListView
{
    bool layouting;
    public JobList()
    {
        View = View.Details; FullRowSelect = true; OwnerDraw = true; BorderStyle = BorderStyle.None;
        HeaderStyle = ColumnHeaderStyle.Nonclickable; MultiSelect = true; HideSelection = false;
        BackColor = Color.White; Font = T.Ui; DoubleBuffered = true;
        SmallImageList = new ImageList { ImageSize = new Size(1, T.S(52)) };
        Columns.Add("名稱", 300);
        Columns.Add("格式", 100);
        Columns.Add("進度", 150);
        Columns.Add("狀態", 170);
        Resize += delegate { FitColumns(); };
    }

    public void FitColumns()
    {
        if (layouting || Columns.Count < 4) return;
        layouting = true;
        int a = T.S(110), b = T.S(150), c = T.S(190);
        int first = Math.Max(T.S(160), ClientSize.Width - a - b - c);
        Columns[1].Width = a; Columns[2].Width = b; Columns[3].Width = c; Columns[0].Width = first;
        layouting = false;
    }

    protected override void OnColumnWidthChanging(ColumnWidthChangingEventArgs e)
    {
        if (!layouting) { e.Cancel = true; e.NewWidth = Columns[e.ColumnIndex].Width; }
        base.OnColumnWidthChanging(e);
    }

    protected override void OnDrawColumnHeader(DrawListViewColumnHeaderEventArgs e)
    {
        var g = e.Graphics;
        using (var br = new SolidBrush(T.Panel)) g.FillRectangle(br, e.Bounds);
        using (var p = new Pen(T.Line)) g.DrawLine(p, e.Bounds.Left, e.Bounds.Bottom - 1, e.Bounds.Right, e.Bounds.Bottom - 1);
        var r = new Rectangle(e.Bounds.Left + T.S(12), e.Bounds.Top, e.Bounds.Width - T.S(12), e.Bounds.Height);
        TextRenderer.DrawText(g, e.Header.Text, T.Small, r, T.Mute,
            TextFormatFlags.Left | TextFormatFlags.VerticalCenter | TextFormatFlags.SingleLine | TextFormatFlags.NoPrefix);
    }

    protected override void OnDrawItem(DrawListViewItemEventArgs e) { }

    protected override void OnDrawSubItem(DrawListViewSubItemEventArgs e)
    {
        var j = e.Item.Tag as Job;
        if (j == null) return;
        var g = e.Graphics;
        var b = e.Bounds;
        if (e.ColumnIndex == 0) b = new Rectangle(b.Left, b.Top, Columns[0].Width, b.Height);
        bool sel = e.Item.Selected;
        using (var br = new SolidBrush(sel ? T.Sel : Color.White)) g.FillRectangle(br, b);
        using (var p = new Pen(T.Hair)) g.DrawLine(p, b.Left, b.Bottom - 1, b.Right, b.Bottom - 1);
        int pad = T.S(12);
        var fl = TextFormatFlags.Left | TextFormatFlags.VerticalCenter | TextFormatFlags.EndEllipsis | TextFormatFlags.NoPrefix | TextFormatFlags.SingleLine;

        Color stateColor = T.Mute;
        string status = "";
        switch (j.State)
        {
            case 0: status = "等待中"; break;
            case 1: status = j.Info; stateColor = T.Ink; break;
            case 2: status = "完成"; stateColor = T.Ok; break;
            case 3: status = j.Info; stateColor = T.Bad; break;
            case 4: status = "已停止"; break;
        }

        if (e.ColumnIndex == 0)
        {
            int half = (b.Height - 1) / 2;
            var r1 = new Rectangle(b.Left + pad, b.Top + T.S(4), b.Width - pad * 2, half - T.S(2));
            var r2 = new Rectangle(b.Left + pad, b.Top + half, b.Width - pad * 2, half - T.S(4));
            if (string.IsNullOrEmpty(j.Title))
            {
                TextRenderer.DrawText(g, j.Url, T.Ui, new Rectangle(b.Left + pad, b.Top, b.Width - pad * 2, b.Height), T.Ink, fl);
            }
            else
            {
                TextRenderer.DrawText(g, j.Title, T.Ui, r1, T.Ink, fl);
                TextRenderer.DrawText(g, j.Url, T.Small, r2, T.Mute, fl);
            }
        }
        else if (e.ColumnIndex == 1)
        {
            TextRenderer.DrawText(g, (j.Mp3 ? "MP3 · " : "MP4 · ") + j.QLabel, T.Small, new Rectangle(b.Left + pad, b.Top, b.Width - pad, b.Height), T.Mute, fl);
        }
        else if (e.ColumnIndex == 2)
        {
            int w = b.Width - pad * 2, h = T.S(5), y = b.Top + (b.Height - h) / 2;
            using (var br = new SolidBrush(T.Track)) g.FillRectangle(br, b.Left + pad, y, w, h);
            double v = j.State == 2 ? 1.0 : j.Pct;
            Color fc = j.State == 2 ? T.Ok : (j.State == 3 ? T.Bad : T.Accent);
            int fw = (int)(w * Math.Max(0, Math.Min(1, v)));
            if (fw > 0 && j.State != 0) using (var br = new SolidBrush(fc)) g.FillRectangle(br, b.Left + pad, y, fw, h);
        }
        else
        {
            TextRenderer.DrawText(g, status, T.Small, new Rectangle(b.Left + pad, b.Top, b.Width - pad - T.S(4), b.Height), stateColor, fl);
        }
    }
}

class LogForm : Form
{
    public TextBox Box;
    public LogForm()
    {
        Text = "下載記錄"; Font = T.Ui; BackColor = T.Bg;
        ClientSize = new Size(T.S(760), T.S(440)); StartPosition = FormStartPosition.CenterParent;
        Box = new TextBox();
        Box.Multiline = true; Box.ReadOnly = true; Box.ScrollBars = ScrollBars.Vertical; Box.Dock = DockStyle.Fill;
        Box.BackColor = Color.White; Box.Font = T.Mono; Box.BorderStyle = BorderStyle.None; Box.WordWrap = true;
        Controls.Add(Box);
        FormClosing += (s, e) =>
        {
            if (e.CloseReason == CloseReason.UserClosing)
            {
                e.Cancel = true;
                Hide();
            }
        };
    }
}

// =====================================================================
//  主視窗
// =====================================================================
class MainForm : Form
{
    static readonly string[] VqLabels = { "最高", "2160p", "1440p", "1080p", "720p", "480p", "360p" };
    static readonly int[] VqHeights = { 0, 2160, 1440, 1080, 720, 480, 360 };
    static readonly string[] AqLabels = { "最佳", "320K", "256K", "192K", "128K" };
    static readonly string[] AqValues = { "0", "320K", "256K", "192K", "128K" };

    static readonly Regex RxProg = new Regex(@"^\[download\]\s+(\d+(?:\.\d+)?)%(?:\s+of\s+~?\s*(\S+))?(?:\s+at\s+(\S+))?(?:\s+ETA\s+(\S+))?");
    static readonly Regex RxItem = new Regex(@"Downloading (?:item|video) (\d+) of (\d+)");
    static readonly Regex RxDest = new Regex(@"^\[download\] Destination: (.+)$");
    static readonly Regex RxMerge = new Regex(@"^\[Merger\] Merging formats into ""(.+)""$");
    static readonly Regex RxAudio = new Regex(@"^\[ExtractAudio\] Destination: (.+)$");
    static readonly Regex RxDone = new Regex(@"^\[download\] (.+) has already been downloaded");
    static readonly Regex RxUrl = new Regex(@"https?://[^\s<>""']+");
    static readonly Regex RxYt = new Regex(@"^https?://(www\.|m\.|music\.)?(youtube\.com|youtu\.be)/", RegexOptions.IgnoreCase);
    static readonly Regex RxId = new Regex(@"\s*\[[\w\-]{6,}\]$");

    static readonly HashSet<string> AuxExts = new HashSet<string>(StringComparer.OrdinalIgnoreCase)
    {
        ".vtt", ".srt", ".ass", ".ssa", ".lrc", ".ttml", ".srv1", ".srv2", ".srv3", ".json3", ".sbv",
        ".jpg", ".jpeg", ".webp", ".png", ".json", ".description"
    };

    static readonly Stopwatch Clock = Stopwatch.StartNew();
    string AppDir, BinDir, YtDlp, FfmpegExe, DenoExe, IniPath;
    Dictionary<string, string> ini = new Dictionary<string, string>();
    string saveDir, cookies = "不使用", lastClip;

    List<Job> jobs = new List<Job>();
    Job running;
    volatile int procPid;
    bool paused;
    StringBuilder logBuf = new StringBuilder();
    LogForm logForm;
    TaskCompletionSource<bool> retryTcs;

    Panel top, bottom, wrap, pathBox, setup;
    Label lblUrl, lblFmt, lblQ, lblDir, summary, lblEmpty, pathText, setupTitle, setupDetail;
    Field url;
    Btn add, chg, open, menu, clear, go, retry;
    Seg fmt, qual;
    Chk compat, plist;
    Bar setupBar;
    JobList lv;
    ContextMenuStrip settingsMenu, itemMenu;
    ToolStripMenuItem miOpenLoc, miRetry, miRemove, miCopy;
    int qIdxVideo = 0, qIdxAudio = 0;
    bool optSubs = false, optAuto = true, busyUpdate;
    long lastCheck;
    ToolStripMenuItem miSubs, miAuto;

    public MainForm()
    {
        AppDir = Path.GetDirectoryName(Application.ExecutablePath);
        BinDir = Path.Combine(AppDir, "bin");
        YtDlp = Path.Combine(BinDir, "yt-dlp.exe");
        FfmpegExe = Path.Combine(BinDir, "ffmpeg.exe");
        DenoExe = Path.Combine(BinDir, "deno.exe");
        IniPath = Path.Combine(AppDir, "settings.ini");
        LoadIni();

        Text = "YT 下載器";
        Font = T.Ui; BackColor = T.Bg; AutoScaleMode = AutoScaleMode.None;
        MinimumSize = new Size(T.S(780), T.S(540));
        ClientSize = new Size(T.S(920), T.S(640));
        StartPosition = FormStartPosition.CenterScreen;
        try
        {
            int gw, gh, gx, gy;
            if (int.TryParse(G("w", "0"), out gw) && int.TryParse(G("h", "0"), out gh) && gw >= T.S(700) && gh >= T.S(480))
                ClientSize = new Size(gw, gh);
            if (int.TryParse(G("x", "x"), out gx) && int.TryParse(G("y", "x"), out gy))
            {
                var probe = new Rectangle(gx, gy, 200, 100);
                foreach (var scr in Screen.AllScreens)
                    if (scr.WorkingArea.IntersectsWith(probe)) { StartPosition = FormStartPosition.Manual; Location = new Point(gx, gy); break; }
            }
        }
        catch { }
        Padding = new Padding(T.S(24), T.S(20), T.S(24), T.S(16));
        KeyPreview = true; AllowDrop = true;
        try { Icon = Icon.ExtractAssociatedIcon(Application.ExecutablePath); } catch { }

        BuildUi();
        BuildMenus();
        RefreshAll();

        Shown += async (s, e) => { await EnsureTools(); await AutoUpdate(); Pump(); };
        Activated += delegate { ClipboardHint(); };
        FormClosing += delegate { SaveIni(); KillCurrent(); };
        KeyDown += OnFormKey;
        DragEnter += OnDragEnter;
        DragDrop += OnDragDrop;
    }

    // ---------------------------------------------------------------
    //  介面建立
    // ---------------------------------------------------------------
    Label MkLabel(string text, Font f, Color c)
    {
        var l = new Label();
        l.AutoSize = true; l.Text = text; l.Font = f; l.ForeColor = c; l.BackColor = Color.Transparent; l.UseMnemonic = false;
        return l;
    }

    void BuildUi()
    {
        // ---- 清單 ----
        wrap = new Panel(); wrap.Dock = DockStyle.Fill; wrap.BackColor = T.Line; wrap.Padding = new Padding(1);
        lv = new JobList(); lv.Dock = DockStyle.Fill; lv.AllowDrop = true;
        lv.DragEnter += OnDragEnter; lv.DragDrop += OnDragDrop;
        lv.KeyDown += (s, e) => { if (e.KeyCode == Keys.Delete) RemoveSelected(); };
        lv.DoubleClick += delegate
        {
            var j = SelectedJob(); if (j == null) return;
            try
            {
                if (j.State == 2 && !string.IsNullOrEmpty(j.FinalPath) && File.Exists(j.FinalPath)) Process.Start(j.FinalPath);
                else OpenSelectedLocation();
            }
            catch { }
        };
        lblEmpty = MkLabel("把 YouTube 網址貼到上方，按 Enter 加入佇列\r\n也可以直接把連結拖進這個視窗", T.Ui, T.Mute);
        lblEmpty.AutoSize = false; lblEmpty.TextAlign = ContentAlignment.MiddleCenter; lblEmpty.BackColor = Color.White;
        lv.Controls.Add(lblEmpty);
        lv.Resize += delegate { LayoutEmpty(); };
        wrap.Controls.Add(lv);

        // ---- 上方輸入區 ----
        top = new Panel(); top.Dock = DockStyle.Top; top.Height = T.S(158); top.BackColor = T.Bg;
        lblUrl = MkLabel("影片網址", T.Small, T.Mute);
        url = new Field("貼上 YouTube 網址，按 Enter 加入");
        url.Box.KeyDown += (s, e) => { if (e.KeyCode == Keys.Enter) { e.SuppressKeyPress = true; AddFromField(); } };
        add = new Btn("加入佇列", true);
        add.Click += delegate { AddFromField(); };
        lblFmt = MkLabel("格式", T.Small, T.Mute);
        fmt = new Seg();
        fmt.SetItems(new[] { "MP4  影片", "MP3  音訊" }, G("fmt", "0") == "1" ? 1 : 0);
        lblQ = MkLabel("畫質", T.Small, T.Mute);
        qual = new Seg();
        compat = new Chk("相容模式（H.264，最高 1080p，所有播放器都能播）");
        plist = new Chk("整個播放清單");
        compat.Checked = G("compat", "0") == "1";
        plist.Checked = G("playlist", "0") == "1";
        int.TryParse(G("qv", "0"), out qIdxVideo); int.TryParse(G("qa", "0"), out qIdxAudio);
        ApplyFormat(false);
        fmt.Changed += delegate { ApplyFormat(true); };
        qual.Changed += delegate
        {
            if (fmt.Index == 0) qIdxVideo = qual.Index;
            else qIdxAudio = qual.Index;
        };
        top.Controls.AddRange(new Control[] { lblUrl, url, add, lblFmt, fmt, lblQ, qual, compat, plist });
        top.Resize += delegate { LayoutTop(); };

        // ---- 下方 ----
        bottom = new Panel(); bottom.Dock = DockStyle.Bottom; bottom.Height = T.S(110); bottom.BackColor = T.Bg;
        lblDir = MkLabel("儲存位置", T.Small, T.Mute);
        pathBox = new Panel(); pathBox.BackColor = T.Panel; pathBox.Height = T.S(34);
        pathBox.Paint += (s, e) => { using (var p = new Pen(T.Line)) e.Graphics.DrawRectangle(p, 0, 0, pathBox.Width - 1, pathBox.Height - 1); };
        pathText = MkLabel("", T.Ui, T.Ink);
        pathText.AutoSize = false; pathText.AutoEllipsis = true; pathText.TextAlign = ContentAlignment.MiddleLeft;
        pathBox.Controls.Add(pathText);
        pathBox.Resize += delegate { pathText.SetBounds(T.S(10), 1, Math.Max(10, pathBox.Width - T.S(20)), pathBox.Height - 2); };
        chg = new Btn("變更…", false); chg.Click += delegate { ChooseDir(); };
        open = new Btn("開啟", false); open.Click += delegate { OpenDir(); };
        summary = MkLabel("", T.Small, T.Mute);
        menu = new Btn("設定", false); menu.Click += delegate { settingsMenu.Show(menu, 0, menu.Height); };
        clear = new Btn("清除已完成", false); clear.Click += delegate { ClearDone(); };
        go = new Btn("開始", true); go.Click += delegate { OnGo(); };
        bottom.Controls.AddRange(new Control[] { lblDir, pathBox, chg, open, summary, menu, clear, go });
        bottom.Resize += delegate { LayoutBottom(); };

        // ---- 首次執行的準備畫面 ----
        setup = new Panel(); setup.BackColor = T.Bg; setup.Visible = false;
        setupTitle = MkLabel("", T.Title, T.Ink);
        setupDetail = MkLabel("", T.Ui, T.Mute); setupDetail.AutoSize = false;
        setupBar = new Bar();
        retry = new Btn("重試", true); retry.Visible = false;
        retry.Click += delegate { if (retryTcs != null) retryTcs.TrySetResult(true); };
        setup.Controls.AddRange(new Control[] { setupTitle, setupDetail, setupBar, retry });
        setup.Resize += delegate { LayoutSetup(); };

        // 順序：Fill 先加入，再加入 Top / Bottom，最後是蓋住全部的準備畫面
        Controls.Add(wrap);
        Controls.Add(bottom);
        Controls.Add(top);
        Controls.Add(setup);
        setup.BringToFront();

        // 上下留白
        top.Height = T.S(158);
        bottom.Height = T.S(110);
        LayoutTop(); LayoutBottom(); LayoutEmpty();
        Resize += delegate { FitSetup(); };
        FitSetup();
        lv.FitColumns();
    }

    void LayoutTop()
    {
        int W = top.ClientSize.Width, bh = T.S(36);
        lblUrl.Location = new Point(0, 0);
        url.SetBounds(0, T.S(22), Math.Max(100, W - T.S(112)), bh);
        add.SetBounds(W - T.S(104), T.S(22), T.S(104), bh);
        int y2 = T.S(78);
        lblFmt.Location = new Point(0, y2 + (T.S(32) - lblFmt.Height) / 2);
        fmt.Location = new Point(lblFmt.Right + T.S(10), y2);
        lblQ.Location = new Point(fmt.Right + T.S(32), y2 + (T.S(32) - lblQ.Height) / 2);
        qual.Location = new Point(lblQ.Right + T.S(10), y2);
        int y3 = y2 + T.S(46);
        compat.Location = new Point(0, y3);
        plist.Location = new Point(compat.Right + T.S(28), y3);
    }

    void LayoutBottom()
    {
        int W = bottom.ClientSize.Width, bh = T.S(34), y1 = T.S(16);
        lblDir.Location = new Point(0, y1 + (bh - lblDir.Height) / 2);
        open.SetBounds(W - T.S(76), y1, T.S(76), bh);
        chg.SetBounds(open.Left - T.S(8) - T.S(88), y1, T.S(88), bh);
        int px = lblDir.Right + T.S(12);
        pathBox.SetBounds(px, y1, Math.Max(50, chg.Left - T.S(8) - px), bh);
        int y2 = y1 + bh + T.S(18);
        go.SetBounds(W - T.S(104), y2, T.S(104), bh);
        clear.SetBounds(go.Left - T.S(8) - T.S(112), y2, T.S(112), bh);
        menu.SetBounds(clear.Left - T.S(8) - T.S(80), y2, T.S(80), bh);
        summary.Location = new Point(0, y2 + (bh - summary.Height) / 2);
    }

    void LayoutEmpty()
    {
        int hh = T.S(30);
        lblEmpty.SetBounds(0, hh, lv.ClientSize.Width, Math.Max(10, lv.ClientSize.Height - hh));
    }

    void FitSetup()
    {
        setup.SetBounds(0, 0, ClientSize.Width, ClientSize.Height);
        LayoutSetup();
    }

    void LayoutSetup()
    {
        int w = Math.Min(T.S(480), Math.Max(T.S(260), setup.ClientSize.Width - T.S(60)));
        int x = (setup.ClientSize.Width - w) / 2, y = Math.Max(T.S(20), setup.ClientSize.Height / 2 - T.S(90));
        setupTitle.Location = new Point(x, y);
        setupBar.SetBounds(x, y + T.S(52), w, T.S(6));
        setupDetail.SetBounds(x, y + T.S(70), w, T.S(70));
        retry.SetBounds(x, y + T.S(146), T.S(96), T.S(34));
    }

    void BuildMenus()
    {
        settingsMenu = new ContextMenuStrip(); settingsMenu.Font = T.Ui;
        var ck = new ToolStripMenuItem("Cookies 來源（登入 / 年齡限制用）");
        foreach (var nm in new[] { "不使用", "chrome", "edge", "firefox", "brave" })
        {
            var it = new ToolStripMenuItem(nm); it.Tag = nm;
            it.Click += (s, e) => { cookies = (string)((ToolStripMenuItem)s).Tag; SaveIni(); };
            ck.DropDownItems.Add(it);
        }
        ck.DropDownOpening += delegate { foreach (ToolStripMenuItem it in ck.DropDownItems) it.Checked = (string)it.Tag == cookies; };
        var upd = new ToolStripMenuItem("更新 yt-dlp"); upd.Click += delegate { DoUpdate(); };
        var log = new ToolStripMenuItem("顯示記錄"); log.Click += delegate { ShowLog(); };
        miSubs = new ToolStripMenuItem("MP4 嵌入字幕（有的話）"); miSubs.Click += delegate { optSubs = !optSubs; SaveIni(); };
        miAuto = new ToolStripMenuItem("啟動時自動更新 yt-dlp"); miAuto.Click += delegate { optAuto = !optAuto; SaveIni(); };
        var about = new ToolStripMenuItem("關於"); about.Click += delegate
        {
            MessageBox.Show(this, "YT 下載器 1.1.0\r\n\r\n下載核心：yt-dlp、ffmpeg、deno（皆為開源專案）\r\n元件放在本程式旁邊的 bin 資料夾，整個資料夾可直接帶著走。\r\n\r\n請只下載你有權下載的內容，並遵守 YouTube 服務條款與著作權規定。", "關於", MessageBoxButtons.OK, MessageBoxIcon.None);
        };
        settingsMenu.Items.AddRange(new ToolStripItem[] { ck, new ToolStripSeparator(), miSubs, miAuto, new ToolStripSeparator(), upd, log, new ToolStripSeparator(), about });
        settingsMenu.Opening += delegate { miSubs.Checked = optSubs; miAuto.Checked = optAuto; };

        itemMenu = new ContextMenuStrip(); itemMenu.Font = T.Ui;
        miOpenLoc = new ToolStripMenuItem("開啟檔案位置"); miOpenLoc.Click += delegate { OpenSelectedLocation(); };
        miCopy = new ToolStripMenuItem("複製網址"); miCopy.Click += delegate { CopySelectedUrl(); };
        miRetry = new ToolStripMenuItem("重試"); miRetry.Click += delegate { RetrySelected(); };
        miRemove = new ToolStripMenuItem("移除"); miRemove.Click += delegate { RemoveSelected(); };
        itemMenu.Items.AddRange(new ToolStripItem[] { miOpenLoc, miCopy, new ToolStripSeparator(), miRetry, miRemove });
        itemMenu.Opening += (s, e) =>
        {
            var j = SelectedJob();
            if (j == null) { e.Cancel = true; return; }
            miOpenLoc.Enabled = true;
            miRetry.Enabled = j.State == 3 || j.State == 4 || j.State == 2;
        };
        lv.ContextMenuStrip = itemMenu;
    }

    // ---------------------------------------------------------------
    //  設定檔
    // ---------------------------------------------------------------
    string G(string k, string d) { string v; return ini.TryGetValue(k, out v) ? v : d; }

    void LoadIni()
    {
        try
        {
            if (File.Exists(IniPath))
                foreach (var line in File.ReadAllLines(IniPath, Encoding.UTF8))
                {
                    int i = line.IndexOf('=');
                    if (i > 0) ini[line.Substring(0, i).Trim()] = line.Substring(i + 1).Trim();
                }
        }
        catch { }
        saveDir = G("dir", Path.Combine(AppDir, "Downloads"));
        cookies = G("cookies", "不使用");
        optSubs = G("subs", "0") == "1";
        optAuto = G("autoupdate", "1") == "1";
        long.TryParse(G("lastcheck", "0"), out lastCheck);
    }

    void SaveIni()
    {
        try
        {
            if (qual != null && qual.Count > 0)
            {
                if (fmt.Index == 0) qIdxVideo = qual.Index;
                else qIdxAudio = qual.Index;
            }
            var sb = new StringBuilder();
            sb.AppendLine("dir=" + saveDir);
            sb.AppendLine("fmt=" + (fmt.Index));
            sb.AppendLine("qv=" + qIdxVideo);
            sb.AppendLine("qa=" + qIdxAudio);
            sb.AppendLine("compat=" + (compat.Checked ? "1" : "0"));
            sb.AppendLine("playlist=" + (plist.Checked ? "1" : "0"));
            sb.AppendLine("cookies=" + cookies);
            sb.AppendLine("subs=" + (optSubs ? "1" : "0"));
            sb.AppendLine("autoupdate=" + (optAuto ? "1" : "0"));
            sb.AppendLine("lastcheck=" + lastCheck);
            if (WindowState == FormWindowState.Normal)
            {
                sb.AppendLine("w=" + ClientSize.Width); sb.AppendLine("h=" + ClientSize.Height);
                sb.AppendLine("x=" + Left); sb.AppendLine("y=" + Top);
            }
            else
            {
                foreach (var k in new[] { "w", "h", "x", "y" }) if (ini.ContainsKey(k)) sb.AppendLine(k + "=" + ini[k]);
            }
            File.WriteAllText(IniPath, sb.ToString(), Encoding.UTF8);
        }
        catch { }
    }

    // ---------------------------------------------------------------
    //  選項切換
    // ---------------------------------------------------------------
    void ApplyFormat(bool relayout)
    {
        if (qual.Count > 0)
        {
            if (lastWasVideo) qIdxVideo = qual.Index; else qIdxAudio = qual.Index;
        }
        bool video = fmt.Index == 0;
        lastWasVideo = video;
        qual.SetItems(video ? VqLabels : AqLabels, video ? qIdxVideo : qIdxAudio);
        lblQ.Text = video ? "畫質" : "音質";
        compat.Enabled = video;
        if (relayout) LayoutTop();
    }
    bool lastWasVideo = true;

    void ChooseDir()
    {
        using (var d = new FolderBrowserDialog())
        {
            d.SelectedPath = saveDir; d.Description = "選擇下載檔案的儲存位置";
            if (d.ShowDialog(this) == DialogResult.OK) { saveDir = d.SelectedPath; RefreshAll(); SaveIni(); }
        }
    }

    void OpenDir()
    {
        try
        {
            if (!Directory.Exists(saveDir)) Directory.CreateDirectory(saveDir);
            Process.Start("explorer.exe", "\"" + saveDir + "\"");
        }
        catch (Exception ex) { MessageBox.Show(this, ex.Message, "無法開啟資料夾"); }
    }

    // ---------------------------------------------------------------
    //  加入網址
    // ---------------------------------------------------------------
    void AddFromField()
    {
        if (!AddUrls(url.Box.Text))
        {
            url.Err = true; url.Invalidate();
            var t = new Timer(); t.Interval = 800;
            t.Tick += (s, e) => { url.Err = false; url.Invalidate(); t.Stop(); t.Dispose(); };
            t.Start();
            return;
        }
        url.Box.Clear();
        url.Box.Focus();
    }

    bool AddUrls(string text)
    {
        if (string.IsNullOrEmpty(text)) return false;
        var seen = new HashSet<string>();
        int n = 0, dup = 0;
        foreach (Match m in RxUrl.Matches(text))
        {
            string u = m.Value.TrimEnd('.', ',', ')', ']');
            if (!seen.Add(u)) continue;
            bool wantMp3 = fmt.Index == 1;
            if (jobs.Exists(x => x.Url == u && x.Mp3 == wantMp3 && (x.State == 0 || x.State == 1 || x.State == 4))) { dup++; continue; }
            var j = new Job();
            j.Url = u; j.Dir = saveDir; j.Cookies = cookies;
            j.Mp3 = fmt.Index == 1; j.Compat = compat.Checked && !j.Mp3; j.Playlist = plist.Checked; j.Subs = optSubs && !j.Mp3;
            if (j.Mp3) { j.Abr = AqValues[qual.Index]; j.QLabel = AqLabels[qual.Index]; }
            else { j.Height = VqHeights[qual.Index]; j.QLabel = VqLabels[qual.Index]; }
            var it = new ListViewItem(""); it.Tag = j; j.Item = it;
            it.SubItems.Add(""); it.SubItems.Add(""); it.SubItems.Add("");
            jobs.Add(j); lv.Items.Add(it);
            n++;
        }
        if (n == 0 && dup == 0) return false;
        paused = false;
        RefreshAll();
        if (dup > 0) { summary.Text += "　已在佇列中，略過 " + dup + " 項"; LayoutBottom(); }
        Pump();
        return true;
    }

    void ClipboardHint()
    {
        try
        {
            if (setup.Visible || url.Box.Text.Length > 0 || !Clipboard.ContainsText()) return;
            string t = Clipboard.GetText().Trim();
            if (t == lastClip) return;
            if (t.Length < 2000 && RxYt.IsMatch(t)) { lastClip = t; url.Box.Text = t; url.Box.SelectAll(); }
        }
        catch { }
    }

    void OnDragEnter(object s, DragEventArgs e)
    {
        e.Effect = (e.Data.GetDataPresent(DataFormats.Text) || e.Data.GetDataPresent(DataFormats.UnicodeText)) ? DragDropEffects.Copy : DragDropEffects.None;
    }

    void OnDragDrop(object s, DragEventArgs e)
    {
        string t = e.Data.GetData(DataFormats.UnicodeText) as string;
        if (t == null) t = e.Data.GetData(DataFormats.Text) as string;
        if (t != null) AddUrls(t);
    }

    void OnFormKey(object s, KeyEventArgs e)
    {
        if (e.Control && e.KeyCode == Keys.V && !url.Box.Focused && !setup.Visible)
        {
            try { if (Clipboard.ContainsText() && AddUrls(Clipboard.GetText())) e.Handled = true; } catch { }
        }
    }

    // ---------------------------------------------------------------
    //  佇列控制
    // ---------------------------------------------------------------
    void RefreshAll()
    {
        pathText.Text = saveDir;
        bool anyPending = jobs.Exists(x => x.State == 0 || x.State == 4);
        if (running != null) { go.Text = "停止"; go.Primary = false; go.Enabled = true; }
        else { go.Text = "開始"; go.Primary = true; go.Enabled = anyPending; }
        clear.Enabled = jobs.Exists(x => x.State == 2);
        lblEmpty.Visible = lv.Items.Count == 0;

        int done = 0, fail = 0;
        foreach (var j in jobs) { if (j.State == 2) done++; else if (j.State == 3) fail++; }
        if (jobs.Count == 0) summary.Text = "佇列是空的";
        else
        {
            summary.Text = "共 " + jobs.Count + " 項　完成 " + done + (fail > 0 ? "　失敗 " + fail : "");
        }
        LayoutBottom();
        UpdateTitle();
    }

    void UpdateTitle()
    {
        Text = (running != null && !running.Removed) ? ((int)(running.Pct * 100)) + "% · YT 下載器" : "YT 下載器";
    }

    void Redraw(Job j)
    {
        try { if (j.Item != null && j.Item.ListView != null) lv.RedrawItems(j.Item.Index, j.Item.Index, false); } catch { }
    }

    void OnGo()
    {
        if (running != null)
        {
            paused = true;
            running.StopReq = true;
            KillCurrent();
            return;
        }
        paused = false;
        foreach (var j in jobs) if (j.State == 4) { j.State = 0; j.Info = ""; Redraw(j); }
        RefreshAll();
        Pump();
    }

    void Pump()
    {
        if (setup.Visible || busyUpdate) return;
        if (running != null || paused) { RefreshAll(); return; }
        Job next = jobs.Find(x => x.State == 0);
        if (next == null) { RefreshAll(); return; }
        StartJob(next);
    }

    static string Quote(string a)
    {
        string s = Regex.Replace(a, @"(\\*)""", "$1$1\\\"");
        s = Regex.Replace(s, @"(\\+)$", "$1$1");
        return "\"" + s + "\"";
    }

    List<string> BuildArgs(Job j)
    {
        var a = new List<string> {
            "--newline", "--windows-filenames", "--trim-filenames", "180", "--no-mtime",
            "--retries", "10", "--fragment-retries", "10", "-N", "4",
            "--ffmpeg-location", BinDir };
        string name = j.Playlist
            ? "%(playlist_title&{}/|)s%(playlist_index&{} - |)s%(title)s [%(id)s].%(ext)s"
            : "%(title)s [%(id)s].%(ext)s";
        a.Add("-o"); a.Add(j.Dir.TrimEnd('\\', '/') + "\\" + name);
        a.Add(j.Playlist ? "--yes-playlist" : "--no-playlist");
        if (!string.IsNullOrEmpty(j.Cookies) && j.Cookies != "不使用") { a.Add("--cookies-from-browser"); a.Add(j.Cookies); }
        if (j.Mp3)
        {
            a.AddRange(new[] { "-f", "bestaudio/best", "-x", "--audio-format", "mp3", "--audio-quality", j.Abr,
                "--embed-metadata", "--embed-thumbnail", "--convert-thumbnails", "jpg" });
        }
        else
        {
            int maxH = j.Compat ? (j.Height > 0 ? Math.Min(j.Height, 1080) : 1080) : j.Height;
            string f = maxH > 0
                ? string.Format("bv*[height<={0}]+ba/b[height<={0}]/bv*+ba/b", maxH)
                : "bv*+ba/b";
            a.AddRange(new[] { "-f", f, "--merge-output-format", "mp4/mkv" });
            if (j.Compat) a.AddRange(new[] { "-S", "vcodec:h264,res,acodec:m4a" });
            if (j.Subs) a.AddRange(new[] { "--write-subs", "--embed-subs", "--sub-langs", "zh-Hant,zh-TW,zh-Hans,zh,en" });
        }
        a.Add(j.Url);
        return a;
    }

    ProcessStartInfo MakePsi(string args)
    {
        var psi = new ProcessStartInfo(YtDlp, args);
        psi.UseShellExecute = false; psi.CreateNoWindow = true;
        psi.RedirectStandardOutput = true; psi.RedirectStandardError = true;
        psi.StandardOutputEncoding = Encoding.UTF8; psi.StandardErrorEncoding = Encoding.UTF8;
        psi.EnvironmentVariables["PATH"] = BinDir + ";" + Environment.GetEnvironmentVariable("PATH");
        psi.EnvironmentVariables["PYTHONIOENCODING"] = "utf-8";
        psi.EnvironmentVariables["PYTHONUTF8"] = "1";
        return psi;
    }

    void Post(Action a)
    {
        try { if (!IsDisposed && IsHandleCreated) BeginInvoke(a); } catch { }
    }

    void StartJob(Job j)
    {
        j.State = 1; j.Pct = 0; j.Info = "解析中…"; j.Err = null; j.StopReq = false;
        j.Stage = 0; j.ItemIdx = 1; j.ItemTotal = 1; j.InAux = false; j.LastDraw = -1000;
        running = j;
        Redraw(j); RefreshAll();
        Process p = null;
        try
        {
            try { Directory.CreateDirectory(j.Dir); } catch { }
            var args = BuildArgs(j);
            var psi = MakePsi(string.Join(" ", args.ConvertAll(Quote).ToArray()));
            AppendLog("> yt-dlp " + psi.Arguments);
            p = new Process(); p.StartInfo = psi;
            p.OutputDataReceived += (s, e) => { if (e.Data != null) { string d = e.Data; Post(() => OnLine(j, d)); } };
            p.ErrorDataReceived += (s, e) => { if (e.Data != null) { string d = e.Data; Post(() => OnLine(j, d)); } };
            p.Start();
            int pid = p.Id;
            procPid = pid;
            p.BeginOutputReadLine(); p.BeginErrorReadLine();
            Process procRef = p;
            p = null;
            Task.Run(() =>
            {
                int code = -1;
                try
                {
                    procRef.WaitForExit();
                    code = procRef.ExitCode;
                }
                finally
                {
                    if (procPid == pid) procPid = 0;
                    procRef.Dispose();
                }
                Post(() => OnExit(j, code));
            });
        }
        catch (Exception ex)
        {
            if (p != null) p.Dispose();
            AppendLog("啟動失敗: " + ex.Message);
            running = null; procPid = 0;
            j.State = 3; j.Info = "無法啟動 yt-dlp";
            Redraw(j); RefreshAll(); Pump();
        }
    }

    void KillCurrent()
    {
        try
        {
            int pid = procPid;
            if (pid > 0)
            {
                var psi = new ProcessStartInfo("taskkill", "/PID " + pid + " /T /F");
                psi.CreateNoWindow = true; psi.UseShellExecute = false;
                using (var kp = Process.Start(psi)) { }
            }
        }
        catch { }
    }

    void OnLine(Job j, string line)
    {
        AppendLog(line);
        if (j.Removed) return;

        Match m = RxProg.Match(line);
        if (m.Success)
        {
            if (j.InAux) return;
            double pct = double.Parse(m.Groups[1].Value, System.Globalization.CultureInfo.InvariantCulture);
            int expected = j.Mp3 ? 1 : 2;
            int st = Math.Max(1, Math.Min(j.Stage, expected));
            double inner = ((st - 1) + pct / 100.0) / expected;
            double overall = ((j.ItemIdx - 1) + inner) / Math.Max(1, j.ItemTotal);
            j.Pct = Math.Min(0.99, overall);
            string speed = m.Groups[3].Success ? m.Groups[3].Value : "";
            string eta = m.Groups[4].Success ? m.Groups[4].Value : "";
            string t = ((int)(j.Pct * 100)) + "%";
            if (j.ItemTotal > 1) t = j.ItemIdx + "/" + j.ItemTotal + "  " + t;
            if (speed.Length > 0) t += "  " + speed;
            if (eta.Length > 0 && !eta.StartsWith("Unknown")) t += "  " + eta;
            j.Info = t;
            long now = Clock.ElapsedMilliseconds;
            if (now - j.LastDraw >= 120) { j.LastDraw = now; Redraw(j); UpdateTitle(); }
            return;
        }
        if ((m = RxItem.Match(line)).Success)
        {
            j.ItemIdx = int.Parse(m.Groups[1].Value); j.ItemTotal = int.Parse(m.Groups[2].Value); j.Stage = 0; j.InAux = false;
            Redraw(j); return;
        }
        if ((m = RxDest.Match(line)).Success)
        {
            string path = m.Groups[1].Value.Trim();
            j.InAux = IsAux(path);
            if (j.InAux) return;
            j.Stage++;
            if (j.Stage == 1) j.Title = RxId.Replace(Path.GetFileNameWithoutExtension(path), "");
            j.FinalPath = path;
            Redraw(j); return;
        }
        if ((m = RxMerge.Match(line)).Success) { j.FinalPath = m.Groups[1].Value; j.Info = "合併影音…"; Redraw(j); return; }
        if ((m = RxAudio.Match(line)).Success) { j.FinalPath = m.Groups[1].Value; j.Info = "轉換 MP3…"; Redraw(j); return; }
        if ((m = RxDone.Match(line)).Success)
        {
            string path = m.Groups[1].Value.Trim();
            if (IsAux(path)) return;
            j.FinalPath = path;
            if (string.IsNullOrEmpty(j.Title)) j.Title = RxId.Replace(Path.GetFileNameWithoutExtension(j.FinalPath), "");
            Redraw(j); return;
        }
        if (line.StartsWith("[EmbedThumbnail]") || line.StartsWith("[Metadata]")) { j.Info = "寫入封面與標籤…"; Redraw(j); return; }
        if (line.StartsWith("ERROR:")) { j.Err = line.Substring(6).Trim(); return; }
    }

    static bool IsAux(string path)
    {
        try
        {
            string ext = Path.GetExtension(path);
            return !string.IsNullOrEmpty(ext) && AuxExts.Contains(ext);
        }
        catch { return false; }
    }

    static string Friendly(string e)
    {
        if (string.IsNullOrEmpty(e)) return null;
        string l = e.ToLowerInvariant();
        if (l.Contains("sign in") || l.Contains("not a bot")) return "需要登入驗證（設定 → Cookies）";
        if (l.Contains("private video")) return "這是私人影片";
        if (l.Contains("unavailable") || l.Contains("not available")) return "影片無法使用";
        if (l.Contains("unsupported url")) return "不支援的網址";
        if (l.Contains("403")) return "被拒絕 (403)，請更新 yt-dlp";
        if (l.Contains("ffmpeg")) return "ffmpeg 發生錯誤";
        if (l.Contains("urlopen") || l.Contains("timed out") || l.Contains("getaddrinfo")) return "網路連線錯誤";
        return e.Length > 36 ? e.Substring(0, 36) + "…" : e;
    }

    static bool NeedsUpdate(string err)
    {
        if (string.IsNullOrEmpty(err)) return false;
        string l = err.ToLowerInvariant();
        return l.Contains("403") || l.Contains("unable to extract") || l.Contains("nsig") ||
               l.Contains("player response") || l.Contains("no video formats");
    }

    void OnExit(Job j, int code)
    {
        if (running == j) { running = null; procPid = 0; }
        if (!j.Removed)
        {
            if (j.StopReq) { j.State = 4; j.Info = "已停止"; }
            else if (code == 0) { j.State = 2; j.Pct = 1; j.Info = "完成"; }
            else if (!j.Healed && NeedsUpdate(j.Err)) { j.Healed = true; HealAndRetry(j); return; }
            else { j.State = 3; j.Info = Friendly(j.Err) ?? ("失敗（代碼 " + code + "）"); }
            Redraw(j);
        }
        AfterJob();
    }

    // 因 YouTube 改版而失敗時：先更新 yt-dlp，再自動重試一次
    void HealAndRetry(Job j)
    {
        busyUpdate = true;
        j.State = 1; j.Info = "更新 yt-dlp 後重試…";
        Redraw(j); RefreshAll();
        Task.Run(() =>
        {
            string r;
            try { r = RunSimple(YtDlp, "-U", BinDir); } catch (Exception ex) { r = ex.Message; }
            System.Threading.Thread.Sleep(1500);
            Post(() =>
            {
                AppendLog(r);
                busyUpdate = false;
                lastCheck = DateTime.UtcNow.Ticks;
                if (!j.Removed) { j.State = 0; j.Info = ""; j.Err = null; Redraw(j); }
                RefreshAll(); Pump();
            });
        });
    }

    void AfterJob()
    {
        RefreshAll();
        Pump();
    }

    // ---------------------------------------------------------------
    //  清單操作
    // ---------------------------------------------------------------
    Job SelectedJob()
    {
        return lv.SelectedItems.Count > 0 ? lv.SelectedItems[0].Tag as Job : null;
    }

    void OpenSelectedLocation()
    {
        var j = SelectedJob(); if (j == null) return;
        try
        {
            if (!string.IsNullOrEmpty(j.FinalPath) && File.Exists(j.FinalPath))
                Process.Start("explorer.exe", "/select,\"" + j.FinalPath + "\"");
            else OpenDir();
        }
        catch { }
    }

    void CopySelectedUrl()
    {
        var sb = new StringBuilder();
        foreach (ListViewItem it in lv.SelectedItems) { var j = it.Tag as Job; if (j != null) sb.AppendLine(j.Url); }
        try { if (sb.Length > 0) Clipboard.SetText(sb.ToString().TrimEnd()); } catch { }
    }

    void RetrySelected()
    {
        foreach (ListViewItem it in lv.SelectedItems)
        {
            var j = it.Tag as Job;
            if (j != null && j.State != 1 && j.State != 0) { j.State = 0; j.Pct = 0; j.Info = ""; Redraw(j); }
        }
        paused = false; RefreshAll(); Pump();
    }

    void RemoveSelected()
    {
        var del = new List<ListViewItem>();
        foreach (ListViewItem it in lv.SelectedItems) del.Add(it);
        foreach (var it in del)
        {
            var j = it.Tag as Job;
            if (j != null)
            {
                if (j == running) { j.Removed = true; j.StopReq = true; KillCurrent(); }
                jobs.Remove(j);
            }
            lv.Items.Remove(it);
        }
        RefreshAll();
    }

    void ClearDone()
    {
        for (int i = lv.Items.Count - 1; i >= 0; i--)
        {
            var j = lv.Items[i].Tag as Job;
            if (j != null && j.State == 2) { jobs.Remove(j); lv.Items.RemoveAt(i); }
        }
        RefreshAll();
    }

    // ---------------------------------------------------------------
    //  記錄 / 更新
    // ---------------------------------------------------------------
    void AppendLog(string s)
    {
        logBuf.Append(s).Append("\r\n");
        if (logBuf.Length > 300000) logBuf.Remove(0, 100000);
        if (logForm != null && logForm.Visible) { logForm.Box.AppendText(s + "\r\n"); }
    }

    void ShowLog()
    {
        if (logForm == null) logForm = new LogForm();
        logForm.Box.Text = logBuf.ToString();
        logForm.Box.SelectionStart = logForm.Box.TextLength; logForm.Box.ScrollToCaret();
        if (!logForm.Visible) logForm.Show(this); else logForm.Activate();
    }

    static string RunSimple(string exe, string args, string binDir)
    {
        var psi = new ProcessStartInfo(exe, args);
        psi.UseShellExecute = false; psi.CreateNoWindow = true;
        psi.RedirectStandardOutput = true; psi.RedirectStandardError = true;
        psi.StandardOutputEncoding = Encoding.UTF8; psi.StandardErrorEncoding = Encoding.UTF8;
        psi.EnvironmentVariables["PATH"] = binDir + ";" + Environment.GetEnvironmentVariable("PATH");
        using (var p = Process.Start(psi))
        {
            var outTask = Task.Run(() => p.StandardOutput.ReadToEnd());
            var errTask = Task.Run(() => p.StandardError.ReadToEnd());
            p.WaitForExit();
            Task.WaitAll(outTask, errTask);
            return (outTask.Result + "\r\n" + errTask.Result).Trim();
        }
    }

    async void DoUpdate()
    {
        if (running != null) { MessageBox.Show(this, "目前正在下載，請先停止再更新。", "更新 yt-dlp"); return; }
        if (!File.Exists(YtDlp) || busyUpdate) return;
        busyUpdate = true;
        summary.Text = "正在更新 yt-dlp…"; LayoutBottom();
        string result;
        try { result = await Task.Run(() => RunSimple(YtDlp, "-U", BinDir)); await Task.Delay(1500); }
        catch (Exception ex) { result = ex.Message; }
        AppendLog(result);
        busyUpdate = false; lastCheck = DateTime.UtcNow.Ticks; SaveIni();
        RefreshAll(); Pump();
        MessageBox.Show(this, result.Length > 500 ? result.Substring(0, 500) : result, "更新 yt-dlp");
    }

    async Task AutoUpdate()
    {
        if (!optAuto || !File.Exists(YtDlp)) return;
        long now = DateTime.UtcNow.Ticks;
        if (now - lastCheck < TimeSpan.TicksPerDay * 2) return;
        busyUpdate = true;
        summary.Text = "正在檢查 yt-dlp 更新…"; LayoutBottom();
        string r;
        try { r = await Task.Run(() => RunSimple(YtDlp, "-U", BinDir)); await Task.Delay(1500); }
        catch (Exception ex) { r = ex.Message; }
        AppendLog(r);
        lastCheck = now; SaveIni();
        busyUpdate = false;
        RefreshAll();
    }

    // ---------------------------------------------------------------
    //  首次執行：下載元件
    // ---------------------------------------------------------------
    void SetupText(string title, string detail)
    {
        setupTitle.Text = title; setupDetail.Text = detail; LayoutSetup();
    }

    static string MB(long b) { return (b / 1048576.0).ToString("0.0") + " MB"; }

    async Task Fetch(string url, string dest, string title)
    {
        SetupText(title, "連線中…");
        setupBar.Value = 0; setupBar.Invalidate();
        string tmp = dest + ".part";
        using (var wc = new WebClient())
        {
            wc.Headers[HttpRequestHeader.UserAgent] = "Mozilla/5.0 YT-Downloader";
            wc.DownloadProgressChanged += (s, e) =>
            {
                setupBar.Value = e.TotalBytesToReceive > 0 ? (double)e.BytesReceived / e.TotalBytesToReceive : 0;
                setupBar.Invalidate();
                setupDetail.Text = MB(e.BytesReceived) + (e.TotalBytesToReceive > 0 ? " / " + MB(e.TotalBytesToReceive) : "");
            };
            await wc.DownloadFileTaskAsync(new Uri(url), tmp);
        }
        if (File.Exists(dest)) File.Delete(dest);
        File.Move(tmp, dest);
    }

    void ExtractFrom(string zip, string[] names)
    {
        using (var z = ZipFile.OpenRead(zip))
            foreach (var en in z.Entries)
                if (Array.IndexOf(names, en.Name) >= 0)
                    en.ExtractToFile(Path.Combine(BinDir, en.Name), true);
    }

    async Task EnsureTools()
    {
        while (true)
        {
            string error = null;
            try
            {
                if (File.Exists(YtDlp) && File.Exists(FfmpegExe) && File.Exists(DenoExe)) { setup.Visible = false; return; }
                setup.Visible = true; setup.BringToFront(); retry.Visible = false;
                Directory.CreateDirectory(BinDir);
                if (!File.Exists(YtDlp))
                {
                    await Fetch("https://github.com/yt-dlp/yt-dlp/releases/latest/download/yt-dlp.exe", YtDlp, "首次使用，正在準備元件 (1/3)  yt-dlp");
                    lastCheck = DateTime.UtcNow.Ticks; SaveIni();
                }
                if (!File.Exists(FfmpegExe))
                {
                    string zip = Path.Combine(Path.GetTempPath(), "ytd_ffmpeg.zip");
                    await Fetch("https://github.com/yt-dlp/FFmpeg-Builds/releases/latest/download/ffmpeg-master-latest-win64-gpl.zip", zip, "首次使用，正在準備元件 (2/3)  ffmpeg");
                    SetupText("首次使用，正在準備元件 (2/3)  ffmpeg", "解壓縮中，請稍候…");
                    await Task.Run(() => ExtractFrom(zip, new[] { "ffmpeg.exe", "ffprobe.exe" }));
                    try { File.Delete(zip); } catch { }
                }
                if (!File.Exists(DenoExe))
                {
                    string zip = Path.Combine(Path.GetTempPath(), "ytd_deno.zip");
                    await Fetch("https://github.com/denoland/deno/releases/latest/download/deno-x86_64-pc-windows-msvc.zip", zip, "首次使用，正在準備元件 (3/3)  deno");
                    await Task.Run(() => ExtractFrom(zip, new[] { "deno.exe" }));
                    try { File.Delete(zip); } catch { }
                }
                setup.Visible = false;
                return;
            }
            catch (Exception ex) { error = ex.Message; }

            SetupText("元件下載失敗", error + "\r\n\r\n請確認網路連線後按「重試」。");
            retry.Visible = true;
            retryTcs = new TaskCompletionSource<bool>();
            await retryTcs.Task;
        }
    }
}

static class Program
{
    [DllImport("user32.dll")] static extern bool SetProcessDPIAware();

    [STAThread]
    static void Main()
    {
        try { SetProcessDPIAware(); } catch { }
        try { ServicePointManager.SecurityProtocol = (SecurityProtocolType)3072; } catch { }
        Application.EnableVisualStyles();
        Application.SetCompatibleTextRenderingDefault(false);
        Application.ThreadException += (s, e) => MessageBox.Show(e.Exception.Message, "YT 下載器", MessageBoxButtons.OK, MessageBoxIcon.Error);
        T.Init();
        Application.Run(new MainForm());
    }
}
