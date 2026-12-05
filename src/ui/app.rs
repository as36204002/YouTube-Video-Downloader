use std::fs;
use std::path::PathBuf;
use std::time::Instant;

use iced::futures::SinkExt;
use iced::widget::{
    Column, Row, Space, column, container, mouse_area, pick_list, row, scrollable, stack, text,
    text_input,
};
use iced::{
    Alignment, Background, Border, Element, Event, Length, Padding, Subscription, Task, Theme,
    keyboard, window,
};
use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;

use crate::core::bootstrapper::{BootstrapProgress, ToolBootstrapper};
use crate::core::command_builder::{build_arguments, format_command_for_log};
use crate::core::job::{DownloadJob, JobConfig, JobState, format_summary, plan_enqueue};
use crate::core::log_buffer::LogBuffer;
use crate::core::output_parser::{format_friendly_error, needs_tool_update, parse_line};
use crate::core::paths::AppPaths;
use crate::core::process_runner;
use crate::core::settings::{
    AppSettings, MediaFormat, QualityPresets, SettingsStore, TICKS_PER_DAY, ThemePreference,
    utc_now_dotnet_ticks,
};
use crate::core::shell_launcher;
use crate::core::updater::{self, ToolUpdateResult};
use crate::core::url_extractor::{
    VideoPlatform, detect_platform, extract_urls, is_supported_video_url,
};
use crate::core::APP_VERSION;
use crate::ui::icons;
use crate::ui::m3_theme::{FONT_MEDIUM, FONT_REGULAR, M3Scheme};
use crate::ui::motion::{SmoothFloat, damp, emphasized_decelerate, shake_offset};
use crate::ui::widgets::{
    M3AnimatedSwitch, M3CircularSpinner, M3LinearProgress, m3_badge, m3_card_style,
    m3_danger_tonal_button, m3_filled_button, m3_filter_chip, m3_icon_button, m3_job_card_style,
    m3_menu_style, m3_outlined_button, m3_pick_list_style, m3_scrollable_style,
    m3_segmented_button, m3_sheet_style, m3_snackbar, m3_text_button, m3_text_input_style,
    m3_tonal_button,
};

const AUTO_UPDATE_INTERVAL_TICKS: i64 = 2 * TICKS_PER_DAY;
const SHAKE_DURATION_SECS: f32 = 0.34;
const SNACKBAR_DURATION_SECS: f32 = 3.2;
const SNACKBAR_TIP_DURATION_SECS: f32 = 5.5;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActiveSheet {
    None,
    Settings,
    Logs,
}

#[derive(Debug, Clone)]
enum BootstrapStatus {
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
struct SnackbarState {
    message: String,
    shown_at: Instant,
    duration_secs: f32,
}

#[derive(Debug, Clone)]
pub enum Message {
    // 系統與動畫
    Tick(Instant),
    SystemThemeChanged(iced::theme::Mode),
    WindowEvent(Event),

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
    PickSaveFolder,
    SaveFolderPicked(Option<PathBuf>),
    OpenSaveFolder,
    CycleTheme,
    SetTheme(ThemePreference),
    SetCookiesSource(String),
    ToggleEmbedSubtitles,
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
    CopyAllLogs,
    ClearLogs,

    // 非同步事件
    BootstrapEvent(BootstrapStreamEvent),
    RetryBootstrap,
    DownloadEvent(DownloadStreamEvent),
    TriggerManualUpdate,
    ToolUpdateFinished {
        manual: bool,
        self_heal_job_id: Option<u64>,
        result: Result<ToolUpdateResult, String>,
    },
}

pub struct App {
    paths: AppPaths,
    settings: AppSettings,
    log: LogBuffer,

    // 主題與平滑動畫狀態
    system_mode: iced::theme::Mode,
    theme_dark_anim: SmoothFloat,
    last_frame_at: Option<Instant>,
    phase_secs: f32,

    // 網址與剪貼簿提示
    url_input: String,
    input_shake_at: Option<Instant>,
    clipboard_hint_url: Option<String>,
    last_dismissed_clipboard_url: Option<String>,
    bili_cookie_hint_shown: bool,

    // 任務佇列與執行狀態
    jobs: Vec<DownloadJob>,
    selected_job_id: Option<u64>,
    queue_paused: bool,
    active_job_id: Option<u64>,
    active_cancel: Option<CancellationToken>,

    // 首次下載核心元件 / 自我更新
    bootstrap: BootstrapStatus,
    bootstrap_progress_anim: SmoothFloat,
    bootstrap_cancel: Option<CancellationToken>,
    is_updating_tool: bool,
    update_cancel: Option<CancellationToken>,
    startup_update_checked: bool,

    // 彈出面板（設定 / 執行記錄）
    active_sheet: ActiveSheet,
    rendered_sheet: ActiveSheet,
    sheet_anim: SmoothFloat,
    subs_switch_anim: SmoothFloat,
    auto_update_switch_anim: SmoothFloat,

    // Snackbar 輕通知
    snackbar: Option<SnackbarState>,
    snackbar_anim: SmoothFloat,

    // 底部狀態提示
    footer_status: String,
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
        let auto_initial = if settings.auto_update { 1.0 } else { 0.0 };

        let mut app = Self {
            paths,
            settings,
            log,
            system_mode: iced::theme::Mode::None,
            theme_dark_anim: SmoothFloat::new(initial_dark, 11.0),
            last_frame_at: None,
            phase_secs: 0.0,
            url_input: String::new(),
            input_shake_at: None,
            clipboard_hint_url: None,
            last_dismissed_clipboard_url: None,
            bili_cookie_hint_shown: false,
            jobs: Vec::new(),
            selected_job_id: None,
            queue_paused: false,
            active_job_id: None,
            active_cancel: None,
            bootstrap: BootstrapStatus::Ready,
            bootstrap_progress_anim: SmoothFloat::new(0.0, 12.0),
            bootstrap_cancel: None,
            is_updating_tool: false,
            update_cancel: None,
            startup_update_checked: false,
            active_sheet: ActiveSheet::None,
            rendered_sheet: ActiveSheet::None,
            sheet_anim: SmoothFloat::new(0.0, 16.0),
            subs_switch_anim: SmoothFloat::new(subs_initial, 18.0),
            auto_update_switch_anim: SmoothFloat::new(auto_initial, 18.0),
            snackbar: None,
            snackbar_anim: SmoothFloat::new(0.0, 15.0),
            footer_status: String::new(),
        };

        app.log.append(&format!(
            "=== 影音下載器 (YouTube / Bilibili) v{APP_VERSION} (Rust + Material Design 3) 啟動 ==="
        ));

        let mut tasks = vec![
            iced::system::theme().map(Message::SystemThemeChanged),
            iced::clipboard::read().map(Message::ClipboardReadForHint),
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
        if let Some(id) = self.active_job_id
            && let Some(job) = self.jobs.iter().find(|j| j.id == id)
        {
            if job.is_indeterminate() {
                return format!("{} · 影音下載器", job.status_text);
            }
            return format!(
                "{:.0}% · 影音下載器",
                (job.progress * 100.0).clamp(0.0, 100.0)
            );
        }
        "影音下載器".to_string()
    }

    pub fn theme(&self) -> Theme {
        self.scheme().to_iced_theme()
    }

    fn scheme(&self) -> M3Scheme {
        M3Scheme::interpolated(self.theme_dark_anim.value)
    }

    fn desired_dark_target(&self) -> f32 {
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
            || self.auto_update_switch_anim.is_animating()
            || self.bootstrap_progress_anim.is_animating()
            || self.is_updating_tool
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
                    let _ = fs::create_dir_all(&path);
                    self.settings.save_directory = path;
                    self.persist_settings();
                    self.show_snackbar("已更新下載儲存位置");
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

            Message::SetCookiesSource(src) => {
                self.settings.cookies_source = QualityPresets::sanitize_cookies(&src);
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

            Message::ToggleStartStop => {
                if self.active_job_id.is_some() {
                    self.stop_active_download();
                    self.show_snackbar("已停止下載");
                    Task::none()
                } else {
                    self.queue_paused = false;
                    // 若沒有 Pending 但有 Stopped，將已停止的任務重新排入
                    let has_pending = self.jobs.iter().any(|j| j.state == JobState::Pending);
                    if !has_pending {
                        for job in &mut self.jobs {
                            if job.state == JobState::Stopped {
                                job.reset_for_retry();
                            }
                        }
                    }
                    self.pump_queue()
                }
            }

            Message::ClearCompleted => {
                let before = self.jobs.len();
                self.jobs.retain(|j| j.state != JobState::Completed);
                let removed = before.saturating_sub(self.jobs.len());
                if let Some(sel) = self.selected_job_id
                    && !self.jobs.iter().any(|j| j.id == sel)
                {
                    self.selected_job_id = None;
                }
                if removed > 0 {
                    self.show_snackbar(format!("已清除 {removed} 項已完成任務"));
                }
                Task::none()
            }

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

            Message::RetryJob(job_id) => {
                if let Some(job) = self.jobs.iter_mut().find(|j| j.id == job_id)
                    && job.can_retry()
                {
                    job.reset_for_retry();
                    self.queue_paused = false;
                    return self.pump_queue();
                }
                Task::none()
            }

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
                Task::none()
            }

            Message::CloseSheet => {
                self.active_sheet = ActiveSheet::None;
                self.sheet_anim.set_target(0.0);
                Task::none()
            }

            Message::CopyAllLogs => {
                let text = self.log.snapshot();
                self.show_snackbar("已複製執行記錄");
                iced::clipboard::write(text)
            }

            Message::ClearLogs => {
                self.log.clear();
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
                if self.active_job_id.is_some() {
                    self.show_snackbar("請等待目前下載完成或停止後再更新");
                    return Task::none();
                }
                self.start_tool_update(true, None)
            }

            Message::ToolUpdateFinished {
                manual,
                self_heal_job_id,
                result,
            } => self.handle_tool_update_finished(manual, self_heal_job_id, result),
        }
    }

    // ── 事件與業務流程邏輯 ──────────────────────────────────────────────────

    fn handle_window_event(&mut self, event: Event) -> Task<Message> {
        match event {
            Event::Window(window::Event::CloseRequested) => {
                if let Some(cancel) = self.active_cancel.take() {
                    cancel.cancel();
                }
                if let Some(cancel) = self.bootstrap_cancel.take() {
                    cancel.cancel();
                }
                if let Some(cancel) = self.update_cancel.take() {
                    cancel.cancel();
                }
                self.persist_settings();
                iced::exit()
            }

            Event::Window(window::Event::Resized(size)) => {
                if size.width >= 600.0 && size.height >= 420.0 {
                    self.settings.window_width = Some(size.width.round() as u32);
                    self.settings.window_height = Some(size.height.round() as u32);
                }
                Task::none()
            }

            Event::Window(window::Event::Moved(pos)) => {
                self.settings.window_x = Some(pos.x.round() as i32);
                self.settings.window_y = Some(pos.y.round() as i32);
                Task::none()
            }

            Event::Window(window::Event::Focused) => {
                if matches!(self.bootstrap, BootstrapStatus::Ready) {
                    iced::clipboard::read().map(Message::ClipboardReadForHint)
                } else {
                    Task::none()
                }
            }

            Event::Window(window::Event::FileDropped(path)) => {
                if !matches!(self.bootstrap, BootstrapStatus::Ready) {
                    return Task::none();
                }
                if let Ok(meta) = fs::metadata(&path)
                    && meta.is_file()
                    && meta.len() <= 512 * 1024
                    && let Ok(content) = fs::read_to_string(&path)
                {
                    return self.enqueue_from_text(&content, false);
                }
                Task::none()
            }

            Event::Keyboard(keyboard::Event::KeyPressed { key, modifiers, .. }) => {
                if key == keyboard::Key::Named(keyboard::key::Named::Escape)
                    && self.active_sheet != ActiveSheet::None
                {
                    self.active_sheet = ActiveSheet::None;
                    self.sheet_anim.set_target(0.0);
                    return Task::none();
                }

                if self.active_sheet != ActiveSheet::None
                    || !matches!(self.bootstrap, BootstrapStatus::Ready)
                {
                    return Task::none();
                }

                if modifiers.command()
                    && matches!(&key, keyboard::Key::Character(c) if c.eq_ignore_ascii_case("v"))
                {
                    return iced::clipboard::read().map(Message::ClipboardReadForPaste);
                }

                if key == keyboard::Key::Named(keyboard::key::Named::Delete)
                    && let Some(sel) = self.selected_job_id
                {
                    return self.remove_job(sel);
                }

                Task::none()
            }

            _ => Task::none(),
        }
    }

    fn update_clipboard_hint(&mut self, maybe_text: Option<String>) {
        let Some(raw) = maybe_text else {
            return;
        };
        let trimmed = raw.trim();
        if trimmed.len() > 2048 {
            return;
        }
        let urls = extract_urls(trimmed);
        if urls.len() != 1 || !is_supported_video_url(&urls[0]) {
            return;
        }
        let url = urls.into_iter().next().unwrap();
        if self.last_dismissed_clipboard_url.as_deref() == Some(url.as_str()) {
            return;
        }
        if self
            .jobs
            .iter()
            .any(|j| j.url == url && j.format == self.settings.format && j.is_duplicate_candidate())
        {
            return;
        }
        self.clipboard_hint_url = Some(url);
    }

    fn enqueue_from_text(&mut self, raw: &str, from_input_box: bool) -> Task<Message> {
        let urls = extract_urls(raw);
        if urls.is_empty() {
            if from_input_box {
                self.input_shake_at = Some(Instant::now());
                self.show_snackbar("未偵測到有效的影片網址或 BV 號");
            }
            return Task::none();
        }

        let fmt = self.settings.format;
        let qv = QualityPresets::clamp_video_index(self.settings.video_quality_index as isize);
        let qa = QualityPresets::clamp_audio_index(self.settings.audio_quality_index as isize);
        let quality_label = match fmt {
            MediaFormat::Mp4 => QualityPresets::VIDEO_LABELS[qv].to_string(),
            MediaFormat::Mp3 => QualityPresets::AUDIO_LABELS[qa].to_string(),
        };
        let max_video_height = QualityPresets::VIDEO_HEIGHTS[qv];
        let audio_bitrate = QualityPresets::AUDIO_BITRATES[qa].to_string();
        let save_dir = self.settings.save_directory.clone();
        let compat_mode = self.settings.compat_mode;
        let download_playlist = self.settings.download_playlist;
        let embed_subtitles = self.settings.embed_subtitles;
        let cookies_source = self.settings.cookies_source.clone();

        let batch = plan_enqueue(&self.jobs, &urls, fmt, |url| {
            DownloadJob::new(JobConfig {
                url,
                output_directory: save_dir.clone(),
                format: fmt,
                quality_label: quality_label.clone(),
                max_video_height,
                audio_bitrate: audio_bitrate.clone(),
                compat_mode,
                download_playlist,
                embed_subtitles,
                cookies_source: cookies_source.clone(),
            })
        });

        let added = batch.added_count();
        let dups = batch.duplicate_count;
        let should_start = batch.should_start_queue();
        let has_new_bilibili = batch
            .added_jobs
            .iter()
            .any(|j| j.platform() == VideoPlatform::Bilibili);

        for job in batch.added_jobs {
            if self.clipboard_hint_url.as_deref() == Some(job.url.as_str()) {
                self.clipboard_hint_url = None;
            }
            self.jobs.push(job);
        }

        if from_input_box {
            self.url_input.clear();
        }

        let show_bili_cookie_tip = added > 0
            && has_new_bilibili
            && !self.bili_cookie_hint_shown
            && QualityPresets::sanitize_cookies(&self.settings.cookies_source)
                == QualityPresets::COOKIES_NONE;

        if show_bili_cookie_tip {
            self.bili_cookie_hint_shown = true;
            let msg = if added == 1 && dups == 0 {
                "已加入 Bilibili 下載（1080p+ 高畫質或防 412 限流建議於設定開啟瀏覽器 Cookies）"
                    .to_string()
            } else {
                format!("已加入 {added} 項下載（Bilibili 1080p+ 高畫質建議於設定開啟瀏覽器 Cookies）")
            };
            self.show_snackbar_for(msg, SNACKBAR_TIP_DURATION_SECS);
        } else if added > 0 && dups > 0 {
            self.show_snackbar(format!("已加入 {added} 項下載（略過 {dups} 項重複）"));
        } else if added > 0 {
            self.show_snackbar(if added == 1 {
                "已加入下載佇列".to_string()
            } else {
                format!("已加入 {added} 項至下載佇列")
            });
        } else if dups > 0 {
            // 純重複貼上：依 v1.2.1 規範顯示提示且不解除暫停狀態
            self.show_snackbar(format!("此連結已在下載佇列中（略過 {dups} 項重複）"));
        }

        if should_start {
            self.queue_paused = false;
            return self.pump_queue();
        }
        Task::none()
    }

    fn start_bootstrap(&mut self) -> Task<Message> {
        if let Some(old) = self.bootstrap_cancel.take() {
            old.cancel();
        }
        let cancel = CancellationToken::new();
        self.bootstrap_cancel = Some(cancel.clone());
        self.bootstrap = BootstrapStatus::Running {
            title: "正在準備核心元件".to_string(),
            detail: "正在連線至 GitHub 檢查最新版本…".to_string(),
            indeterminate: true,
        };
        self.bootstrap_progress_anim.value = 0.0;
        self.bootstrap_progress_anim.target = 0.0;

        let paths = self.paths.clone();
        let stream = iced::stream::channel(
            128,
            move |mut tx: iced::futures::channel::mpsc::Sender<Message>| async move {
                let (raw_tx, mut raw_rx) = mpsc::unbounded_channel::<BootstrapStreamEvent>();
                let paths_bg = paths.clone();
                let cancel_bg = cancel.clone();

                let worker = tokio::spawn(async move {
                    let bootstrapper = match ToolBootstrapper::new() {
                        Ok(b) => b,
                        Err(err) => {
                            let _ = raw_tx.send(BootstrapStreamEvent::Finished(Err(err)));
                            return;
                        }
                    };
                    let tx_p = raw_tx.clone();
                    let tx_l = raw_tx.clone();
                    let tx_y = raw_tx.clone();
                    let res = bootstrapper
                        .ensure_tools(
                            &paths_bg,
                            move |p| {
                                let _ = tx_p.send(BootstrapStreamEvent::Progress(p));
                            },
                            move |l| {
                                let _ = tx_l.send(BootstrapStreamEvent::Log(l));
                            },
                            move || {
                                let _ = tx_y.send(BootstrapStreamEvent::YtDlpInstalled);
                            },
                            cancel_bg,
                        )
                        .await;
                    let _ = raw_tx.send(BootstrapStreamEvent::Finished(res));
                });

                while let Some(ev) = raw_rx.recv().await {
                    if tx.send(Message::BootstrapEvent(ev)).await.is_err() {
                        break;
                    }
                }
                let _ = worker.await;
            },
        );

        Task::stream(stream)
    }

    fn handle_bootstrap_event(&mut self, ev: BootstrapStreamEvent) -> Task<Message> {
        match ev {
            BootstrapStreamEvent::Progress(p) => {
                self.bootstrap_progress_anim.set_target(p.fraction);
                self.bootstrap = BootstrapStatus::Running {
                    title: p.title,
                    detail: p.detail,
                    indeterminate: p.indeterminate,
                };
                Task::none()
            }
            BootstrapStreamEvent::Log(line) => {
                self.log.append(&line);
                Task::none()
            }
            BootstrapStreamEvent::YtDlpInstalled => {
                self.settings.last_update_check_utc_ticks = utc_now_dotnet_ticks();
                self.persist_settings();
                Task::none()
            }
            BootstrapStreamEvent::Finished(res) => {
                self.bootstrap_cancel = None;
                match res {
                    Ok(()) => {
                        self.bootstrap = BootstrapStatus::Ready;
                        self.log.append("所有核心元件就緒。");
                        self.show_snackbar("核心元件已準備完成");
                        if let Some(t) = self.maybe_start_startup_auto_update() {
                            return t;
                        }
                        self.pump_queue()
                    }
                    Err(err) => {
                        self.log.append(&format!("[核心元件安裝失敗] {err}"));
                        self.bootstrap = BootstrapStatus::Failed(err);
                        Task::none()
                    }
                }
            }
        }
    }

    fn maybe_start_startup_auto_update(&mut self) -> Option<Task<Message>> {
        if self.startup_update_checked || !self.settings.auto_update || self.is_updating_tool {
            return None;
        }
        self.startup_update_checked = true;
        if !self.paths.yt_dlp_path.is_file() {
            return None;
        }
        let now = utc_now_dotnet_ticks();
        let elapsed = now.saturating_sub(self.settings.last_update_check_utc_ticks);
        if self.settings.last_update_check_utc_ticks > 0 && elapsed < AUTO_UPDATE_INTERVAL_TICKS {
            return None;
        }
        Some(self.start_tool_update(false, None))
    }

    fn start_tool_update(&mut self, manual: bool, self_heal_job_id: Option<u64>) -> Task<Message> {
        if let Some(old) = self.update_cancel.take() {
            old.cancel();
        }
        let cancel = CancellationToken::new();
        self.update_cancel = Some(cancel.clone());
        self.is_updating_tool = true;
        self.footer_status = "正在檢查並更新 yt-dlp…".to_string();
        self.log.append("開始執行 yt-dlp -U 自我更新…");

        let paths = self.paths.clone();
        Task::perform(
            async move { updater::update_yt_dlp(&paths, cancel).await },
            move |result| Message::ToolUpdateFinished {
                manual,
                self_heal_job_id,
                result,
            },
        )
    }

    fn handle_tool_update_finished(
        &mut self,
        manual: bool,
        self_heal_job_id: Option<u64>,
        result: Result<ToolUpdateResult, String>,
    ) -> Task<Message> {
        self.is_updating_tool = false;
        self.update_cancel = None;
        self.footer_status.clear();

        match &result {
            Ok(r) => {
                if !r.output.trim().is_empty() {
                    self.log.append(r.output.trim());
                }
                if r.succeeded {
                    self.settings.last_update_check_utc_ticks = utc_now_dotnet_ticks();
                    self.persist_settings();
                    if manual {
                        let msg = if r.output.contains("up to date") {
                            "yt-dlp 已是最新版本"
                        } else {
                            "yt-dlp 已更新完成"
                        };
                        self.show_snackbar(msg);
                    }
                } else if !r.cancelled && manual {
                    self.show_snackbar(format!(
                        "yt-dlp 更新失敗（代碼 {}），請查看執行記錄",
                        r.exit_code
                    ));
                }
            }
            Err(err) => {
                self.log.append(&format!("[yt-dlp 更新錯誤] {err}"));
                if manual {
                    self.show_snackbar("yt-dlp 更新失敗，請查看執行記錄");
                }
            }
        }

        // 若為下載失敗觸發的自癒更新，回到佇列重新嘗試該任務一次
        if let Some(job_id) = self_heal_job_id {
            if let Some(job) = self.jobs.iter_mut().find(|j| j.id == job_id)
                && !job.removed
                && !job.stop_requested
            {
                let succeeded = matches!(&result, Ok(r) if r.succeeded);
                if succeeded {
                    job.state = JobState::Pending;
                    job.status_text = "元件已更新，準備重試…".to_string();
                } else {
                    job.state = JobState::Failed;
                    job.status_text = format_friendly_error(job.last_error.as_deref())
                        .unwrap_or_else(|| "下載失敗（自動更新核心失敗）".to_string());
                }
            }
            self.active_job_id = None;
        }

        self.pump_queue()
    }

    fn pump_queue(&mut self) -> Task<Message> {
        if self.queue_paused
            || self.active_job_id.is_some()
            || self.is_updating_tool
            || !matches!(self.bootstrap, BootstrapStatus::Ready)
        {
            return Task::none();
        }

        let Some(job_idx) = self.jobs.iter().position(|j| j.state == JobState::Pending) else {
            return Task::none();
        };

        let job = &mut self.jobs[job_idx];
        let _ = fs::create_dir_all(&job.output_directory);
        job.reset_for_run();
        let job_id = job.id;
        let run_id = job.run_id;
        let args = build_arguments(job, &self.paths.bin_dir);
        let cmd_preview = format_command_for_log("yt-dlp.exe", &args);
        self.log.append(&format!("\n{cmd_preview}"));

        let cancel = CancellationToken::new();
        self.active_job_id = Some(job_id);
        self.active_cancel = Some(cancel.clone());

        let yt_dlp_path = self.paths.yt_dlp_path.clone();
        let bin_dir = self.paths.bin_dir.clone();

        let stream = iced::stream::channel(
            256,
            move |mut tx: iced::futures::channel::mpsc::Sender<Message>| async move {
            let (raw_tx, mut raw_rx) = mpsc::unbounded_channel::<DownloadStreamEvent>();
            let tx_line = raw_tx.clone();

            let worker = tokio::spawn(async move {
                let res = process_runner::run_streaming(
                    &yt_dlp_path,
                    &args,
                    &bin_dir,
                    move |line| {
                        let _ = tx_line.send(DownloadStreamEvent::Line {
                            job_id,
                            run_id,
                            line,
                        });
                    },
                    cancel,
                    true,
                )
                .await;
                let _ = raw_tx.send(DownloadStreamEvent::Finished {
                    job_id,
                    run_id,
                    result: res,
                });
            });

            while let Some(ev) = raw_rx.recv().await {
                if tx.send(Message::DownloadEvent(ev)).await.is_err() {
                    break;
                }
            }
            let _ = worker.await;
        });

        Task::stream(stream)
    }

    fn handle_download_event(&mut self, ev: DownloadStreamEvent) -> Task<Message> {
        match ev {
            DownloadStreamEvent::Line {
                job_id,
                run_id,
                line,
            } => {
                self.log.append(&line);
                if let Some(job) = self.jobs.iter_mut().find(|j| j.id == job_id) {
                    // 嚴格比對 run_id 與執行中狀態，避免停止或移除後的遲到輸出覆寫狀態
                    if job.run_id == run_id
                        && !job.removed
                        && !job.stop_requested
                        && job.state == JobState::Downloading
                    {
                        parse_line(job, &line);
                    }
                }
                Task::none()
            }

            DownloadStreamEvent::Finished {
                job_id,
                run_id,
                result,
            } => {
                if self.active_job_id == Some(job_id) {
                    self.active_cancel = None;
                }

                let mut trigger_self_heal = false;

                if let Some(job) = self.jobs.iter_mut().find(|j| j.id == job_id) {
                    if job.run_id != run_id || job.removed {
                        if self.active_job_id == Some(job_id) {
                            self.active_job_id = None;
                        }
                        return self.pump_queue();
                    }

                    if job.stop_requested {
                        job.state = JobState::Stopped;
                        job.status_text = "已停止".to_string();
                    } else {
                        match result {
                            Ok(0) => {
                                job.state = JobState::Completed;
                                job.progress = 1.0;
                                job.status_text = "已完成".to_string();
                            }
                            Ok(code) => {
                                if !job.self_heal_attempted
                                    && needs_tool_update(job.last_error.as_deref())
                                {
                                    job.self_heal_attempted = true;
                                    job.state = JobState::UpdatingTool;
                                    job.status_text = "偵測到元件過舊，正在自動更新 yt-dlp…".to_string();
                                    trigger_self_heal = true;
                                } else {
                                    job.state = JobState::Failed;
                                    job.status_text = format_friendly_error(job.last_error.as_deref())
                                        .unwrap_or_else(|| format!("下載失敗（代碼 {code}）"));
                                }
                            }
                            Err(err) => {
                                self.log.append(&format!("[程序錯誤] {err}"));
                                job.last_error = Some(err.clone());
                                job.state = JobState::Failed;
                                job.status_text = err;
                            }
                        }
                    }
                }

                if trigger_self_heal {
                    return self.start_tool_update(false, Some(job_id));
                }

                if self.active_job_id == Some(job_id) {
                    self.active_job_id = None;
                }
                self.pump_queue()
            }
        }
    }

    fn stop_active_download(&mut self) {
        self.queue_paused = true;
        if let Some(id) = self.active_job_id
            && let Some(job) = self.jobs.iter_mut().find(|j| j.id == id)
        {
            job.stop_requested = true;
            job.state = JobState::Stopped;
            job.status_text = "已停止".to_string();
        }
        if let Some(cancel) = self.active_cancel.take() {
            cancel.cancel();
        }
        self.active_job_id = None;
    }

    fn remove_job(&mut self, job_id: u64) -> Task<Message> {
        let was_active = self.active_job_id == Some(job_id);
        if let Some(job) = self.jobs.iter_mut().find(|j| j.id == job_id) {
            job.removed = true;
            job.stop_requested = true;
        }
        if was_active {
            if let Some(cancel) = self.active_cancel.take() {
                cancel.cancel();
            }
            self.active_job_id = None;
        }
        self.jobs.retain(|j| j.id != job_id);
        if self.selected_job_id == Some(job_id) {
            self.selected_job_id = None;
        }
        if was_active && !self.queue_paused {
            return self.pump_queue();
        }
        Task::none()
    }

    fn persist_settings(&self) {
        let log = self.log.clone();
        SettingsStore::save(&self.paths.settings_path, &self.settings, |err| {
            log.append(&format!("[設定警告] {err}"));
        });
    }

    fn show_snackbar(&mut self, msg: impl Into<String>) {
        self.show_snackbar_for(msg, SNACKBAR_DURATION_SECS);
    }

    fn show_snackbar_for(&mut self, msg: impl Into<String>, duration_secs: f32) {
        self.snackbar = Some(SnackbarState {
            message: msg.into(),
            shown_at: Instant::now(),
            duration_secs,
        });
        self.snackbar_anim.set_target(1.0);
    }

    // ── Material Design 3 視圖建構 ──────────────────────────────────────────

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
            .padding(Padding::from([14, 20]))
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

        // 1. 首次下載核心元件 / 權限錯誤阻斷對話框
        if !matches!(self.bootstrap, BootstrapStatus::Ready) {
            layers.push(self.view_bootstrap_overlay(scheme));
        }

        // 2. 浮動 Modal Sheet（設定 / 執行記錄）帶淡入與緩動滑動（位於阻斷層之上以便失敗時檢視記錄）
        if self.rendered_sheet != ActiveSheet::None && self.sheet_anim.value > 0.005 {
            layers.push(self.view_sheet_overlay(scheme));
        }

        // 3. M3 Snackbar 輕通知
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

    fn view_top_app_bar(&self, scheme: M3Scheme) -> Element<'_, Message> {
        let brand_icon = container(icons::icon(icons::DOWNLOAD, 21.0, scheme.on_primary_container))
            .width(Length::Fixed(38.0))
            .height(Length::Fixed(38.0))
            .center_x(Length::Fill)
            .center_y(Length::Fill)
            .style(move |_| container::Style {
                background: Some(Background::Color(scheme.primary_container)),
                border: Border {
                    radius: 12.0.into(),
                    ..Default::default()
                },
                ..Default::default()
            });

        let title = row![
            brand_icon,
            text("影音下載器")
                .font(FONT_MEDIUM)
                .size(19)
                .color(scheme.on_surface),
            m3_badge(
                "YouTube · Bilibili",
                scheme.surface_container_high,
                scheme.on_surface_variant,
            ),
        ]
        .spacing(12)
        .align_y(Alignment::Center);

        let theme_icon = match self.settings.theme {
            ThemePreference::System => icons::CONTRAST,
            ThemePreference::Light => icons::LIGHT_MODE,
            ThemePreference::Dark => icons::DARK_MODE,
        };

        let mut right_actions = Row::new().spacing(4).align_y(Alignment::Center);

        if self.is_updating_tool {
            right_actions = right_actions.push(
                container(
                    row![
                        M3CircularSpinner {
                            phase_secs: self.phase_secs,
                            color: scheme.primary,
                            size: 16.0,
                        }
                        .view(),
                        text("更新核心中…")
                            .font(FONT_MEDIUM)
                            .size(13.5)
                            .color(scheme.on_secondary_container),
                    ]
                    .spacing(7)
                    .align_y(Alignment::Center),
                )
                .padding(Padding::from([6, 12]))
                .style(move |_| container::Style {
                    background: Some(Background::Color(scheme.secondary_container)),
                    border: Border {
                        radius: 16.0.into(),
                        ..Default::default()
                    },
                    ..Default::default()
                }),
            );
            right_actions = right_actions.push(Space::new().width(6));
        }

        right_actions = right_actions
            .push(
                m3_icon_button(theme_icon, scheme, scheme.on_surface_variant, 22.0, 38.0)
                    .on_press(Message::CycleTheme),
            )
            .push(
                m3_icon_button(
                    icons::TERMINAL,
                    scheme,
                    scheme.on_surface_variant,
                    22.0,
                    38.0,
                )
                .on_press(Message::OpenSheet(ActiveSheet::Logs)),
            )
            .push(
                m3_icon_button(
                    icons::SETTINGS,
                    scheme,
                    scheme.on_surface_variant,
                    22.0,
                    38.0,
                )
                .on_press(Message::OpenSheet(ActiveSheet::Settings)),
            );

        container(
            row![title, Space::new().width(Length::Fill), right_actions]
                .align_y(Alignment::Center)
                .width(Length::Fill),
        )
        .padding(Padding::from([12, 22]))
        .width(Length::Fill)
        .into()
    }

    fn view_input_and_options_card(&self, scheme: M3Scheme) -> Element<'_, Message> {
        let shake_dx = self
            .input_shake_at
            .map(|t| shake_offset(t.elapsed().as_secs_f32(), SHAKE_DURATION_SECS))
            .unwrap_or(0.0);
        let is_error = self.input_shake_at.is_some();

        let url_field = text_input(
            "貼上 YouTube / Bilibili 網址或 BV 號，按 Enter 加入…",
            &self.url_input,
        )
        .on_input(Message::UrlInputChanged)
        .on_submit(Message::SubmitUrlInput)
        .padding(Padding::from([11, 16]))
        .size(15)
        .style(move |_theme, status| m3_text_input_style(scheme, status, is_error));

        let add_btn = m3_filled_button(
            row![
                icons::icon(icons::ADD, 19.0, scheme.on_primary),
                text("加入佇列").font(FONT_MEDIUM).size(15),
            ]
            .spacing(6)
            .align_y(Alignment::Center),
            scheme,
        )
        .padding(Padding::from([10, 22]))
        .on_press(Message::SubmitUrlInput);

        let left_pad = (shake_dx.max(0.0)) as u16;
        let right_pad = ((-shake_dx).max(0.0)) as u16;
        let input_row = row![
            Space::new().width(Length::Fixed(left_pad as f32)),
            url_field,
            Space::new().width(Length::Fixed(right_pad as f32)),
            add_btn,
        ]
        .spacing(10)
        .align_y(Alignment::Center);

        // 格式 Segmented Button
        let format_segmented = m3_segmented_button(
            &[
                (
                    "MP4 影片",
                    self.settings.format == MediaFormat::Mp4,
                    Message::SetFormat(MediaFormat::Mp4),
                ),
                (
                    "MP3 音訊",
                    self.settings.format == MediaFormat::Mp3,
                    Message::SetFormat(MediaFormat::Mp3),
                ),
            ],
            scheme,
        );

        // 畫質 / 音質 Pick List
        let quality_options: Vec<String> = match self.settings.format {
            MediaFormat::Mp4 => QualityPresets::VIDEO_LABELS
                .iter()
                .map(|s| (*s).to_string())
                .collect(),
            MediaFormat::Mp3 => QualityPresets::AUDIO_LABELS
                .iter()
                .map(|s| (*s).to_string())
                .collect(),
        };
        let selected_quality = match self.settings.format {
            MediaFormat::Mp4 => {
                let idx = QualityPresets::clamp_video_index(self.settings.video_quality_index as isize);
                Some(QualityPresets::VIDEO_LABELS[idx].to_string())
            }
            MediaFormat::Mp3 => {
                let idx = QualityPresets::clamp_audio_index(self.settings.audio_quality_index as isize);
                Some(QualityPresets::AUDIO_LABELS[idx].to_string())
            }
        };

        let quality_picker = pick_list(quality_options, selected_quality, Message::SetQualityLabel)
            .padding(Padding::from([8, 14]))
            .text_size(14.5)
            .width(Length::Fixed(108.0))
            .style(move |_theme, status| m3_pick_list_style(scheme, status))
            .menu_style(move |_theme| m3_menu_style(scheme));

        // M3 Filter Chips
        let compat_enabled = self.settings.format == MediaFormat::Mp4;
        let compat_chip = m3_filter_chip(
            "相容模式",
            self.settings.compat_mode && compat_enabled,
            compat_enabled,
            scheme,
            Message::ToggleCompatMode,
        );
        let playlist_chip = m3_filter_chip(
            "清單／分P",
            self.settings.download_playlist,
            true,
            scheme,
            Message::TogglePlaylist,
        );

        // 儲存位置快速按鈕
        let folder_label = self
            .settings
            .save_directory
            .file_name()
            .and_then(|n| n.to_str())
            .filter(|s| !s.is_empty())
            .map(ToString::to_string)
            .unwrap_or_else(|| self.settings.save_directory.to_string_lossy().to_string());

        let folder_btn = m3_outlined_button(
            row![
                icons::icon(icons::FOLDER, 17.0, scheme.primary),
                text(truncate_chars(&folder_label, 16))
                    .font(FONT_MEDIUM)
                    .size(14),
            ]
            .spacing(6)
            .align_y(Alignment::Center),
            scheme,
        )
        .on_press(Message::PickSaveFolder);

        let options_row = row![
            format_segmented,
            quality_picker,
            compat_chip,
            playlist_chip,
            Space::new().width(Length::Fill),
            folder_btn,
        ]
        .spacing(10)
        .align_y(Alignment::Center);

        let mut card_col = Column::new().spacing(14).push(input_row);

        // 剪貼簿自動偵測 YouTube / Bilibili 連結輕量提示條
        if let Some(hint_url) = &self.clipboard_hint_url {
            let hint_platform = detect_platform(hint_url);
            let (hint_bg, hint_fg, hint_accent, hint_prefix) = match hint_platform {
                VideoPlatform::Bilibili => (
                    M3Scheme::with_alpha(scheme.bili_container, 0.78),
                    scheme.on_bili_container,
                    scheme.on_bili_container,
                    format!("剪貼簿 {} 連結：", hint_platform.label()),
                ),
                VideoPlatform::YouTube => (
                    M3Scheme::with_alpha(scheme.secondary_container, 0.75),
                    scheme.on_secondary_container,
                    scheme.primary,
                    format!("剪貼簿 {} 連結：", hint_platform.label()),
                ),
                VideoPlatform::Other => (
                    M3Scheme::with_alpha(scheme.secondary_container, 0.75),
                    scheme.on_secondary_container,
                    scheme.primary,
                    "剪貼簿連結：".to_string(),
                ),
            };

            let hint_bar = container(
                row![
                    icons::icon(icons::LINK, 17.0, hint_fg),
                    text(format!("{hint_prefix}{}", truncate_chars(hint_url, 48)))
                        .size(14)
                        .color(hint_fg),
                    Space::new().width(Length::Fill),
                    m3_text_button(
                        text("一鍵加入").font(FONT_MEDIUM).size(14),
                        scheme,
                        hint_accent,
                    )
                    .padding(Padding::from([5, 12]))
                    .on_press(Message::AcceptClipboardHint),
                    m3_icon_button(icons::CLOSE, scheme, hint_fg, 17.0, 30.0)
                        .on_press(Message::DismissClipboardHint),
                ]
                .spacing(8)
                .align_y(Alignment::Center),
            )
            .padding(Padding::from([7, 14]))
            .width(Length::Fill)
            .style(move |_| container::Style {
                background: Some(Background::Color(hint_bg)),
                border: Border {
                    radius: 10.0.into(),
                    ..Default::default()
                },
                ..Default::default()
            });
            card_col = card_col.push(hint_bar);
        }

        card_col = card_col.push(options_row);

        container(card_col)
            .padding(Padding::from([16, 18]))
            .width(Length::Fill)
            .style(move |_| m3_card_style(scheme))
            .into()
    }

    fn view_queue_header(&self, scheme: M3Scheme) -> Element<'_, Message> {
        let summary = format_summary(&self.jobs);
        let completed_count = self
            .jobs
            .iter()
            .filter(|j| j.state == JobState::Completed)
            .count();

        let mut clear_btn = m3_text_button(
            text("清除已完成").font(FONT_MEDIUM).size(14),
            scheme,
            scheme.on_surface_variant,
        )
        .padding(Padding::from([6, 12]));

        if completed_count > 0 {
            clear_btn = clear_btn.on_press(Message::ClearCompleted);
        }

        row![
            text("下載佇列")
                .font(FONT_MEDIUM)
                .size(15)
                .color(scheme.on_surface_variant),
            m3_badge(summary, scheme.surface_container_high, scheme.on_surface_variant),
            Space::new().width(Length::Fill),
            clear_btn,
        ]
        .spacing(10)
        .align_y(Alignment::Center)
        .into()
    }

    fn view_queue_body(&self, scheme: M3Scheme) -> Element<'_, Message> {
        if self.jobs.is_empty() {
            let empty_icon = container(icons::icon(icons::DOWNLOAD, 30.0, scheme.on_surface_variant))
                .width(Length::Fixed(64.0))
                .height(Length::Fixed(64.0))
                .center_x(Length::Fill)
                .center_y(Length::Fill)
                .style(move |_| container::Style {
                    background: Some(Background::Color(scheme.surface_container_high)),
                    border: Border {
                        radius: 32.0.into(),
                        ..Default::default()
                    },
                    ..Default::default()
                });

            return container(
                column![
                    empty_icon,
                    text("尚無下載項目")
                        .font(FONT_MEDIUM)
                        .size(17)
                        .color(scheme.on_surface),
                    text("貼上 YouTube／Bilibili 網址或 BV 號、直接按 Ctrl+V，或將文字檔拖曳到此視窗")
                        .size(14)
                        .color(scheme.on_surface_variant),
                ]
                .spacing(10)
                .align_x(Alignment::Center),
            )
            .width(Length::Fill)
            .height(Length::Fill)
            .center_x(Length::Fill)
            .center_y(Length::Fill)
            .into();
        }

        let mut list = Column::new().spacing(10).padding(Padding {
            top: 0.0,
            right: 6.0,
            bottom: 8.0,
            left: 0.0,
        });

        for job in &self.jobs {
            list = list.push(self.view_job_card(job, scheme));
        }

        scrollable(list)
            .height(Length::Fill)
            .width(Length::Fill)
            .style(move |_theme, status| m3_scrollable_style(scheme, status))
            .into()
    }

    fn view_job_card<'a>(&self, job: &'a DownloadJob, scheme: M3Scheme) -> Element<'a, Message> {
        let selected = self.selected_job_id == Some(job.id);
        let active = job.is_active();
        let job_id = job.id;

        // 卡片進場滑入微動畫（320ms Emphasized Decelerate）
        let age = job.created_at.elapsed().as_secs_f32();
        let enter_t = emphasized_decelerate((age / 0.32).clamp(0.0, 1.0));
        let enter_offset = ((1.0 - enter_t) * 10.0).max(0.0);

        // 狀態語意顏色與標籤
        let (status_label, badge_bg, badge_fg, bar_color) = match job.state {
            JobState::Pending => (
                "排隊中".to_string(),
                scheme.surface_container_highest,
                scheme.on_surface_variant,
                scheme.outline,
            ),
            JobState::Downloading => {
                let lbl = if job.is_indeterminate() {
                    if job.status_text.is_empty() {
                        "解析中…".to_string()
                    } else {
                        job.status_text.clone()
                    }
                } else {
                    format!("{:.0}%", (job.displayed_progress * 100.0).clamp(0.0, 100.0))
                };
                (
                    lbl,
                    scheme.primary_container,
                    scheme.on_primary_container,
                    scheme.primary,
                )
            }
            JobState::UpdatingTool => (
                "更新核心中".to_string(),
                scheme.primary_container,
                scheme.on_primary_container,
                scheme.primary,
            ),
            JobState::Completed => (
                "已完成".to_string(),
                scheme.tertiary_container,
                scheme.on_tertiary_container,
                scheme.tertiary,
            ),
            JobState::Failed => (
                "失敗".to_string(),
                scheme.error_container,
                scheme.on_error_container,
                scheme.error,
            ),
            JobState::Stopped => (
                "已停止".to_string(),
                scheme.surface_container_highest,
                scheme.on_surface_variant,
                scheme.outline,
            ),
        };

        let status_chip: Element<'_, Message> = if active {
            container(
                row![
                    M3CircularSpinner {
                        phase_secs: self.phase_secs,
                        color: badge_fg,
                        size: 14.0,
                    }
                    .view(),
                    text(status_label)
                        .font(FONT_MEDIUM)
                        .size(13)
                        .color(badge_fg),
                ]
                .spacing(6)
                .align_y(Alignment::Center),
            )
            .padding(Padding::from([4, 10]))
            .style(move |_| container::Style {
                background: Some(Background::Color(badge_bg)),
                border: Border {
                    radius: 8.0.into(),
                    ..Default::default()
                },
                ..Default::default()
            })
            .into()
        } else {
            m3_badge(status_label, badge_bg, badge_fg).into()
        };

        // 快捷操作按鈕
        let mut actions = Row::new().spacing(2).align_y(Alignment::Center);

        if job.state == JobState::Completed {
            actions = actions
                .push(
                    m3_icon_button(icons::OPEN_IN_NEW, scheme, scheme.primary, 18.0, 34.0)
                        .on_press(Message::OpenJobMedia(job_id)),
                )
                .push(
                    m3_icon_button(
                        icons::FOLDER_OPEN,
                        scheme,
                        scheme.on_surface_variant,
                        18.0,
                        34.0,
                    )
                    .on_press(Message::RevealJobInExplorer(job_id)),
                );
        }

        if job.can_retry() {
            actions = actions.push(
                m3_icon_button(
                    icons::REFRESH,
                    scheme,
                    scheme.on_surface_variant,
                    18.0,
                    34.0,
                )
                .on_press(Message::RetryJob(job_id)),
            );
        }

        actions = actions
            .push(
                m3_icon_button(icons::COPY, scheme, scheme.on_surface_variant, 17.0, 34.0)
                    .on_press(Message::CopyJobUrl(job_id)),
            )
            .push(
                m3_icon_button(
                    icons::DELETE,
                    scheme,
                    scheme.on_surface_variant,
                    18.0,
                    34.0,
                )
                .on_press(Message::RemoveJob(job_id)),
            );

        let title_str = truncate_chars(job.display_title(), 50);
        let mut top_row = Row::new()
            .spacing(8)
            .align_y(Alignment::Center)
            .push(
                text(title_str)
                    .font(FONT_MEDIUM)
                    .size(15.5)
                    .color(M3Scheme::with_alpha(scheme.on_surface, enter_t))
                    .width(Length::Fill),
            );

        let platform = job.platform();
        match platform {
            VideoPlatform::Bilibili => {
                top_row = top_row.push(m3_badge(
                    platform.label(),
                    scheme.bili_container,
                    scheme.on_bili_container,
                ));
            }
            VideoPlatform::YouTube => {
                top_row = top_row.push(m3_badge(
                    platform.label(),
                    scheme.surface_container_high,
                    scheme.on_surface_variant,
                ));
            }
            VideoPlatform::Other => {}
        }

        top_row = top_row
            .push(m3_badge(
                job.format_badge(),
                scheme.surface_container_high,
                scheme.on_surface_variant,
            ))
            .push(status_chip)
            .push(actions);

        let mut card_content = Column::new().spacing(8).push(top_row);

        // 進行中 / 已完成 / 失敗 / 停止且有進度時呈現 M3 線性進度條
        let show_progress_bar = active
            || job.state == JobState::Completed
            || job.displayed_progress > 0.005;
        if show_progress_bar {
            let bar = M3LinearProgress {
                progress: if job.state == JobState::Completed {
                    1.0
                } else {
                    job.displayed_progress
                },
                indeterminate: job.is_indeterminate(),
                phase_secs: self.phase_secs,
                active_color: bar_color,
                track_color: scheme.surface_container_highest,
                show_stop_dot: active && !job.is_indeterminate(),
            }
            .view();
            card_content = card_content.push(bar);
        }

        // 副標題 / 狀態明細 / 錯誤訊息
        let (detail_text, detail_color) = match job.state {
            JobState::Failed => (
                if job.status_text.is_empty() {
                    "下載失敗".to_string()
                } else {
                    job.status_text.clone()
                },
                scheme.error,
            ),
            JobState::Completed => {
                let path_hint = job
                    .final_path
                    .as_ref()
                    .and_then(|p| p.file_name())
                    .and_then(|n| n.to_str())
                    .map(|n| format!("已儲存：{n}"))
                    .unwrap_or_else(|| {
                        format!("已儲存至 {}", job.output_directory.to_string_lossy())
                    });
                (path_hint, scheme.on_surface_variant)
            }
            JobState::Downloading | JobState::UpdatingTool => {
                let txt = if job.status_text.is_empty() {
                    job.url.clone()
                } else {
                    job.status_text.clone()
                };
                (txt, scheme.on_surface_variant)
            }
            _ => (
                if job.title.is_some() {
                    job.url.clone()
                } else {
                    format!("儲存至 {}", job.output_directory.to_string_lossy())
                },
                scheme.on_surface_variant,
            ),
        };

        let mut meta_row = Row::new()
            .spacing(8)
            .align_y(Alignment::Center)
            .push(
                text(truncate_chars(&detail_text, 82))
                    .size(13.5)
                    .color(detail_color)
                    .width(Length::Fill),
            );

        if job.state == JobState::Downloading && !job.is_indeterminate() {
            meta_row = meta_row.push(
                text(format!(
                    "{:.1}%",
                    (job.displayed_progress * 100.0).clamp(0.0, 100.0)
                ))
                .font(FONT_MEDIUM)
                .size(13.5)
                .color(scheme.primary),
            );
        }

        card_content = card_content.push(meta_row);

        let card = container(card_content)
            .padding(Padding::from([13, 16]))
            .width(Length::Fill)
            .style(move |_| m3_job_card_style(scheme, selected, active));

        let wrapped = container(card).padding(Padding {
            top: enter_offset,
            right: 0.0,
            bottom: 0.0,
            left: 0.0,
        });

        mouse_area(wrapped)
            .on_press(Message::SelectJob(job_id))
            .into()
    }

    fn view_bottom_bar(&self, scheme: M3Scheme) -> Element<'_, Message> {
        let is_running = self.active_job_id.is_some();
        let has_runnable = self
            .jobs
            .iter()
            .any(|j| matches!(j.state, JobState::Pending | JobState::Stopped));

        let path_display = truncate_chars(&self.settings.save_directory.to_string_lossy(), 50);
        let folder_link = m3_text_button(
            row![
                icons::icon(icons::FOLDER_OPEN, 18.0, scheme.on_surface_variant),
                text(format!("儲存位置：{path_display}"))
                    .size(14)
                    .color(scheme.on_surface_variant),
            ]
            .spacing(7)
            .align_y(Alignment::Center),
            scheme,
            scheme.on_surface_variant,
        )
        .padding(Padding::from([7, 12]))
        .on_press(Message::OpenSaveFolder);

        let primary_action: Element<'_, Message> = if is_running {
            m3_danger_tonal_button(
                row![
                    icons::icon(icons::STOP, 19.0, scheme.on_error_container),
                    text("停止下載").font(FONT_MEDIUM).size(15),
                ]
                .spacing(6)
                .align_y(Alignment::Center),
                scheme,
            )
            .padding(Padding::from([10, 22]))
            .on_press(Message::ToggleStartStop)
            .into()
        } else if has_runnable && matches!(self.bootstrap, BootstrapStatus::Ready) {
            m3_filled_button(
                row![
                    icons::icon(icons::PLAY, 19.0, scheme.on_primary),
                    text("開始下載").font(FONT_MEDIUM).size(15),
                ]
                .spacing(6)
                .align_y(Alignment::Center),
                scheme,
            )
            .padding(Padding::from([10, 22]))
            .on_press(Message::ToggleStartStop)
            .into()
        } else {
            m3_tonal_button(
                row![
                    icons::icon(
                        icons::PLAY,
                        19.0,
                        M3Scheme::with_alpha(scheme.on_surface, 0.38),
                    ),
                    text("開始下載").font(FONT_MEDIUM).size(15),
                ]
                .spacing(6)
                .align_y(Alignment::Center),
                scheme,
            )
            .padding(Padding::from([10, 22]))
            .into()
        };

        let mut left = Row::new()
            .spacing(12)
            .align_y(Alignment::Center)
            .push(folder_link);

        if !self.footer_status.is_empty() {
            left = left.push(
                text(&self.footer_status)
                    .font(FONT_MEDIUM)
                    .size(13.5)
                    .color(scheme.primary),
            );
        }

        container(
            row![left, Space::new().width(Length::Fill), primary_action]
                .align_y(Alignment::Center)
                .width(Length::Fill),
        )
        .padding(Padding::from([12, 22]))
        .width(Length::Fill)
        .style(move |_| container::Style {
            background: Some(Background::Color(scheme.surface_container_low)),
            ..Default::default()
        })
        .into()
    }

    // ── Modal Sheets（設定 / 執行記錄）───────────────────────────────────────

    fn view_sheet_overlay(&self, scheme: M3Scheme) -> Element<'_, Message> {
        let t = emphasized_decelerate(self.sheet_anim.value);
        let scrim_color = M3Scheme::with_alpha(scheme.scrim, scheme.scrim.a * t);
        let offset_y = (1.0 - t) * 20.0;

        let sheet_card: Element<'_, Message> = match self.rendered_sheet {
            ActiveSheet::Settings => self.view_settings_sheet(scheme),
            ActiveSheet::Logs => self.view_logs_sheet(scheme),
            ActiveSheet::None => Space::new().into(),
        };

        let backdrop = mouse_area(
            container(Space::new().width(Length::Fill).height(Length::Fill)).style(move |_| {
                container::Style {
                    background: Some(Background::Color(scrim_color)),
                    ..Default::default()
                }
            }),
        )
        .on_press(Message::CloseSheet);

        let positioned = container(
            column![
                Space::new().height(Length::Fixed(offset_y)),
                mouse_area(sheet_card),
            ]
            .align_x(Alignment::Center),
        )
        .width(Length::Fill)
        .height(Length::Fill)
        .center_x(Length::Fill)
        .center_y(Length::Fill)
        .padding(24);

        stack![backdrop, positioned]
            .width(Length::Fill)
            .height(Length::Fill)
            .into()
    }

    fn view_settings_sheet(&self, scheme: M3Scheme) -> Element<'_, Message> {
        let header = row![
            text("設定")
                .font(FONT_MEDIUM)
                .size(20)
                .color(scheme.on_surface),
            Space::new().width(Length::Fill),
            m3_icon_button(icons::CLOSE, scheme, scheme.on_surface_variant, 22.0, 36.0)
                .on_press(Message::CloseSheet),
        ]
        .align_y(Alignment::Center);

        // 主題 Segmented Button
        let theme_row = column![
            text("外觀主題")
                .font(FONT_MEDIUM)
                .size(14.5)
                .color(scheme.on_surface_variant),
            m3_segmented_button(
                &[
                    (
                        "跟隨系統",
                        self.settings.theme == ThemePreference::System,
                        Message::SetTheme(ThemePreference::System),
                    ),
                    (
                        "淺色",
                        self.settings.theme == ThemePreference::Light,
                        Message::SetTheme(ThemePreference::Light),
                    ),
                    (
                        "深色",
                        self.settings.theme == ThemePreference::Dark,
                        Message::SetTheme(ThemePreference::Dark),
                    ),
                ],
                scheme,
            ),
        ]
        .spacing(8);

        // 瀏覽器 Cookies Chips
        let mut cookie_chips = Row::new().spacing(8).align_y(Alignment::Center);
        for &src in QualityPresets::COOKIE_SOURCES {
            let is_sel = self.settings.cookies_source.eq_ignore_ascii_case(src);
            cookie_chips = cookie_chips.push(m3_filter_chip(
                src,
                is_sel,
                true,
                scheme,
                Message::SetCookiesSource(src.to_string()),
            ));
        }

        let cookies_section = column![
            text("瀏覽器 Cookies（Bilibili 1080p+／防 412 或 YouTube 會員／年齡限制用）")
                .font(FONT_MEDIUM)
                .size(14.5)
                .color(scheme.on_surface_variant),
            cookie_chips,
            text("提示：讀取失敗時請先完全關閉該瀏覽器再重試")
                .size(13)
                .color(scheme.on_surface_variant),
        ]
        .spacing(8);

        // 兩個 M3 動畫開關列
        let subs_row = row![
            column![
                text("MP4 嵌入字幕")
                    .font(FONT_MEDIUM)
                    .size(15.5)
                    .color(scheme.on_surface),
                text("自動下載並嵌入繁簡中／英文字幕（自動略過 B 站 XML 彈幕，僅限 MP4）")
                    .size(13.5)
                    .color(scheme.on_surface_variant),
            ]
            .spacing(3)
            .width(Length::Fill),
            M3AnimatedSwitch {
                progress: self.subs_switch_anim.value,
                scheme,
                on_toggle: Message::ToggleEmbedSubtitles,
            }
            .view(),
        ]
        .spacing(14)
        .align_y(Alignment::Center);

        let auto_update_row = row![
            column![
                text("啟動時自動更新 yt-dlp")
                    .font(FONT_MEDIUM)
                    .size(15.5)
                    .color(scheme.on_surface),
                text("每 2 天於背景檢查並更新下載核心，確保相容 YouTube 與 Bilibili 最新變更")
                    .size(13.5)
                    .color(scheme.on_surface_variant),
            ]
            .spacing(3)
            .width(Length::Fill),
            M3AnimatedSwitch {
                progress: self.auto_update_switch_anim.value,
                scheme,
                on_toggle: Message::ToggleAutoUpdate,
            }
            .view(),
        ]
        .spacing(14)
        .align_y(Alignment::Center);

        // 手動更新 yt-dlp
        let update_btn: Element<'_, Message> = if self.is_updating_tool {
            m3_tonal_button(
                row![
                    M3CircularSpinner {
                        phase_secs: self.phase_secs,
                        color: scheme.on_secondary_container,
                        size: 16.0,
                    }
                    .view(),
                    text("更新中…").font(FONT_MEDIUM).size(14),
                ]
                .spacing(7)
                .align_y(Alignment::Center),
                scheme,
            )
            .into()
        } else {
            m3_tonal_button(
                row![
                    icons::icon(icons::REFRESH, 17.0, scheme.on_secondary_container),
                    text("立即更新").font(FONT_MEDIUM).size(14),
                ]
                .spacing(7)
                .align_y(Alignment::Center),
                scheme,
            )
            .on_press(Message::TriggerManualUpdate)
            .into()
        };

        let maintenance_row = row![
            column![
                text("核心元件維護")
                    .font(FONT_MEDIUM)
                    .size(15.5)
                    .color(scheme.on_surface),
                text("手動執行 yt-dlp -U 檢查並安裝最新下載引擎")
                    .size(13.5)
                    .color(scheme.on_surface_variant),
            ]
            .spacing(3)
            .width(Length::Fill),
            update_btn,
        ]
        .spacing(14)
        .align_y(Alignment::Center);

        let footer = row![
            text(format!("影音下載器 v{APP_VERSION}"))
                .size(13)
                .color(scheme.on_surface_variant),
            Space::new().width(Length::Fill),
            text("Rust · Material Design 3 · Noto Sans TC")
                .size(13)
                .color(scheme.on_surface_variant),
        ];

        container(
            column![
                header,
                self.view_divider(scheme),
                theme_row,
                cookies_section,
                self.view_divider(scheme),
                subs_row,
                auto_update_row,
                self.view_divider(scheme),
                maintenance_row,
                self.view_divider(scheme),
                footer,
            ]
            .spacing(15),
        )
        .padding(24)
        .width(Length::Fixed(560.0))
        .style(move |_| m3_sheet_style(scheme))
        .into()
    }

    fn view_logs_sheet(&self, scheme: M3Scheme) -> Element<'_, Message> {
        let line_count = self.log.line_count();
        let header = row![
            text("執行記錄")
                .font(FONT_MEDIUM)
                .size(20)
                .color(scheme.on_surface),
            m3_badge(
                format!("{line_count} 行"),
                scheme.surface_container_highest,
                scheme.on_surface_variant,
            ),
            Space::new().width(Length::Fill),
            m3_outlined_button(
                row![
                    icons::icon(icons::COPY, 16.0, scheme.primary),
                    text("複製全部").font(FONT_MEDIUM).size(14),
                ]
                .spacing(6)
                .align_y(Alignment::Center),
                scheme,
            )
            .padding(Padding::from([7, 14]))
            .on_press(Message::CopyAllLogs),
            m3_text_button(
                text("清除").font(FONT_MEDIUM).size(14),
                scheme,
                scheme.on_surface_variant,
            )
            .padding(Padding::from([7, 12]))
            .on_press(Message::ClearLogs),
            m3_icon_button(icons::CLOSE, scheme, scheme.on_surface_variant, 22.0, 36.0)
                .on_press(Message::CloseSheet),
        ]
        .spacing(8)
        .align_y(Alignment::Center);

        let log_snapshot = self.log.snapshot();
        let display_text = if log_snapshot.is_empty() {
            "目前尚無執行記錄。".to_string()
        } else {
            log_snapshot
        };

        let log_area = container(
            scrollable(
                container(
                    text(display_text)
                        .font(FONT_REGULAR)
                        .size(13.5)
                        .color(scheme.on_surface),
                )
                .padding(14)
                .width(Length::Fill),
            )
            .height(Length::Fill)
            .width(Length::Fill)
            .style(move |_theme, status| m3_scrollable_style(scheme, status)),
        )
        .height(Length::Fixed(410.0))
        .width(Length::Fill)
        .style(move |_| container::Style {
            background: Some(Background::Color(scheme.surface_container_lowest)),
            border: Border {
                radius: 12.0.into(),
                width: 1.0,
                color: M3Scheme::with_alpha(scheme.outline_variant, 0.6),
            },
            ..Default::default()
        });

        container(column![header, log_area].spacing(16))
            .padding(24)
            .width(Length::Fixed(760.0))
            .style(move |_| m3_sheet_style(scheme))
            .into()
    }

    // ── 首次下載核心元件 / 權限檢查覆蓋層 ────────────────────────────────────

    fn view_bootstrap_overlay(&self, scheme: M3Scheme) -> Element<'_, Message> {
        let dialog: Element<'_, Message> = match &self.bootstrap {
            BootstrapStatus::WriteError(msg) => container(
                column![
                    text("無法寫入程式資料夾")
                        .font(FONT_MEDIUM)
                        .size(20)
                        .color(scheme.error),
                    text(msg).size(14.5).color(scheme.on_surface),
                ]
                .spacing(12),
            )
            .padding(24)
            .width(Length::Fixed(500.0))
            .style(move |_| m3_sheet_style(scheme))
            .into(),

            BootstrapStatus::Running {
                title,
                detail,
                indeterminate,
                ..
            } => {
                let pct_text = if *indeterminate {
                    String::new()
                } else {
                    format!(
                        "{:.0}%",
                        (self.bootstrap_progress_anim.value * 100.0).clamp(0.0, 100.0)
                    )
                };
                container(
                    column![
                        row![
                            M3CircularSpinner {
                                phase_secs: self.phase_secs,
                                color: scheme.primary,
                                size: 22.0,
                            }
                            .view(),
                            text(title)
                                .font(FONT_MEDIUM)
                                .size(19)
                                .color(scheme.on_surface),
                            Space::new().width(Length::Fill),
                            text(pct_text)
                                .font(FONT_MEDIUM)
                                .size(14.5)
                                .color(scheme.primary),
                        ]
                        .spacing(10)
                        .align_y(Alignment::Center),
                        text("首次啟動會自動從官方 GitHub 下載 yt-dlp、ffmpeg、ffprobe 與 deno 並驗證 SHA-256 雜湊。")
                            .size(14)
                            .color(scheme.on_surface_variant),
                        M3LinearProgress {
                            progress: self.bootstrap_progress_anim.value,
                            indeterminate: *indeterminate,
                            phase_secs: self.phase_secs,
                            active_color: scheme.primary,
                            track_color: scheme.surface_container_highest,
                            show_stop_dot: !*indeterminate,
                        }
                        .view(),
                        text(detail).size(14).color(scheme.on_surface_variant),
                    ]
                    .spacing(14),
                )
                .padding(24)
                .width(Length::Fixed(500.0))
                .style(move |_| m3_sheet_style(scheme))
                .into()
            }

            BootstrapStatus::Failed(err) => container(
                column![
                    text("核心元件準備失敗")
                        .font(FONT_MEDIUM)
                        .size(20)
                        .color(scheme.error),
                    text(err).size(14.5).color(scheme.on_surface),
                    row![
                        Space::new().width(Length::Fill),
                        m3_outlined_button(text("查看記錄").font(FONT_MEDIUM).size(14.5), scheme)
                            .on_press(Message::OpenSheet(ActiveSheet::Logs)),
                        m3_filled_button(text("重試下載").font(FONT_MEDIUM).size(14.5), scheme)
                            .on_press(Message::RetryBootstrap),
                    ]
                    .spacing(10),
                ]
                .spacing(14),
            )
            .padding(24)
            .width(Length::Fixed(500.0))
            .style(move |_| m3_sheet_style(scheme))
            .into(),

            BootstrapStatus::Ready => Space::new().into(),
        };

        container(dialog)
            .width(Length::Fill)
            .height(Length::Fill)
            .center_x(Length::Fill)
            .center_y(Length::Fill)
            .style(move |_| container::Style {
                background: Some(Background::Color(scheme.scrim)),
                ..Default::default()
            })
            .into()
    }

    fn view_divider(&self, scheme: M3Scheme) -> Element<'_, Message> {
        container(Space::new().width(Length::Fill).height(Length::Fixed(1.0)))
            .width(Length::Fill)
            .style(move |_| container::Style {
                background: Some(Background::Color(M3Scheme::with_alpha(
                    scheme.outline_variant,
                    0.55,
                ))),
                ..Default::default()
            })
            .into()
    }
}

fn truncate_chars(s: &str, max_chars: usize) -> String {
    let mut iter = s.chars();
    let collected: String = iter.by_ref().take(max_chars).collect();
    if iter.next().is_some() {
        format!("{collected}…")
    } else {
        collected
    }
}
