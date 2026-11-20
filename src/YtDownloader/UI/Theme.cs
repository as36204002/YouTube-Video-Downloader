namespace YtDownloader.UI;

/// <summary>
/// 集中管理外觀色彩、字型與 DPI 縮放比例（單一強調色、直角、無漸層、無陰影）。
/// </summary>
public static class Theme
{
    public static float DpiScale { get; private set; } = 1f;

    public static int Scale(int value) => (int)Math.Round(value * DpiScale);

    private static Color Rgb(int rgb) =>
        Color.FromArgb((rgb >> 16) & 255, (rgb >> 8) & 255, rgb & 255);

    public static readonly Color Background = Rgb(0xEEECE7);      // 視窗底色
    public static readonly Color Panel = Rgb(0xF9F8F5);           // 面板 / 輸入框底
    public static readonly Color Border = Rgb(0xD3CFC6);          // 邊線
    public static readonly Color Hairline = Rgb(0xE7E4DD);        // 列表分隔線
    public static readonly Color Track = Rgb(0xE4E0D8);           // 進度條底
    public static readonly Color Selection = Rgb(0xF3ECE6);       // 選取列
    public static readonly Color SecondaryHover = Rgb(0xECE9E2);  // 次要按鈕滑過底色
    public static readonly Color Ink = Rgb(0x1E1D1A);             // 主要文字 / 深色按鈕
    public static readonly Color InkHover = Rgb(0x3A3833);        // 深色按鈕滑過
    public static readonly Color Muted = Rgb(0x7A766D);           // 次要文字
    public static readonly Color Disabled = Rgb(0xB5B1A8);        // 停用文字
    public static readonly Color Accent = Rgb(0xD95B30);          // 唯一強調色（進度條與焦點框）
    public static readonly Color Success = Rgb(0x3E7A3A);         // 完成狀態
    public static readonly Color Danger = Rgb(0xB02A2A);          // 錯誤狀態

    public static Font UiFont { get; private set; } = SystemFonts.MessageBoxFont!;
    public static Font SmallFont { get; private set; } = SystemFonts.MessageBoxFont!;
    public static Font TitleFont { get; private set; } = SystemFonts.MessageBoxFont!;
    public static Font MonoFont { get; private set; } = SystemFonts.DefaultFont;

    private static bool _initialized;

    public static void Initialize()
    {
        if (_initialized)
        {
            return;
        }

        using (var g = Graphics.FromHwnd(IntPtr.Zero))
        {
            DpiScale = g.DpiX / 96f;
        }

        string uiFamily = PickFontFamily("Microsoft JhengHei UI", "Microsoft JhengHei", "Segoe UI", "Microsoft YaHei UI", "Arial");
        string monoFamily = PickFontFamily("Cascadia Mono", "Consolas", "Courier New");

        UiFont = new Font(uiFamily, 9.5f, FontStyle.Regular, GraphicsUnit.Point);
        SmallFont = new Font(uiFamily, 8.5f, FontStyle.Regular, GraphicsUnit.Point);
        TitleFont = new Font(uiFamily, 14f, FontStyle.Bold, GraphicsUnit.Point);
        MonoFont = new Font(monoFamily, 9f, FontStyle.Regular, GraphicsUnit.Point);
        _initialized = true;
    }

    public static void UpdateDpi(int dpi)
    {
        if (dpi > 0)
        {
            DpiScale = dpi / 96f;
        }
    }

    public static void Dispose()
    {
        if (!_initialized)
        {
            return;
        }

        UiFont.Dispose();
        SmallFont.Dispose();
        TitleFont.Dispose();
        MonoFont.Dispose();
        _initialized = false;
    }

    private static string PickFontFamily(params string[] candidates)
    {
        var installed = new HashSet<string>(StringComparer.OrdinalIgnoreCase);
        foreach (FontFamily family in FontFamily.Families)
        {
            installed.Add(family.Name);
        }

        foreach (string name in candidates)
        {
            if (installed.Contains(name))
            {
                return name;
            }
        }

        return candidates[^1];
    }
}
