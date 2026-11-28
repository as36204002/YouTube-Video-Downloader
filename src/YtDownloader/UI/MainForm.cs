using System.Diagnostics;
using System.Text;
using YtDownloader.Core;
using YtDownloader.UI.Controls;

namespace YtDownloader.UI;

public sealed class MainForm : Form
{
    private static readonly Stopwatch Clock = Stopwatch.StartNew();

    private readonly AppPaths _paths;
    private readonly AppSettings _settings;
    private readonly LogBuffer _logBuffer;
    private readonly ToolBootstrapper _bootstrapper;
    private readonly CancellationTokenSource _formCts = new();
    private readonly List<DownloadJob> _jobs = new();

    private CancellationTokenSource? _activeJobCts;
    private TaskCompletionSource<bool>? _retryTcs;
    private DownloadJob? _runningJob;
    private LogForm? _logForm;

    private bool _paused;
    private bool _isUpdatingTool;
    private bool _lastFormatWasVideo = true;
    private string? _lastClipboardUrl;

    // UI 控制項
    private Panel _topPanel = null!;
    private Panel _bottomPanel = null!;
    private Panel _listFrame = null!;
    private Panel _pathBox = null!;
    private Panel _setupOverlay = null!;

    private Label _lblUrl = null!;
    private Label _lblFormat = null!;
    private Label _lblQuality = null!;
    private Label _lblDir = null!;
    private Label _lblSummary = null!;
    private Label _lblEmpty = null!;
    private Label _lblPathText = null!;
    private Label _lblSetupTitle = null!;
    private Label _lblSetupDetail = null!;

    private TextField _urlField = null!;
    private FlatButton _btnAdd = null!;
    private FlatButton _btnChangeDir = null!;
    private FlatButton _btnOpenDir = null!;
    private FlatButton _btnSettings = null!;
    private FlatButton _btnClearDone = null!;
    private FlatButton _btnStartStop = null!;
    private FlatButton _btnRetrySetup = null!;

    private SegmentedControl _formatSeg = null!;
    private SegmentedControl _qualitySeg = null!;
    private FlatCheckBox _chkCompat = null!;
    private FlatCheckBox _chkPlaylist = null!;
    private FlatProgressBar _setupBar = null!;
    private JobListView _jobList = null!;

    private ContextMenuStrip _settingsMenu = null!;
    private ContextMenuStrip _itemMenu = null!;
    private ToolStripMenuItem _miSubs = null!;
    private ToolStripMenuItem _miAutoUpdate = null!;
    private ToolStripMenuItem _miOpenLocation = null!;
    private ToolStripMenuItem _miCopyUrl = null!;
    private ToolStripMenuItem _miRetry = null!;
    private ToolStripMenuItem _miRemove = null!;

    private System.Windows.Forms.Timer _errorFlashTimer = null!;

    public MainForm(AppPaths paths, LogBuffer logBuffer)
    {
        _paths = paths;
        _logBuffer = logBuffer;
        _bootstrapper = new ToolBootstrapper(_logBuffer.Append);
        _settings = SettingsStore.Load(_paths.SettingsPath, _paths.DefaultDownloadDirectory, _logBuffer.Append);

        Theme.UpdateDpi(DeviceDpi);

        Text = "YT 下載器";
        Font = Theme.UiFont;
        BackColor = Theme.Background;
        AutoScaleMode = AutoScaleMode.None;
        MinimumSize = new Size(Theme.Scale(780), Theme.Scale(540));
        ClientSize = new Size(Theme.Scale(920), Theme.Scale(640));
        StartPosition = FormStartPosition.CenterScreen;
        Padding = new Padding(Theme.Scale(24), Theme.Scale(20), Theme.Scale(24), Theme.Scale(16));
        KeyPreview = true;
        AllowDrop = true;

        RestoreWindowBounds();
        TryLoadExecutableIcon();

        BuildUi();
        BuildMenus();
        RefreshSummaryAndButtons();

        Shown += OnFormShown;
        Activated += (_, _) => TryPasteClipboardHint();
        FormClosing += OnFormClosingHandler;
        KeyDown += OnFormKeyDown;
        DragEnter += OnUrlDragEnter;
        DragDrop += OnUrlDragDrop;
    }

    // ---------------------------------------------------------------
    //  初始化與視窗設定
    // ---------------------------------------------------------------
    private void RestoreWindowBounds()
    {
        if (_settings.WindowWidth is int w && _settings.WindowHeight is int h &&
            w >= Theme.Scale(700) && h >= Theme.Scale(480))
        {
            ClientSize = new Size(w, h);
        }

        if (_settings.WindowX is int x && _settings.WindowY is int y)
        {
            var probe = new Rectangle(x, y, 200, 100);
            foreach (Screen screen in Screen.AllScreens)
            {
                if (screen.WorkingArea.IntersectsWith(probe))
                {
                    StartPosition = FormStartPosition.Manual;
                    Location = new Point(x, y);
                    break;
                }
            }
        }
    }

    private void TryLoadExecutableIcon()
    {
        try
        {
            string? exePath = Environment.ProcessPath;
            if (!string.IsNullOrEmpty(exePath) && File.Exists(exePath))
            {
                Icon = Icon.ExtractAssociatedIcon(exePath);
            }
        }
        catch (Exception ex)
        {
            _logBuffer.Append($"[UI] 載入圖示略過：{ex.Message}");
        }
    }

    private static Label CreateLabel(string text, Font font, Color color) => new()
    {
        AutoSize = true,
        Text = text,
        Font = font,
        ForeColor = color,
        BackColor = Color.Transparent,
        UseMnemonic = false
    };

    private void BuildUi()
    {
        _errorFlashTimer = new System.Windows.Forms.Timer { Interval = 800 };
        _errorFlashTimer.Tick += (_, _) =>
        {
            _errorFlashTimer.Stop();
            _urlField.HasError = false;
        };

        // ---- 佇列清單 ----
        _listFrame = new Panel
        {
            Dock = DockStyle.Fill,
            BackColor = Theme.Border,
            Padding = new Padding(1)
        };

        _jobList = new JobListView
        {
            Dock = DockStyle.Fill,
            AllowDrop = true
        };
        _jobList.DragEnter += OnUrlDragEnter;
        _jobList.DragDrop += OnUrlDragDrop;
        _jobList.KeyDown += (_, e) =>
        {
            if (e.KeyCode == Keys.Delete)
            {
                RemoveSelectedJobs();
            }
        };
        _jobList.DoubleClick += (_, _) => OpenSelectedJobPrimaryAction();

        _lblEmpty = CreateLabel(
            "把 YouTube 網址貼到上方，按 Enter 加入佇列\r\n也可以直接把連結拖進這個視窗",
            Theme.UiFont,
            Theme.Muted);
        _lblEmpty.AutoSize = false;
        _lblEmpty.TextAlign = ContentAlignment.MiddleCenter;
        _lblEmpty.BackColor = Color.White;

        _jobList.Controls.Add(_lblEmpty);
        _jobList.Resize += (_, _) => LayoutEmptyLabel();
        _listFrame.Controls.Add(_jobList);

        // ---- 上方輸入與格式區 ----
        _topPanel = new Panel
        {
            Dock = DockStyle.Top,
            Height = Theme.Scale(158),
            BackColor = Theme.Background
        };

        _lblUrl = CreateLabel("影片網址", Theme.SmallFont, Theme.Muted);
        _urlField = new TextField("貼上 YouTube 網址，按 Enter 加入");
        _urlField.InputBox.KeyDown += (_, e) =>
        {
            if (e.KeyCode == Keys.Enter)
            {
                e.SuppressKeyPress = true;
                AddFromInputField();
            }
        };

        _btnAdd = new FlatButton("加入佇列", isPrimary: true);
        _btnAdd.Click += (_, _) => AddFromInputField();

        _lblFormat = CreateLabel("格式", Theme.SmallFont, Theme.Muted);
        _formatSeg = new SegmentedControl { AccessibleName = "下載格式" };
        _formatSeg.SetItems(["MP4  影片", "MP3  音訊"], _settings.Format == MediaFormat.Mp3 ? 1 : 0);

        _lblQuality = CreateLabel("畫質", Theme.SmallFont, Theme.Muted);
        _qualitySeg = new SegmentedControl { AccessibleName = "畫質或音質" };

        _chkCompat = new FlatCheckBox("相容模式（H.264，最高 1080p，所有播放器都能播）")
        {
            Checked = _settings.CompatMode
        };
        _chkPlaylist = new FlatCheckBox("整個播放清單")
        {
            Checked = _settings.DownloadPlaylist
        };

        ApplyFormatSelection(relayout: false);

        _formatSeg.SelectedIndexChanged += (_, _) => ApplyFormatSelection(relayout: true);
        _qualitySeg.SelectedIndexChanged += (_, _) =>
        {
            if (_formatSeg.SelectedIndex == 0)
            {
                _settings.VideoQualityIndex = _qualitySeg.SelectedIndex;
            }
            else
            {
                _settings.AudioQualityIndex = _qualitySeg.SelectedIndex;
            }
        };

        _topPanel.Controls.AddRange(
        [
            _lblUrl, _urlField, _btnAdd,
            _lblFormat, _formatSeg, _lblQuality, _qualitySeg,
            _chkCompat, _chkPlaylist
        ]);
        _topPanel.Resize += (_, _) => LayoutTopPanel();

        // ---- 下方儲存路徑與操作列 ----
        _bottomPanel = new Panel
        {
            Dock = DockStyle.Bottom,
            Height = Theme.Scale(110),
            BackColor = Theme.Background
        };

        _lblDir = CreateLabel("儲存位置", Theme.SmallFont, Theme.Muted);
        _pathBox = new Panel
        {
            BackColor = Theme.Panel,
            Height = Theme.Scale(34)
        };
        _pathBox.Paint += (_, e) =>
        {
            using var pen = new Pen(Theme.Border);
            e.Graphics.DrawRectangle(pen, 0, 0, _pathBox.Width - 1, _pathBox.Height - 1);
        };

        _lblPathText = CreateLabel(string.Empty, Theme.UiFont, Theme.Ink);
        _lblPathText.AutoSize = false;
        _lblPathText.AutoEllipsis = true;
        _lblPathText.TextAlign = ContentAlignment.MiddleLeft;
        _pathBox.Controls.Add(_lblPathText);
        _pathBox.Resize += (_, _) =>
        {
            int pad = Theme.Scale(10);
            _lblPathText.SetBounds(pad, 1, Math.Max(10, _pathBox.Width - pad * 2), _pathBox.Height - 2);
        };

        _btnChangeDir = new FlatButton("變更…", isPrimary: false);
        _btnChangeDir.Click += (_, _) => ChooseSaveDirectory();

        _btnOpenDir = new FlatButton("開啟", isPrimary: false);
        _btnOpenDir.Click += (_, _) => OpenSaveDirectory();

        _lblSummary = CreateLabel(string.Empty, Theme.SmallFont, Theme.Muted);

        _btnSettings = new FlatButton("設定", isPrimary: false);
        _btnSettings.Click += (_, _) => _settingsMenu.Show(_btnSettings, 0, _btnSettings.Height);

        _btnClearDone = new FlatButton("清除已完成", isPrimary: false);
        _btnClearDone.Click += (_, _) => ClearCompletedJobs();

        _btnStartStop = new FlatButton("開始", isPrimary: true);
        _btnStartStop.Click += (_, _) => ToggleStartStop();

        _bottomPanel.Controls.AddRange(
        [
            _lblDir, _pathBox, _btnChangeDir, _btnOpenDir,
            _lblSummary, _btnSettings, _btnClearDone, _btnStartStop
        ]);
        _bottomPanel.Resize += (_, _) => LayoutBottomPanel();

        // ---- 首次執行的準備畫面 ----
        _setupOverlay = new Panel
        {
            BackColor = Theme.Background,
            Visible = false
        };

        _lblSetupTitle = CreateLabel(string.Empty, Theme.TitleFont, Theme.Ink);
        _lblSetupDetail = CreateLabel(string.Empty, Theme.UiFont, Theme.Muted);
        _lblSetupDetail.AutoSize = false;

        _setupBar = new FlatProgressBar();
        _btnRetrySetup = new FlatButton("重試", isPrimary: true) { Visible = false };
        _btnRetrySetup.Click += (_, _) => _retryTcs?.TrySetResult(true);

        _setupOverlay.Controls.AddRange([_lblSetupTitle, _lblSetupDetail, _setupBar, _btnRetrySetup]);
        _setupOverlay.Resize += (_, _) => LayoutSetupOverlay();

        // 加入順序：Fill 先加入，再加入 Bottom / Top，最後是覆蓋全畫面的準備層
        Controls.Add(_listFrame);
        Controls.Add(_bottomPanel);
        Controls.Add(_topPanel);
        Controls.Add(_setupOverlay);
        _setupOverlay.BringToFront();

        LayoutAll();
        Resize += (_, _) => FitSetupOverlay();
    }

    private void BuildMenus()
    {
        _settingsMenu = new ContextMenuStrip { Font = Theme.UiFont };

        var cookiesMenu = new ToolStripMenuItem("Cookies 來源（登入 / 年齡限制用）");
        foreach (string source in QualityPresets.CookieSources)
        {
            var item = new ToolStripMenuItem(source) { Tag = source };
            item.Click += (sender, _) =>
            {
                if (sender is ToolStripMenuItem clicked && clicked.Tag is string selected)
                {
                    _settings.CookiesSource = selected;
                    SaveCurrentSettings();
                }
            };
            cookiesMenu.DropDownItems.Add(item);
        }

        cookiesMenu.DropDownOpening += (_, _) =>
        {
            foreach (ToolStripMenuItem item in cookiesMenu.DropDownItems)
            {
                item.Checked = string.Equals(item.Tag as string, _settings.CookiesSource, StringComparison.OrdinalIgnoreCase);
            }
        };

        _miSubs = new ToolStripMenuItem("MP4 嵌入字幕（有的話）");
        _miSubs.Click += (_, _) =>
        {
            _settings.EmbedSubtitles = !_settings.EmbedSubtitles;
            SaveCurrentSettings();
        };

        _miAutoUpdate = new ToolStripMenuItem("啟動時自動更新 yt-dlp");
        _miAutoUpdate.Click += (_, _) =>
        {
            _settings.AutoUpdate = !_settings.AutoUpdate;
            SaveCurrentSettings();
        };

        var miManualUpdate = new ToolStripMenuItem("更新 yt-dlp");
        miManualUpdate.Click += (_, _) => _ = RunManualUpdateAsync();

        var miShowLog = new ToolStripMenuItem("顯示記錄");
        miShowLog.Click += (_, _) => ShowLogWindow();

        var miAbout = new ToolStripMenuItem("關於");
        miAbout.Click += (_, _) => MessageBox.Show(
            this,
            $"YT 下載器 {AppVersion.Display}\r\n\r\n" +
            "下載核心：yt-dlp、ffmpeg、deno（皆為開源專案）\r\n" +
            "元件放在本程式旁邊的 bin 資料夾，整個資料夾可直接帶著走。\r\n\r\n" +
            "請只下載你有權下載的內容，並遵守 YouTube 服務條款與著作權規定。",
            "關於",
            MessageBoxButtons.OK,
            MessageBoxIcon.None);

        _settingsMenu.Items.AddRange(
        [
            cookiesMenu,
            new ToolStripSeparator(),
            _miSubs,
            _miAutoUpdate,
            new ToolStripSeparator(),
            miManualUpdate,
            miShowLog,
            new ToolStripSeparator(),
            miAbout
        ]);
        _settingsMenu.Opening += (_, _) =>
        {
            _miSubs.Checked = _settings.EmbedSubtitles;
            _miAutoUpdate.Checked = _settings.AutoUpdate;
            miManualUpdate.Enabled = !_isUpdatingTool;
        };

        _itemMenu = new ContextMenuStrip { Font = Theme.UiFont };
        _miOpenLocation = new ToolStripMenuItem("開啟檔案位置");
        _miOpenLocation.Click += (_, _) => OpenSelectedJobLocation();

        _miCopyUrl = new ToolStripMenuItem("複製網址");
        _miCopyUrl.Click += (_, _) => CopySelectedUrls();

        _miRetry = new ToolStripMenuItem("重試");
        _miRetry.Click += (_, _) => RetrySelectedJobs();

        _miRemove = new ToolStripMenuItem("移除");
        _miRemove.Click += (_, _) => RemoveSelectedJobs();

        _itemMenu.Items.AddRange(
        [
            _miOpenLocation,
            _miCopyUrl,
            new ToolStripSeparator(),
            _miRetry,
            _miRemove
        ]);
        _itemMenu.Opening += (_, e) =>
        {
            List<DownloadJob> selected = _jobList.GetSelectedJobs();
            if (selected.Count == 0)
            {
                e.Cancel = true;
                return;
            }

            _miOpenLocation.Enabled = true;
            _miRetry.Enabled = selected.Exists(DownloadQueueHelper.CanRetry);
        };

        _jobList.ContextMenuStrip = _itemMenu;
    }

    // ---------------------------------------------------------------
    //  版面配置與 Per-Monitor V2 DPI 調整
    // ---------------------------------------------------------------
    protected override void OnDpiChanged(DpiChangedEventArgs e)
    {
        base.OnDpiChanged(e);
        Theme.UpdateDpi(e.DeviceDpiNew);

        MinimumSize = new Size(Theme.Scale(780), Theme.Scale(540));
        Padding = new Padding(Theme.Scale(24), Theme.Scale(20), Theme.Scale(24), Theme.Scale(16));

        _topPanel.Height = Theme.Scale(158);
        _bottomPanel.Height = Theme.Scale(110);
        _urlField.ApplyDpi();
        _formatSeg.RecalculateSize();
        _qualitySeg.RecalculateSize();
        _chkCompat.RecalculateSize();
        _chkPlaylist.RecalculateSize();
        _jobList.UpdateRowHeight();

        LayoutAll();
    }

    private void LayoutAll()
    {
        LayoutTopPanel();
        LayoutBottomPanel();
        LayoutEmptyLabel();
        FitSetupOverlay();
        _jobList.FitColumns();
    }

    private void LayoutTopPanel()
    {
        int width = _topPanel.ClientSize.Width;
        int inputHeight = Theme.Scale(36);

        _lblUrl.Location = new Point(0, 0);
        _urlField.SetBounds(0, Theme.Scale(22), Math.Max(100, width - Theme.Scale(112)), inputHeight);
        _btnAdd.SetBounds(width - Theme.Scale(104), Theme.Scale(22), Theme.Scale(104), inputHeight);

        int row2Y = Theme.Scale(78);
        _lblFormat.Location = new Point(0, row2Y + (Theme.Scale(32) - _lblFormat.Height) / 2);
        _formatSeg.Location = new Point(_lblFormat.Right + Theme.Scale(10), row2Y);
        _lblQuality.Location = new Point(_formatSeg.Right + Theme.Scale(32), row2Y + (Theme.Scale(32) - _lblQuality.Height) / 2);
        _qualitySeg.Location = new Point(_lblQuality.Right + Theme.Scale(10), row2Y);

        int row3Y = row2Y + Theme.Scale(46);
        _chkCompat.Location = new Point(0, row3Y);
        _chkPlaylist.Location = new Point(_chkCompat.Right + Theme.Scale(28), row3Y);
    }

    private void LayoutBottomPanel()
    {
        int width = _bottomPanel.ClientSize.Width;
        int btnHeight = Theme.Scale(34);
        int row1Y = Theme.Scale(16);

        _lblDir.Location = new Point(0, row1Y + (btnHeight - _lblDir.Height) / 2);
        _btnOpenDir.SetBounds(width - Theme.Scale(76), row1Y, Theme.Scale(76), btnHeight);
        _btnChangeDir.SetBounds(_btnOpenDir.Left - Theme.Scale(8) - Theme.Scale(88), row1Y, Theme.Scale(88), btnHeight);

        int pathX = _lblDir.Right + Theme.Scale(12);
        _pathBox.SetBounds(pathX, row1Y, Math.Max(50, _btnChangeDir.Left - Theme.Scale(8) - pathX), btnHeight);

        int row2Y = row1Y + btnHeight + Theme.Scale(18);
        _btnStartStop.SetBounds(width - Theme.Scale(104), row2Y, Theme.Scale(104), btnHeight);
        _btnClearDone.SetBounds(_btnStartStop.Left - Theme.Scale(8) - Theme.Scale(112), row2Y, Theme.Scale(112), btnHeight);
        _btnSettings.SetBounds(_btnClearDone.Left - Theme.Scale(8) - Theme.Scale(80), row2Y, Theme.Scale(80), btnHeight);
        _lblSummary.Location = new Point(0, row2Y + (btnHeight - _lblSummary.Height) / 2);
    }

    private void LayoutEmptyLabel()
    {
        int headerHeight = Theme.Scale(30);
        _lblEmpty.SetBounds(0, headerHeight, _jobList.ClientSize.Width, Math.Max(10, _jobList.ClientSize.Height - headerHeight));
    }

    private void FitSetupOverlay()
    {
        _setupOverlay.SetBounds(0, 0, ClientSize.Width, ClientSize.Height);
        LayoutSetupOverlay();
    }

    private void LayoutSetupOverlay()
    {
        int w = Math.Min(Theme.Scale(480), Math.Max(Theme.Scale(260), _setupOverlay.ClientSize.Width - Theme.Scale(60)));
        int x = (_setupOverlay.ClientSize.Width - w) / 2;
        int y = Math.Max(Theme.Scale(20), _setupOverlay.ClientSize.Height / 2 - Theme.Scale(90));

        _lblSetupTitle.Location = new Point(x, y);
        _setupBar.SetBounds(x, y + Theme.Scale(52), w, Theme.Scale(6));
        _lblSetupDetail.SetBounds(x, y + Theme.Scale(70), w, Theme.Scale(70));
        _btnRetrySetup.SetBounds(x, y + Theme.Scale(146), Theme.Scale(96), Theme.Scale(34));
    }

    // ---------------------------------------------------------------
    //  啟動流程與元件準備
    // ---------------------------------------------------------------
    private async void OnFormShown(object? sender, EventArgs e)
    {
        try
        {
            if (!_paths.TryCheckWritable(out string? writeError))
            {
                MessageBox.Show(this, writeError, "YT 下載器", MessageBoxButtons.OK, MessageBoxIcon.Warning);
            }

            await EnsureToolsReadyAsync(_formCts.Token);
            if (_formCts.IsCancellationRequested || IsDisposed)
            {
                return;
            }

            await RunStartupAutoUpdateAsync(_formCts.Token);
            if (_formCts.IsCancellationRequested || IsDisposed)
            {
                return;
            }

            PumpQueue();
        }
        catch (OperationCanceledException)
        {
        }
        catch (Exception ex)
        {
            _logBuffer.Append($"[Startup] 啟動流程異常：{ex}");
            if (!IsDisposed)
            {
                MessageBox.Show(this, ex.Message, "YT 下載器", MessageBoxButtons.OK, MessageBoxIcon.Error);
            }
        }
    }

    private async Task EnsureToolsReadyAsync(CancellationToken cancellationToken)
    {
        if (_paths.AreAllToolsPresent())
        {
            _setupOverlay.Visible = false;
            return;
        }

        var progress = new Progress<BootstrapProgress>(report =>
        {
            if (IsDisposed)
            {
                return;
            }

            SetSetupText(report.Title, report.Detail);
            _setupBar.Value = report.Fraction;
        });

        while (!cancellationToken.IsCancellationRequested)
        {
            try
            {
                _setupOverlay.Visible = true;
                _setupOverlay.BringToFront();
                _btnRetrySetup.Visible = false;

                await _bootstrapper.EnsureToolsAsync(
                    _paths,
                    progress,
                    onYtDlpInstalled: () =>
                    {
                        _settings.LastUpdateCheckUtcTicks = DateTime.UtcNow.Ticks;
                        PostToUi(SaveCurrentSettings);
                    },
                    cancellationToken);

                if (!IsDisposed)
                {
                    _setupOverlay.Visible = false;
                }

                return;
            }
            catch (OperationCanceledException)
            {
                throw;
            }
            catch (Exception ex)
            {
                _logBuffer.Append($"[Bootstrap] 元件準備失敗：{ex}");
                if (IsDisposed)
                {
                    return;
                }

                SetSetupText("元件下載失敗", ex.Message + "\r\n\r\n請確認網路連線後按「重試」。");
                _btnRetrySetup.Visible = true;

                _retryTcs = new TaskCompletionSource<bool>(TaskCreationOptions.RunContinuationsAsynchronously);
                using var cancelReg = cancellationToken.Register(() => _retryTcs.TrySetCanceled(cancellationToken));
                await _retryTcs.Task;
            }
        }
    }

    private void SetSetupText(string title, string detail)
    {
        _lblSetupTitle.Text = title;
        _lblSetupDetail.Text = detail;
        LayoutSetupOverlay();
    }

    private void OnFormClosingHandler(object? sender, FormClosingEventArgs e)
    {
        SaveCurrentSettings();
        CancelActiveJob();
        _formCts.Cancel();
    }

    // ---------------------------------------------------------------
    //  設定讀寫與選項切換
    // ---------------------------------------------------------------
    private void SaveCurrentSettings()
    {
        if (_qualitySeg.Count > 0)
        {
            if (_formatSeg.SelectedIndex == 0)
            {
                _settings.VideoQualityIndex = _qualitySeg.SelectedIndex;
            }
            else
            {
                _settings.AudioQualityIndex = _qualitySeg.SelectedIndex;
            }
        }

        _settings.Format = _formatSeg.SelectedIndex == 1 ? MediaFormat.Mp3 : MediaFormat.Mp4;
        _settings.CompatMode = _chkCompat.Checked;
        _settings.DownloadPlaylist = _chkPlaylist.Checked;

        if (WindowState == FormWindowState.Normal)
        {
            _settings.WindowWidth = ClientSize.Width;
            _settings.WindowHeight = ClientSize.Height;
            _settings.WindowX = Left;
            _settings.WindowY = Top;
        }

        SettingsStore.Save(_paths.SettingsPath, _settings, _logBuffer.Append);
    }

    private void ApplyFormatSelection(bool relayout)
    {
        if (_qualitySeg.Count > 0)
        {
            if (_lastFormatWasVideo)
            {
                _settings.VideoQualityIndex = _qualitySeg.SelectedIndex;
            }
            else
            {
                _settings.AudioQualityIndex = _qualitySeg.SelectedIndex;
            }
        }

        bool isVideo = _formatSeg.SelectedIndex == 0;
        _lastFormatWasVideo = isVideo;

        _qualitySeg.SetItems(
            isVideo ? QualityPresets.VideoLabels : QualityPresets.AudioLabels,
            isVideo ? _settings.VideoQualityIndex : _settings.AudioQualityIndex);

        _lblQuality.Text = isVideo ? "畫質" : "音質";
        _chkCompat.Enabled = isVideo;

        if (relayout)
        {
            LayoutTopPanel();
        }
    }

    private void ChooseSaveDirectory()
    {
        using var dialog = new FolderBrowserDialog
        {
            Description = "選擇下載檔案的儲存位置",
            UseDescriptionForTitle = true,
            InitialDirectory = Directory.Exists(_settings.SaveDirectory) ? _settings.SaveDirectory : _paths.AppDirectory
        };

        if (dialog.ShowDialog(this) == DialogResult.OK && !string.IsNullOrWhiteSpace(dialog.SelectedPath))
        {
            _settings.SaveDirectory = dialog.SelectedPath;
            RefreshSummaryAndButtons();
            SaveCurrentSettings();
        }
    }

    private void OpenSaveDirectory()
    {
        try
        {
            ShellLauncher.OpenDirectory(_settings.SaveDirectory);
        }
        catch (Exception ex)
        {
            MessageBox.Show(this, ex.Message, "無法開啟資料夾", MessageBoxButtons.OK, MessageBoxIcon.Warning);
        }
    }

    // ---------------------------------------------------------------
    //  新增網址、剪貼簿與拖放
    // ---------------------------------------------------------------
    private void AddFromInputField()
    {
        if (!AddUrls(_urlField.InputBox.Text))
        {
            _urlField.HasError = true;
            _errorFlashTimer.Stop();
            _errorFlashTimer.Start();
            return;
        }

        _urlField.InputBox.Clear();
        _urlField.InputBox.Focus();
    }

    private bool AddUrls(string? text)
    {
        IReadOnlyList<string> extracted = UrlExtractor.ExtractUrls(text);
        if (extracted.Count == 0)
        {
            return false;
        }

        MediaFormat format = _formatSeg.SelectedIndex == 1 ? MediaFormat.Mp3 : MediaFormat.Mp4;
        string qualityLabel = format == MediaFormat.Mp3
            ? QualityPresets.AudioLabels[_qualitySeg.SelectedIndex]
            : QualityPresets.VideoLabels[_qualitySeg.SelectedIndex];
        int maxHeight = format == MediaFormat.Mp4
            ? QualityPresets.VideoHeights[_qualitySeg.SelectedIndex]
            : 0;
        string audioBitrate = format == MediaFormat.Mp3
            ? QualityPresets.AudioBitrates[_qualitySeg.SelectedIndex]
            : "0";

        EnqueueBatchResult batch = DownloadQueueHelper.PlanEnqueue(
            _jobs,
            extracted,
            format,
            url => new DownloadJob(
                url: url,
                outputDirectory: _settings.SaveDirectory,
                format: format,
                qualityLabel: qualityLabel,
                maxVideoHeight: maxHeight,
                audioBitrate: audioBitrate,
                compatMode: _chkCompat.Checked,
                downloadPlaylist: _chkPlaylist.Checked,
                embedSubtitles: _settings.EmbedSubtitles,
                cookiesSource: _settings.CookiesSource));

        if (!batch.HasAnyValidUrl)
        {
            return false;
        }

        foreach (DownloadJob job in batch.AddedJobs)
        {
            _jobs.Add(job);
            _jobList.AddJob(job);
        }

        if (batch.ShouldStartQueue)
        {
            _paused = false;
            RefreshSummaryAndButtons();
            PumpQueue();
        }
        else
        {
            RefreshSummaryAndButtons();
        }

        // 在 PumpQueue() 之後才顯示略過提示，避免被 PumpQueue / RunJobAsync 內的 RefreshSummaryAndButtons() 立即覆寫
        if (batch.DuplicateCount > 0)
        {
            _lblSummary.Text = DownloadQueueHelper.FormatSummary(_jobs, batch.DuplicateCount);
            LayoutBottomPanel();
        }

        return true;
    }

    private void TryPasteClipboardHint()
    {
        if (_setupOverlay.Visible || _urlField.InputBox.TextLength > 0)
        {
            return;
        }

        try
        {
            if (!Clipboard.ContainsText())
            {
                return;
            }

            string clip = Clipboard.GetText().Trim();
            if (string.Equals(clip, _lastClipboardUrl, StringComparison.Ordinal))
            {
                return;
            }

            if (clip.Length < 2000 && UrlExtractor.IsYouTubeUrl(clip))
            {
                _lastClipboardUrl = clip;
                _urlField.InputBox.Text = clip;
                _urlField.InputBox.SelectAll();
            }
        }
        catch (Exception ex) when (ex is System.Runtime.InteropServices.ExternalException or ThreadStateException)
        {
            // 剪貼簿可能正被其他程式鎖定
        }
    }

    private static void OnUrlDragEnter(object? sender, DragEventArgs e)
    {
        bool hasText = e.Data is not null &&
            (e.Data.GetDataPresent(DataFormats.UnicodeText) || e.Data.GetDataPresent(DataFormats.Text));
        e.Effect = hasText ? DragDropEffects.Copy : DragDropEffects.None;
    }

    private void OnUrlDragDrop(object? sender, DragEventArgs e)
    {
        if (e.Data is null)
        {
            return;
        }

        string? text = e.Data.GetData(DataFormats.UnicodeText) as string
            ?? e.Data.GetData(DataFormats.Text) as string;

        if (!string.IsNullOrEmpty(text))
        {
            AddUrls(text);
        }
    }

    private void OnFormKeyDown(object? sender, KeyEventArgs e)
    {
        if (e.Control && e.KeyCode == Keys.V && !_urlField.InputBox.Focused && !_setupOverlay.Visible)
        {
            try
            {
                if (Clipboard.ContainsText() && AddUrls(Clipboard.GetText()))
                {
                    e.Handled = true;
                }
            }
            catch (System.Runtime.InteropServices.ExternalException)
            {
            }
        }
    }

    // ---------------------------------------------------------------
    //  佇列排程與下載執行
    // ---------------------------------------------------------------
    private void RefreshSummaryAndButtons()
    {
        _lblPathText.Text = _settings.SaveDirectory;

        bool anyPendingOrStopped = _jobs.Exists(j => j.State is JobState.Pending or JobState.Stopped);
        if (_runningJob is not null)
        {
            _btnStartStop.Text = "停止";
            _btnStartStop.IsPrimary = false;
            _btnStartStop.Enabled = true;
        }
        else
        {
            _btnStartStop.Text = "開始";
            _btnStartStop.IsPrimary = true;
            _btnStartStop.Enabled = anyPendingOrStopped && !_isUpdatingTool;
        }

        _btnClearDone.Enabled = _jobs.Exists(j => j.State == JobState.Completed);
        _lblEmpty.Visible = _jobList.Items.Count == 0;

        _lblSummary.Text = DownloadQueueHelper.FormatSummary(_jobs);

        LayoutBottomPanel();
        UpdateWindowTitle();
    }

    private void UpdateWindowTitle()
    {
        Text = _runningJob is { Removed: false }
            ? $"{(int)(_runningJob.Progress * 100)}% · YT 下載器"
            : "YT 下載器";
    }

    private void ToggleStartStop()
    {
        if (_runningJob is not null)
        {
            _paused = true;
            _runningJob.StopRequested = true;
            CancelActiveJob();
            return;
        }

        _paused = false;
        foreach (DownloadJob job in _jobs)
        {
            if (job.State == JobState.Stopped)
            {
                job.State = JobState.Pending;
                job.StatusText = string.Empty;
                _jobList.RefreshJob(job);
            }
        }

        RefreshSummaryAndButtons();
        PumpQueue();
    }

    private void PumpQueue()
    {
        if (IsDisposed || _formCts.IsCancellationRequested || _setupOverlay.Visible || _isUpdatingTool)
        {
            return;
        }

        if (_runningJob is not null || _paused)
        {
            RefreshSummaryAndButtons();
            return;
        }

        DownloadJob? next = _jobs.Find(j => j.State == JobState.Pending);
        if (next is null)
        {
            RefreshSummaryAndButtons();
            return;
        }

        _ = RunJobAsync(next);
    }

    private async Task RunJobAsync(DownloadJob job)
    {
        job.ResetForRun();
        int runId = job.RunId;
        _runningJob = job;

        _activeJobCts?.Dispose();
        _activeJobCts = CancellationTokenSource.CreateLinkedTokenSource(_formCts.Token);
        CancellationToken jobToken = _activeJobCts.Token;

        _jobList.RefreshJob(job);
        RefreshSummaryAndButtons();

        int exitCode = -1;
        bool startFailed = false;

        try
        {
            Directory.CreateDirectory(job.OutputDirectory);
            IReadOnlyList<string> args = YtDlpCommandBuilder.BuildArguments(job, _paths.BinDirectory);
            _logBuffer.Append(YtDlpCommandBuilder.FormatCommandForLog("yt-dlp", args));

            exitCode = await ProcessRunner.RunStreamingAsync(
                _paths.YtDlpPath,
                args,
                _paths.BinDirectory,
                line => PostToUi(() => HandleProcessOutputLine(job, runId, line)),
                jobToken);
        }
        catch (Exception ex) when (ex is not OperationCanceledException)
        {
            startFailed = true;
            _logBuffer.Append($"啟動失敗：{ex.Message}");
            job.LastError = ex.Message;
        }

        if (IsDisposed || _formCts.IsCancellationRequested)
        {
            return;
        }

        bool shouldSelfHeal =
            !startFailed &&
            !job.Removed &&
            !job.StopRequested &&
            exitCode != 0 &&
            !job.SelfHealAttempted &&
            YtDlpOutputParser.NeedsToolUpdate(job.LastError);

        if (shouldSelfHeal)
        {
            await RunSelfHealUpdateAsync(job, jobToken);
            if (IsDisposed || _formCts.IsCancellationRequested)
            {
                return;
            }
        }
        else if (!job.Removed)
        {
            if (job.StopRequested)
            {
                job.State = JobState.Stopped;
                job.StatusText = "已停止";
            }
            else if (!startFailed && exitCode == 0)
            {
                job.State = JobState.Completed;
                job.Progress = 1.0;
                job.StatusText = "完成";
            }
            else
            {
                job.State = JobState.Failed;
                job.StatusText = startFailed
                    ? "無法啟動 yt-dlp"
                    : YtDlpOutputParser.FormatFriendlyError(job.LastError) ?? $"失敗（代碼 {exitCode}）";
            }

            _jobList.RefreshJob(job);
        }

        if (_runningJob == job)
        {
            _runningJob = null;
            _activeJobCts?.Dispose();
            _activeJobCts = null;
        }

        RefreshSummaryAndButtons();
        PumpQueue();
    }

    private async Task RunSelfHealUpdateAsync(DownloadJob job, CancellationToken jobToken)
    {
        job.SelfHealAttempted = true;
        job.State = JobState.UpdatingTool;
        job.StatusText = "更新 yt-dlp 後重試…";
        _isUpdatingTool = true;
        _jobList.RefreshJob(job);
        RefreshSummaryAndButtons();

        try
        {
            ToolUpdateResult result = await ToolUpdater.UpdateYtDlpAsync(_paths, jobToken);
            _logBuffer.Append(result.Output);
            if (result.Succeeded)
            {
                _settings.LastUpdateCheckUtcTicks = DateTime.UtcNow.Ticks;
                if (!IsDisposed && !_formCts.IsCancellationRequested)
                {
                    SaveCurrentSettings();
                }
            }
            else
            {
                _logBuffer.Append($"[SelfHeal] 更新 yt-dlp 未成功（代碼 {result.ExitCode}）。");
            }
        }
        catch (OperationCanceledException)
        {
            // 使用者主動停止或移除任務
        }
        catch (Exception ex)
        {
            _logBuffer.Append($"[SelfHeal] 更新 yt-dlp 失敗：{ex.Message}");
        }
        finally
        {
            _isUpdatingTool = false;
        }

        if (IsDisposed || _formCts.IsCancellationRequested || job.Removed)
        {
            return;
        }

        if (job.StopRequested)
        {
            job.State = JobState.Stopped;
            job.StatusText = "已停止";
        }
        else
        {
            job.State = JobState.Pending;
            job.StatusText = string.Empty;
            job.LastError = null;
        }

        _jobList.RefreshJob(job);
    }

    private void HandleProcessOutputLine(DownloadJob job, int runId, string line)
    {
        _logBuffer.Append(line);
        if (job.RunId != runId || job.Removed || job.StopRequested || job.State != JobState.Downloading)
        {
            return;
        }

        OutputParseResult result = YtDlpOutputParser.ParseLine(job, line, Clock.ElapsedMilliseconds);

        if (result.ShouldRedraw)
        {
            _jobList.RefreshJob(job);
        }

        if (result.ShouldUpdateTitle)
        {
            UpdateWindowTitle();
        }
    }

    private void CancelActiveJob()
    {
        try
        {
            _activeJobCts?.Cancel();
        }
        catch (ObjectDisposedException)
        {
        }
    }

    // ---------------------------------------------------------------
    //  清單操作
    // ---------------------------------------------------------------
    private void OpenSelectedJobPrimaryAction()
    {
        DownloadJob? job = _jobList.SelectedJob;
        if (job is null)
        {
            return;
        }

        try
        {
            if (job.State == JobState.Completed)
            {
                ShellLauncher.OpenMediaFileOrLocation(job.FinalPath, job.OutputDirectory);
            }
            else
            {
                ShellLauncher.SelectFileInExplorer(job.FinalPath, job.OutputDirectory);
            }
        }
        catch (Exception ex)
        {
            _logBuffer.Append($"[Open] 開啟失敗：{ex.Message}");
        }
    }

    private void OpenSelectedJobLocation()
    {
        DownloadJob? job = _jobList.SelectedJob;
        if (job is null)
        {
            return;
        }

        try
        {
            ShellLauncher.SelectFileInExplorer(job.FinalPath, job.OutputDirectory);
        }
        catch (Exception ex)
        {
            _logBuffer.Append($"[Open] 開啟檔案位置失敗：{ex.Message}");
        }
    }

    private void CopySelectedUrls()
    {
        List<DownloadJob> selected = _jobList.GetSelectedJobs();
        if (selected.Count == 0)
        {
            return;
        }

        var sb = new StringBuilder();
        foreach (DownloadJob job in selected)
        {
            sb.AppendLine(job.Url);
        }

        try
        {
            Clipboard.SetText(sb.ToString().TrimEnd());
        }
        catch (System.Runtime.InteropServices.ExternalException ex)
        {
            _logBuffer.Append($"[Clipboard] 複製失敗：{ex.Message}");
        }
    }

    private void RetrySelectedJobs()
    {
        bool anyRetried = false;
        foreach (DownloadJob job in _jobList.GetSelectedJobs())
        {
            if (DownloadQueueHelper.CanRetry(job))
            {
                job.ResetForRetry();
                _jobList.RefreshJob(job);
                anyRetried = true;
            }
        }

        if (!anyRetried)
        {
            return;
        }

        _paused = false;
        RefreshSummaryAndButtons();
        PumpQueue();
    }

    private void RemoveSelectedJobs()
    {
        foreach (DownloadJob job in _jobList.GetSelectedJobs())
        {
            if (job == _runningJob)
            {
                job.Removed = true;
                job.StopRequested = true;
                CancelActiveJob();
            }

            _jobs.Remove(job);
            _jobList.RemoveJob(job);
        }

        RefreshSummaryAndButtons();
    }

    private void ClearCompletedJobs()
    {
        for (int i = _jobs.Count - 1; i >= 0; i--)
        {
            DownloadJob job = _jobs[i];
            if (job.State == JobState.Completed)
            {
                _jobs.RemoveAt(i);
                _jobList.RemoveJob(job);
            }
        }

        RefreshSummaryAndButtons();
    }

    // ---------------------------------------------------------------
    //  記錄視窗與手動／自動更新
    // ---------------------------------------------------------------
    private void ShowLogWindow()
    {
        _logForm ??= new LogForm(_logBuffer);
        _logForm.ShowAndScrollToEnd(this);
    }

    private async Task RunManualUpdateAsync()
    {
        if (_runningJob is not null)
        {
            MessageBox.Show(this, "目前正在下載，請先停止再更新。", "更新 yt-dlp", MessageBoxButtons.OK, MessageBoxIcon.Information);
            return;
        }

        if (!File.Exists(_paths.YtDlpPath) || _isUpdatingTool)
        {
            return;
        }

        _isUpdatingTool = true;
        RefreshSummaryAndButtons();
        _lblSummary.Text = "正在更新 yt-dlp…";
        LayoutBottomPanel();

        ToolUpdateResult result;
        try
        {
            result = await ToolUpdater.UpdateYtDlpAsync(_paths, _formCts.Token);
        }
        catch (OperationCanceledException)
        {
            return;
        }
        catch (Exception ex)
        {
            result = new ToolUpdateResult(Succeeded: false, ExitCode: -1, Output: ex.Message);
        }
        finally
        {
            _isUpdatingTool = false;
        }

        if (IsDisposed || _formCts.IsCancellationRequested)
        {
            return;
        }

        _logBuffer.Append(result.Output);
        if (result.Succeeded)
        {
            _settings.LastUpdateCheckUtcTicks = DateTime.UtcNow.Ticks;
            SaveCurrentSettings();
        }

        RefreshSummaryAndButtons();
        PumpQueue();

        string preview = result.Output.Length > 500 ? result.Output[..500] : result.Output;
        MessageBox.Show(
            this,
            preview,
            "更新 yt-dlp",
            MessageBoxButtons.OK,
            result.Succeeded ? MessageBoxIcon.Information : MessageBoxIcon.Warning);
    }

    private async Task RunStartupAutoUpdateAsync(CancellationToken cancellationToken)
    {
        if (!_settings.AutoUpdate || !File.Exists(_paths.YtDlpPath))
        {
            return;
        }

        long nowUtcTicks = DateTime.UtcNow.Ticks;
        if (nowUtcTicks - _settings.LastUpdateCheckUtcTicks < TimeSpan.TicksPerDay * 2)
        {
            return;
        }

        _isUpdatingTool = true;
        RefreshSummaryAndButtons();
        _lblSummary.Text = "正在檢查 yt-dlp 更新…";
        LayoutBottomPanel();

        try
        {
            ToolUpdateResult result = await ToolUpdater.UpdateYtDlpAsync(_paths, cancellationToken);
            _logBuffer.Append(result.Output);
            if (result.Succeeded)
            {
                _settings.LastUpdateCheckUtcTicks = nowUtcTicks;
                if (!IsDisposed && !_formCts.IsCancellationRequested)
                {
                    SaveCurrentSettings();
                }
            }
            else
            {
                _logBuffer.Append($"[AutoUpdate] 更新未成功（代碼 {result.ExitCode}），下次啟動將重新檢查。");
            }
        }
        catch (OperationCanceledException)
        {
            throw;
        }
        catch (Exception ex)
        {
            _logBuffer.Append($"[AutoUpdate] 自動更新失敗：{ex.Message}");
        }
        finally
        {
            _isUpdatingTool = false;
            if (!IsDisposed && !_formCts.IsCancellationRequested)
            {
                RefreshSummaryAndButtons();
            }
        }
    }

    private void PostToUi(Action action)
    {
        if (IsDisposed || !IsHandleCreated)
        {
            return;
        }

        try
        {
            BeginInvoke(action);
        }
        catch (ObjectDisposedException)
        {
        }
        catch (InvalidOperationException)
        {
        }
    }

    protected override void Dispose(bool disposing)
    {
        if (disposing)
        {
            _formCts.Cancel();
            _activeJobCts?.Dispose();
            _formCts.Dispose();
            _errorFlashTimer?.Dispose();
            _settingsMenu?.Dispose();
            _itemMenu?.Dispose();
            _logForm?.Dispose();
            _bootstrapper.Dispose();
        }

        base.Dispose(disposing);
    }
}
