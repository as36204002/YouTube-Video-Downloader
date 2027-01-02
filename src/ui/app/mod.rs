mod queue;
mod tasks;
mod view_main;
mod view_sheets;

use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;
use std::time::Instant;

use iced::widget::{Id, Space, column, container, stack};
use iced::{
    Alignment, Background, Element, Event, Length, Subscription, Task, Theme, keyboard, window,
};
use tokio_util::sync::CancellationToken;

use crate::core::APP_VERSION;
use crate::core::app_updater::AppUpdateInfo;
use crate::core::bootstrapper::BootstrapProgress;
use crate::core::job::DownloadJob;
use crate::core::log_buffer::LogBuffer;
use crate::core::paths::AppPaths;
use crate::core::queue_store::QueueStore;
use crate::core::settings::{
    AppSettings, MediaFormat, QualityPresets, SettingsStore, TICKS_PER_DAY, ThemePreference,
};
use crate::core::shell_launcher;
use crate::core::taskbar::{TaskbarProgress, TaskbarState, compute_taskbar_state};
use crate::core::updater::ToolUpdateResult;
use crate::core::url_extractor::extract_urls;
use crate::ui::m3_theme::M3Scheme;
use crate::ui::motion::{SmoothFloat, damp, emphasized_decelerate};
use crate::ui::widgets::m3_snackbar;

pub(super) const AUTO_UPDATE_INTERVAL_TICKS: i64 = 2 * TICKS_PER_DAY;
pub(super) const SHAKE_DURATION_SECS: f32 = 0.34;
pub(super) const SNACKBAR_DURATION_SECS: f32 = 3.2;
pub(super) const SNACKBAR_TIP_DURATION_SECS: f32 = 5.5;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActiveSheet {
    None,
    Settings,
    Logs,
}

#[derive(Debug, Clone)]
pub(super) enum BootstrapStatus {
    Ready,
    WriteError(String),
    Running {
        title: String,
        detail: String,
        indeterminate: bool,
    },
    Failed(String),
}

#[derive(Debug, Clone)]
pub enum BootstrapStreamEvent {
    Progress(BootstrapProgress),
    Log(String),
    YtDlpInstalled,
    Finished(Result<(), String>),
}

#[derive(Debug, Clone)]
pub enum DownloadStreamEvent {
    Line {
        job_id: u64,
        run_id: u64,
        line: String,
    },
    Finished {
        job_id: u64,
        run_id: u64,
        result: Result<i32, String>,
    },
}

#[derive(Debug, Clone)]
pub(super) struct SnackbarState {
    pub(super) message: String,
    pub(super) shown_at: Instant,
    pub(super) duration_secs: f32,
}

#[derive(Debug, Clone)]
pub enum Message {
    // 系統與動畫
    Tick(Instant),
    SystemThemeChanged(iced::theme::Mode),
    WindowEvent(Event),
    WindowRawId(u64),

    // 網址輸入與剪貼簿
    UrlInputChanged(String),
    SubmitUrlInput,
    ClipboardReadForPaste(Option<String>),
    ClipboardReadForHint(Option<String>),
    AcceptClipboardHint,
    DismissClipboardHint,

    // 選項與設定
    SetFormat(MediaFormat),
    SetQualityLabel(String),
    ToggleCompatMode,
    TogglePlaylist,
    ToggleClipEnabled,
    ClipStartChanged(String),
    ClipEndChanged(String),
    ClearClipInputs,
    PickSaveFolder,
    SaveFolderPicked(Option<PathBuf>),
    OpenSaveFolder,
    CycleTheme,
    SetTheme(ThemePreference),
    SetConcurrency(u8),
    SetCookiesSource(String),
    PickCookiesFile,
    CookiesFilePicked(Option<PathBuf>),
    ClearCookiesFile,
    ToggleEmbedSubtitles,
    ToggleIncludeAutoSubtitles,
    ToggleKeepExternalSubtitles,
    SetRateLimit(String),
    ProxyChanged(String),
    ToggleAutoUpdate,

    // 佇列與任務控制
    SelectJob(u64),
    ToggleStartStop,
    ClearCompleted,
    OpenJobMedia(u64),
    RevealJobInExplorer(u64),
    RetryJob(u64),
    CopyJobUrl(u64),
    RemoveJob(u64),

    // 浮動面板與記錄
    OpenSheet(ActiveSheet),
    CloseSheet,
    LogSearchChanged(String),
    ToggleLogAutoScroll,
    CopyAllLogs,
    ClearLogs,

    // 非同步事件
    BootstrapEvent(BootstrapStreamEvent),
    RetryBootstrap,
    DownloadEvent(DownloadStreamEvent),
    TriggerManualUpdate,
    ToolUpdateFinished {
        manual: bool,
        from_self_heal: bool,
        result: Result<ToolUpdateResult, String>,
    },
    CheckAppUpdate,
    AppUpdateChecked {
        manual: bool,
        result: Result<Option<AppUpdateInfo>, String>,
    },
    OpenAppUpdateUrl,
}

pub struct App {
    pub(super) paths: AppPaths,
    pub(super) settings: AppSettings,
    pub(super) log: LogBuffer,

    // 快取的執行記錄文字（避免 60fps 動畫重繪時反覆重組數千行字串）
    pub(super) cached_log_rev: u64,
    pub(super) cached_log_lines: usize,
    pub(super) cached_log_text: String,
    pub(super) log_search_query: String,
    pub(super) log_auto_scroll: bool,
    pub(super) logs_scroll_id: Id,

    // 主題與平滑動畫狀態
    pub(super) system_mode: iced::theme::Mode,
    pub(super) theme_dark_anim: SmoothFloat,
    pub(super) last_frame_at: Option<Instant>,
    pub(super) phase_secs: f32,

    // 網址、片段裁切與剪貼簿提示
    pub(super) url_input: String,
    pub(super) input_shake_at: Option<Instant>,
    pub(super) clip_enabled: bool,
    pub(super) clip_start_input: String,
    pub(super) clip_end_input: String,
    pub(super) clipboard_hint_url: Option<String>,
    pub(super) last_dismissed_clipboard_url: Option<String>,
    pub(super) bili_cookie_hint_shown: bool,

    // 任務佇列與並行執行狀態
    pub(super) jobs: Vec<DownloadJob>,
    pub(super) selected_job_id: Option<u64>,
    pub(super) queue_paused: bool,
    pub(super) active_jobs: BTreeMap<u64, CancellationToken>,
    pub(super) pending_self_heal_jobs: Vec<u64>,

    // 首次下載核心元件 / 自我更新 / 應用程式更新檢查
    pub(super) bootstrap: BootstrapStatus,
    pub(super) bootstrap_progress_anim: SmoothFloat,
    pub(super) bootstrap_cancel: Option<CancellationToken>,
    pub(super) is_updating_tool: bool,
    pub(super) update_cancel: Option<CancellationToken>,
    pub(super) startup_update_checked: bool,
    pub(super) available_app_update: Option<AppUpdateInfo>,
    pub(super) is_checking_app_update: bool,

    // Windows 工作列進度
    pub(super) taskbar: TaskbarProgress,

    // 彈出面板（設定 / 執行記錄）
    pub(super) active_sheet: ActiveSheet,
    pub(super) rendered_sheet: ActiveSheet,
    pub(super) sheet_anim: SmoothFloat,
    pub(super) subs_switch_anim: SmoothFloat,
    pub(super) auto_subs_switch_anim: SmoothFloat,
    pub(super) keep_subs_switch_anim: SmoothFloat,
    pub(super) auto_update_switch_anim: SmoothFloat,

    // Snackbar 輕通知
    pub(super) snackbar: Option<SnackbarState>,
    pub(super) snackbar_anim: SmoothFloat,

    // 底部狀態提示
    pub(super) footer_status: String,
}

impl App {
    pub fn boot(
        paths: AppPaths,
        settings: AppSettings,
        log: LogBuffer,
    ) -> (Self, Task<Message>) {
        let initial_dark = match settings.theme {
            ThemePreference::Dark => 1.0,
            ThemePreference::Light | ThemePreference::System => 0.0,
        };

        let subs_initial = if settings.embed_subtitles { 1.0 } else { 0.0 };
        let auto_subs_initial = if settings.include_auto_subtitles {
            1.0
        } else {
            0.0
        };
        let keep_subs_initial = if settings.keep_external_subtitles {
            1.0
        } else {
            0.0
        };
        let auto_initial = if settings.auto_update { 1.0 } else { 0.0 };

        let mut app = Self {
            paths,
            settings,
            log,
            cached_log_rev: u64::MAX,
            cached_log_lines: 0,
            cached_log_text: String::new(),
            log_search_query: String::new(),
            log_auto_scroll: true,
            logs_scroll_id: Id::unique(),
            system_mode: iced::theme::Mode::None,
            theme_dark_anim: SmoothFloat::new(initial_dark, 11.0),
            last_frame_at: None,
            phase_secs: 0.0,
            url_input: String::new(),
            input_shake_at: None,
            clip_enabled: false,
            clip_start_input: String::new(),
            clip_end_input: String::new(),
            clipboard_hint_url: None,
            last_dismissed_clipboard_url: None,
            bili_cookie_hint_shown: false,
            jobs: Vec::new(),
            selected_job_id: None,
            queue_paused: false,
            active_jobs: BTreeMap::new(),
            pending_self_heal_jobs: Vec::new(),
            bootstrap: BootstrapStatus::Ready,
            bootstrap_progress_anim: SmoothFloat::new(0.0, 12.0),
            bootstrap_cancel: None,
            is_updating_tool: false,
            update_cancel: None,
            startup_update_checked: false,
            available_app_update: None,
            is_checking_app_update: false,
            taskbar: TaskbarProgress::new(),
            active_sheet: ActiveSheet::None,
            rendered_sheet: ActiveSheet::None,
            sheet_anim: SmoothFloat::new(0.0, 16.0),
            subs_switch_anim: SmoothFloat::new(subs_initial, 18.0),
            auto_subs_switch_anim: SmoothFloat::new(auto_subs_initial, 18.0),
            keep_subs_switch_anim: SmoothFloat::new(keep_subs_initial, 18.0),
            auto_update_switch_anim: SmoothFloat::new(auto_initial, 18.0),
            snackbar: None,
            snackbar_anim: SmoothFloat::new(0.0, 15.0),
            footer_status: String::new(),
        };

        app.log.append(&format!(
            "=== 影音下載器 (YouTube / Bilibili / 多平台) v{APP_VERSION} (Rust + Material Design 3) 啟動 ==="
        ));

        // 還原上次未完成的佇列（預設保持暫停，避免啟動後未確認就自動開跑）
        let log_for_queue = app.log.clone();
        let restored = QueueStore::load(&app.paths.queue_path, |err| {
            log_for_queue.append(&format!("[佇列警告] {err}"));
        });
        if !restored.is_empty() {
            let count = restored.len();
            app.jobs = restored;
            app.queue_paused = true;
            app.log
                .append(&format!("[佇列] 已還原 {count} 項未完成下載任務。"));
            app.show_snackbar_for(
                format!("已還原 {count} 項未完成下載任務（按「開始下載」繼續）"),
                SNACKBAR_TIP_DURATION_SECS,
            );
        }

        app.sync_log_cache();

        let mut tasks = vec![
            iced::system::theme().map(Message::SystemThemeChanged),
            iced::clipboard::read().map(Message::ClipboardReadForHint),
            window::oldest().then(|opt| match opt {
                Some(id) => window::raw_id::<Message>(id).map(Message::WindowRawId),
                None => Task::none(),
            }),
            app.start_app_update_check(false),
        ];

        // 1. 檢查資料夾可寫入性
        if let Err(err) = app.paths.check_writable() {
            app.log.append(&format!("[錯誤] {err}"));
            app.bootstrap = BootstrapStatus::WriteError(err);
            return (app, Task::batch(tasks));
        }

        // 2. 確保預設下載目錄存在
        let _ = fs::create_dir_all(&app.settings.save_directory);

        // 3. 若核心工具缺失則進入首次自動安裝流程，否則檢查啟動自動更新
        if !app.paths.are_all_tools_present() {
            tasks.push(app.start_bootstrap());
        } else if let Some(update_task) = app.maybe_start_startup_auto_update() {
            tasks.push(update_task);
        }

        (app, Task::batch(tasks))
    }

    pub fn title(&self) -> String {
        let active: Vec<&DownloadJob> = self.jobs.iter().filter(|j| j.is_active()).collect();
        if active.is_empty() {
            return "影音下載器".to_string();
        }
        if active.len() == 1 {
            let job = active[0];
            if job.is_indeterminate() {
                return format!("{} · 影音下載器", job.status_text);
            }
            return format!(
                "{:.0}% · 影音下載器",
                (job.progress * 100.0).clamp(0.0, 100.0)
            );
        }
        let sum: f32 = active.iter().map(|j| j.progress.clamp(0.0, 1.0)).sum();
        let avg_pct = (sum / active.len() as f32 * 100.0).clamp(0.0, 100.0);
        format!("{avg_pct:.0}% ({} 項並行) · 影音下載器", active.len())
    }

    pub fn theme(&self) -> Theme {
        self.scheme().to_iced_theme()
    }

    pub(super) fn scheme(&self) -> M3Scheme {
        M3Scheme::interpolated(self.theme_dark_anim.value)
    }

    pub(super) fn desired_dark_target(&self) -> f32 {
        match self.settings.theme {
            ThemePreference::Dark => 1.0,
            ThemePreference::Light => 0.0,
            ThemePreference::System => match self.system_mode {
                iced::theme::Mode::Dark => 1.0,
                iced::theme::Mode::Light | iced::theme::Mode::None => 0.0,
            },
        }
    }

    fn has_active_animations(&self) -> bool {
        if self.theme_dark_anim.is_animating()
            || self.sheet_anim.is_animating()
            || self.snackbar_anim.is_animating()
            || self.subs_switch_anim.is_animating()
            || self.auto_subs_switch_anim.is_animating()
            || self.keep_subs_switch_anim.is_animating()
            || self.auto_update_switch_anim.is_animating()
            || self.bootstrap_progress_anim.is_animating()
            || self.is_updating_tool
            || self.is_checking_app_update
            || self.snackbar.is_some()
        {
            return true;
        }

        if matches!(self.bootstrap, BootstrapStatus::Running { .. }) {
            return true;
        }

        if let Some(t) = self.input_shake_at
            && t.elapsed().as_secs_f32() < SHAKE_DURATION_SECS + 0.04
        {
            return true;
        }

        self.jobs.iter().any(|j| {
            j.is_active()
                || j.is_indeterminate()
                || (j.displayed_progress - j.progress).abs() >= 0.0008
                || j.created_at.elapsed().as_secs_f32() < 0.36
        })
    }

    pub fn subscription(&self) -> Subscription<Message> {
        let mut subs = vec![
            iced::system::theme_changes().map(Message::SystemThemeChanged),
            iced::event::listen_with(|event, status, _id| match &event {
                Event::Window(
                    window::Event::CloseRequested
                    | window::Event::Resized(_)
                    | window::Event::Moved(_)
                    | window::Event::Focused
                    | window::Event::FileDropped(_),
                ) => Some(Message::WindowEvent(event)),
                Event::Keyboard(keyboard::Event::KeyPressed { .. })
                    if status == iced::event::Status::Ignored =>
                {
                    Some(Message::WindowEvent(event))
                }
                _ => None,
            }),
        ];

        if self.has_active_animations() {
            subs.push(window::frames().map(Message::Tick));
        }

        Subscription::batch(subs)
    }

    pub fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::Tick(now) => {
                let dt = self
                    .last_frame_at
                    .map(|prev| now.saturating_duration_since(prev).as_secs_f32())
                    .unwrap_or(1.0 / 60.0)
                    .clamp(0.001, 0.05);
                self.last_frame_at = Some(now);
                self.phase_secs = (self.phase_secs + dt) % 3600.0;

                self.theme_dark_anim.tick(dt);
                self.subs_switch_anim.tick(dt);
                self.auto_subs_switch_anim.tick(dt);
                self.keep_subs_switch_anim.tick(dt);
                self.auto_update_switch_anim.tick(dt);
                self.bootstrap_progress_anim.tick(dt);

                if !self.sheet_anim.tick(dt)
                    && self.active_sheet == ActiveSheet::None
                    && self.sheet_anim.value <= 0.001
                {
                    self.rendered_sheet = ActiveSheet::None;
                }

                // Snackbar 自動淡出
                if let Some(sb) = &self.snackbar
                    && sb.shown_at.elapsed().as_secs_f32() >= sb.duration_secs
                {
                    self.snackbar_anim.set_target(0.0);
                }
                if !self.snackbar_anim.tick(dt) && self.snackbar_anim.target <= 0.001 {
                    self.snackbar = None;
                }

                // 輸入框震動結束清理
                if let Some(t) = self.input_shake_at
                    && t.elapsed().as_secs_f32() >= SHAKE_DURATION_SECS
                {
                    self.input_shake_at = None;
                }

                // 平滑追趕所有任務的進度條
                for job in &mut self.jobs {
                    if (job.displayed_progress - job.progress).abs() >= 0.0008 {
                        job.displayed_progress = damp(job.displayed_progress, job.progress, 11.0, dt);
                    } else {
                        job.displayed_progress = job.progress;
                    }
                }

                if !self.has_active_animations() {
                    self.last_frame_at = None;
                }
                Task::none()
            }

            Message::SystemThemeChanged(mode) => {
                let was_uninitialized = self.system_mode == iced::theme::Mode::None;
                self.system_mode = mode;
                let target = self.desired_dark_target();
                if was_uninitialized && self.settings.theme == ThemePreference::System {
                    self.theme_dark_anim.value = target;
                    self.theme_dark_anim.target = target;
                } else {
                    self.theme_dark_anim.set_target(target);
                }
                Task::none()
            }

            Message::WindowEvent(event) => self.handle_window_event(event),

            Message::WindowRawId(raw_id) => {
                self.taskbar.attach_raw_window_id(raw_id);
                self.sync_taskbar_progress();
                Task::none()
            }

            Message::UrlInputChanged(val) => {
                self.url_input = val;
                Task::none()
            }

            Message::SubmitUrlInput => {
                let raw = self.url_input.clone();
                self.enqueue_from_text(&raw, true)
            }

            Message::ClipboardReadForPaste(maybe_text) => {
                if let Some(text) = maybe_text
                    && !extract_urls(&text).is_empty()
                {
                    return self.enqueue_from_text(&text, false);
                }
                Task::none()
            }

            Message::ClipboardReadForHint(maybe_text) => {
                self.update_clipboard_hint(maybe_text);
                Task::none()
            }

            Message::AcceptClipboardHint => {
                if let Some(url) = self.clipboard_hint_url.take() {
                    self.last_dismissed_clipboard_url = Some(url.clone());
                    return self.enqueue_from_text(&url, false);
                }
                Task::none()
            }

            Message::DismissClipboardHint => {
                self.last_dismissed_clipboard_url = self.clipboard_hint_url.take();
                Task::none()
            }

            Message::SetFormat(fmt) => {
                if self.settings.format != fmt {
                    self.settings.format = fmt;
                    self.persist_settings();
                }
                Task::none()
            }

            Message::SetQualityLabel(label) => {
                match self.settings.format {
                    MediaFormat::Mp4 => {
                        if let Some(idx) = QualityPresets::VIDEO_LABELS
                            .iter()
                            .position(|&l| l == label)
                        {
                            self.settings.video_quality_index = idx;
                            self.persist_settings();
                        }
                    }
                    MediaFormat::Mp3 => {
                        if let Some(idx) = QualityPresets::AUDIO_LABELS
                            .iter()
                            .position(|&l| l == label)
                        {
                            self.settings.audio_quality_index = idx;
                            self.persist_settings();
                        }
                    }
                }
                Task::none()
            }

            Message::ToggleCompatMode => {
                if self.settings.format == MediaFormat::Mp4 {
                    self.settings.compat_mode = !self.settings.compat_mode;
                    self.persist_settings();
                }
                Task::none()
            }

            Message::TogglePlaylist => {
                self.settings.download_playlist = !self.settings.download_playlist;
                self.persist_settings();
                Task::none()
            }

            Message::ToggleClipEnabled => {
                self.clip_enabled = !self.clip_enabled;
                Task::none()
            }

            Message::ClipStartChanged(val) => {
                self.clip_start_input = val;
                Task::none()
            }

            Message::ClipEndChanged(val) => {
                self.clip_end_input = val;
                Task::none()
            }

            Message::ClearClipInputs => {
                self.clip_start_input.clear();
                self.clip_end_input.clear();
                Task::none()
            }

            Message::PickSaveFolder => {
                let current_dir = self.settings.save_directory.clone();
                Task::perform(
                    async move {
                        let mut dialog = rfd::AsyncFileDialog::new().set_title("選擇下載儲存資料夾");
                        if current_dir.is_dir() {
                            dialog = dialog.set_directory(&current_dir);
                        }
                        dialog.pick_folder().await.map(|h| h.path().to_path_buf())
                    },
                    Message::SaveFolderPicked,
                )
            }

            Message::SaveFolderPicked(maybe_path) => {
                if let Some(path) = maybe_path {
                    if let Err(err) = fs::create_dir_all(&path) {
                        self.show_snackbar(format!("無法建立資料夾：{err}"));
                    } else {
                        self.settings.save_directory = path;
                        self.persist_settings();
                        self.show_snackbar("已更新下載儲存位置");
                    }
                }
                Task::none()
            }

            Message::OpenSaveFolder => {
                if let Err(err) = shell_launcher::open_directory(&self.settings.save_directory) {
                    self.show_snackbar(format!("無法開啟資料夾：{err}"));
                }
                Task::none()
            }

            Message::CycleTheme => {
                let next = self.settings.theme.next();
                self.settings.theme = next;
                self.theme_dark_anim.set_target(self.desired_dark_target());
                self.persist_settings();
                self.show_snackbar(format!("外觀主題：{}", next.label()));
                Task::none()
            }

            Message::SetTheme(pref) => {
                self.settings.theme = pref;
                self.theme_dark_anim.set_target(self.desired_dark_target());
                self.persist_settings();
                Task::none()
            }

            Message::SetConcurrency(count) => {
                let clamped = QualityPresets::clamp_concurrency(count as isize);
                self.settings.max_concurrent_downloads = clamped;
                self.persist_settings();
                self.pump_queue()
            }

            Message::SetCookiesSource(src) => {
                let clean = QualityPresets::sanitize_cookies(&src);
                self.settings.cookies_source = clean;
                self.persist_settings();
                Task::none()
            }

            Message::PickCookiesFile => self.pick_cookies_file(),

            Message::CookiesFilePicked(maybe_path) => {
                if let Some(path) = maybe_path {
                    self.settings.cookies_file_path = path.to_string_lossy().to_string();
                    self.settings.cookies_source = QualityPresets::COOKIES_FILE.to_string();
                    self.persist_settings();
                    self.show_snackbar("已載入 cookies.txt 路徑");
                }
                Task::none()
            }

            Message::ClearCookiesFile => {
                self.settings.cookies_file_path.clear();
                self.persist_settings();
                Task::none()
            }

            Message::ToggleEmbedSubtitles => {
                self.settings.embed_subtitles = !self.settings.embed_subtitles;
                self.subs_switch_anim
                    .set_target(if self.settings.embed_subtitles { 1.0 } else { 0.0 });
                self.persist_settings();
                Task::none()
            }

            Message::ToggleIncludeAutoSubtitles => {
                self.settings.include_auto_subtitles = !self.settings.include_auto_subtitles;
                self.auto_subs_switch_anim
                    .set_target(if self.settings.include_auto_subtitles {
                        1.0
                    } else {
                        0.0
                    });
                self.persist_settings();
                Task::none()
            }

            Message::ToggleKeepExternalSubtitles => {
                self.settings.keep_external_subtitles = !self.settings.keep_external_subtitles;
                self.keep_subs_switch_anim
                    .set_target(if self.settings.keep_external_subtitles {
                        1.0
                    } else {
                        0.0
                    });
                self.persist_settings();
                Task::none()
            }

            Message::SetRateLimit(preset) => {
                self.settings.rate_limit = QualityPresets::sanitize_rate_limit(&preset);
                self.persist_settings();
                Task::none()
            }

            Message::ProxyChanged(val) => {
                self.settings.proxy = val;
                self.persist_settings();
                Task::none()
            }

            Message::ToggleAutoUpdate => {
                self.settings.auto_update = !self.settings.auto_update;
                self.auto_update_switch_anim
                    .set_target(if self.settings.auto_update { 1.0 } else { 0.0 });
                self.persist_settings();
                Task::none()
            }

            Message::SelectJob(job_id) => {
                self.selected_job_id = Some(job_id);
                Task::none()
            }

            Message::ToggleStartStop => self.toggle_start_stop(),

            Message::ClearCompleted => self.clear_completed(),

            Message::OpenJobMedia(job_id) => {
                if let Some(job) = self.jobs.iter().find(|j| j.id == job_id)
                    && let Err(err) = shell_launcher::open_media_or_location(
                        job.final_path.as_deref(),
                        &job.output_directory,
                    )
                {
                    self.show_snackbar(format!("開啟失敗：{err}"));
                }
                Task::none()
            }

            Message::RevealJobInExplorer(job_id) => {
                if let Some(job) = self.jobs.iter().find(|j| j.id == job_id)
                    && let Err(err) = shell_launcher::select_file_in_explorer(
                        job.final_path.as_deref(),
                        &job.output_directory,
                    )
                {
                    self.show_snackbar(format!("無法開啟檔案位置：{err}"));
                }
                Task::none()
            }

            Message::RetryJob(job_id) => self.retry_job(job_id),

            Message::CopyJobUrl(job_id) => {
                if let Some(job) = self.jobs.iter().find(|j| j.id == job_id) {
                    let url = job.url.clone();
                    self.show_snackbar("已複製影片連結");
                    return iced::clipboard::write(url);
                }
                Task::none()
            }

            Message::RemoveJob(job_id) => self.remove_job(job_id),

            Message::OpenSheet(sheet) => {
                self.active_sheet = sheet;
                self.rendered_sheet = sheet;
                self.sheet_anim.set_target(1.0);
                if sheet == ActiveSheet::Logs {
                    self.sync_log_cache();
                    if self.log_auto_scroll {
                        return iced::widget::operation::snap_to_end(self.logs_scroll_id.clone());
                    }
                }
                Task::none()
            }

            Message::CloseSheet => {
                self.active_sheet = ActiveSheet::None;
                self.sheet_anim.set_target(0.0);
                Task::none()
            }

            Message::LogSearchChanged(query) => {
                self.log_search_query = query;
                Task::none()
            }

            Message::ToggleLogAutoScroll => {
                self.log_auto_scroll = !self.log_auto_scroll;
                if self.log_auto_scroll && self.active_sheet == ActiveSheet::Logs {
                    return iced::widget::operation::snap_to_end(self.logs_scroll_id.clone());
                }
                Task::none()
            }

            Message::CopyAllLogs => {
                self.sync_log_cache();
                let text = self.cached_log_text.clone();
                self.show_snackbar("已複製執行記錄");
                iced::clipboard::write(text)
            }

            Message::ClearLogs => {
                self.log.clear();
                self.sync_log_cache();
                self.show_snackbar("已清除執行記錄");
                Task::none()
            }

            Message::BootstrapEvent(ev) => self.handle_bootstrap_event(ev),

            Message::RetryBootstrap => self.start_bootstrap(),

            Message::DownloadEvent(ev) => self.handle_download_event(ev),

            Message::TriggerManualUpdate => {
                if self.is_updating_tool {
                    return Task::none();
                }
                if !self.paths.yt_dlp_path.is_file() {
                    self.show_snackbar("尚未安裝 yt-dlp 核心元件");
                    return Task::none();
                }
                if !self.active_jobs.is_empty() {
                    self.show_snackbar("請等待目前下載完成或停止後再更新");
                    return Task::none();
                }
                self.start_tool_update(true, false)
            }

            Message::ToolUpdateFinished {
                manual,
                from_self_heal,
                result,
            } => self.handle_tool_update_finished(manual, from_self_heal, result),

            Message::CheckAppUpdate => self.start_app_update_check(true),

            Message::AppUpdateChecked { manual, result } => {
                self.handle_app_update_checked(manual, result);
                Task::none()
            }

            Message::OpenAppUpdateUrl => {
                if let Some(info) = &self.available_app_update
                    && let Err(err) = shell_launcher::open_url(&info.release_url)
                {
                    self.show_snackbar(format!("無法開啟下載頁面：{err}"));
                }
                Task::none()
            }
        }
    }

    pub(super) fn sync_log_cache(&mut self) {
        if let Some((rev, count, text)) = self.log.snapshot_if_changed(self.cached_log_rev) {
            self.cached_log_rev = rev;
            self.cached_log_lines = count;
            self.cached_log_text = text;
        }
    }

    pub(super) fn sync_taskbar_progress(&mut self) {
        let state = compute_taskbar_state(&self.jobs, self.is_updating_tool, self.queue_paused);
        self.taskbar.set_state(state);
    }

    pub(super) fn clear_taskbar_progress(&mut self) {
        self.taskbar.set_state(TaskbarState::None);
    }

    pub(super) fn persist_settings(&self) {
        let log = self.log.clone();
        SettingsStore::save(&self.paths.settings_path, &self.settings, |err| {
            log.append(&format!("[設定警告] {err}"));
        });
    }

    pub(super) fn persist_queue(&self) {
        let log = self.log.clone();
        QueueStore::save(&self.paths.queue_path, &self.jobs, |err| {
            log.append(&format!("[佇列警告] {err}"));
        });
    }

    pub(super) fn show_snackbar(&mut self, msg: impl Into<String>) {
        self.show_snackbar_for(msg, SNACKBAR_DURATION_SECS);
    }

    pub(super) fn show_snackbar_for(&mut self, msg: impl Into<String>, duration_secs: f32) {
        self.snackbar = Some(SnackbarState {
            message: msg.into(),
            shown_at: Instant::now(),
            duration_secs,
        });
        self.snackbar_anim.set_target(1.0);
    }

    pub fn view(&self) -> Element<'_, Message> {
        let scheme = self.scheme();

        let main_layout = column![
            self.view_top_app_bar(scheme),
            self.view_divider(scheme),
            container(
                column![
                    self.view_input_and_options_card(scheme),
                    self.view_queue_header(scheme),
                    self.view_queue_body(scheme),
                ]
                .spacing(12)
                .height(Length::Fill)
            )
            .padding(iced::Padding::from([14, 20]))
            .width(Length::Fill)
            .height(Length::Fill),
            self.view_divider(scheme),
            self.view_bottom_bar(scheme),
        ]
        .width(Length::Fill)
        .height(Length::Fill);

        let base = container(main_layout)
            .width(Length::Fill)
            .height(Length::Fill)
            .style(move |_| container::Style {
                background: Some(Background::Color(scheme.surface)),
                ..Default::default()
            });

        let mut layers: Vec<Element<'_, Message>> = vec![base.into()];

        if !matches!(self.bootstrap, BootstrapStatus::Ready) {
            layers.push(self.view_bootstrap_overlay(scheme));
        }

        if self.rendered_sheet != ActiveSheet::None && self.sheet_anim.value > 0.005 {
            layers.push(self.view_sheet_overlay(scheme));
        }

        if let Some(sb) = &self.snackbar
            && self.snackbar_anim.value > 0.01
        {
            let eased = emphasized_decelerate(self.snackbar_anim.value);
            let lift = (1.0 - eased) * 18.0;
            let bar = container(
                column![
                    m3_snackbar(&sb.message, scheme, eased),
                    Space::new().height(Length::Fixed(76.0 - lift.min(18.0))),
                ]
                .align_x(Alignment::Center),
            )
            .width(Length::Fill)
            .height(Length::Fill)
            .align_x(Alignment::Center)
            .align_y(Alignment::End);
            layers.push(bar.into());
        }

        stack(layers).width(Length::Fill).height(Length::Fill).into()
    }
}

pub(super) fn truncate_chars(s: &str, max_chars: usize) -> String {
    let mut iter = s.chars();
    let collected: String = iter.by_ref().take(max_chars).collect();
    if iter.next().is_some() {
        format!("{collected}…")
    } else {
        collected
    }
}
