use std::fs;
use std::time::Instant;

use iced::futures::SinkExt;
use iced::{Event, Task, keyboard, window};
use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;

use crate::core::command_builder::{
    build_arguments, format_command_for_log, normalize_clip_section,
};
use crate::core::job::{DownloadJob, JobConfig, JobState, plan_enqueue};
use crate::core::output_parser::{format_friendly_error, needs_tool_update, parse_line};
use crate::core::process_runner;
use crate::core::settings::{MediaFormat, QualityPresets};
use crate::core::url_extractor::{VideoPlatform, extract_urls, is_supported_video_url};

use super::{
    ActiveSheet, App, BootstrapStatus, DownloadStreamEvent, Message, SNACKBAR_TIP_DURATION_SECS,
};

impl App {
    pub(super) fn handle_window_event(&mut self, event: Event) -> Task<Message> {
        match event {
            Event::Window(window::Event::CloseRequested) => {
                for (_, cancel) in std::mem::take(&mut self.active_jobs) {
                    cancel.cancel();
                }
                if let Some(cancel) = self.bootstrap_cancel.take() {
                    cancel.cancel();
                }
                if let Some(cancel) = self.update_cancel.take() {
                    cancel.cancel();
                }
                self.persist_settings();
                self.persist_queue();
                self.clear_taskbar_progress();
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

    pub(super) fn update_clipboard_hint(&mut self, maybe_text: Option<String>) {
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

    pub(super) fn enqueue_from_text(&mut self, raw: &str, from_input_box: bool) -> Task<Message> {
        let urls = extract_urls(raw);
        if urls.is_empty() {
            if from_input_box {
                self.input_shake_at = Some(Instant::now());
                self.show_snackbar("未偵測到有效的影片網址或 BV 號");
            }
            return Task::none();
        }

        // 若開啟片段裁切且輸入了無效時間格式，直接攔截提醒
        let clip_section = if self.clip_enabled {
            let start = self.clip_start_input.trim();
            let end = self.clip_end_input.trim();
            if start.is_empty() && end.is_empty() {
                None
            } else {
                match normalize_clip_section(start, end) {
                    Some(sec) => Some(sec),
                    None => {
                        self.input_shake_at = Some(Instant::now());
                        self.show_snackbar("時間區段格式無效，請使用如 00:30 或 01:20:00");
                        return Task::none();
                    }
                }
            }
        } else {
            None
        };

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
        let include_auto_subtitles = self.settings.include_auto_subtitles;
        let keep_external_subtitles = self.settings.keep_external_subtitles;
        let cookies_source = self.settings.cookies_source.clone();
        let cookies_file_path = self.settings.cookies_file_path.clone();
        let proxy = QualityPresets::sanitize_proxy(&self.settings.proxy);
        let rate_limit = QualityPresets::sanitize_rate_limit(&self.settings.rate_limit);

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
                include_auto_subtitles,
                keep_external_subtitles,
                cookies_source: cookies_source.clone(),
                cookies_file_path: cookies_file_path.clone(),
                proxy: proxy.clone(),
                rate_limit: rate_limit.clone(),
                clip_section: clip_section.clone(),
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
                "已加入 Bilibili 下載（1080p+ 高畫質或防 412 限流建議於設定開啟瀏覽器 Cookies 或匯入 cookies.txt）"
                    .to_string()
            } else {
                format!("已加入 {added} 項下載（Bilibili 1080p+ 高畫質建議於設定開啟 Cookies）")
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
            // 純重複貼上：維持暫停狀態不誤啟動
            self.show_snackbar(format!("此連結已在下載佇列中（略過 {dups} 項重複）"));
        }

        if added > 0 {
            self.persist_queue();
        }

        if should_start {
            self.queue_paused = false;
            return self.pump_queue();
        }
        Task::none()
    }

    pub(super) fn pump_queue(&mut self) -> Task<Message> {
        if self.queue_paused
            || self.is_updating_tool
            || !matches!(self.bootstrap, BootstrapStatus::Ready)
        {
            return Task::none();
        }

        // 若有任務觸發核心自我更新，先等其餘並行任務結束後再單獨執行 yt-dlp -U
        if !self.pending_self_heal_jobs.is_empty() {
            if self.active_jobs.is_empty() {
                return self.start_tool_update(false, true);
            }
            return Task::none();
        }

        let limit = QualityPresets::clamp_concurrency(self.settings.max_concurrent_downloads as isize)
            as usize;
        let mut spawned_tasks = Vec::new();
        let mut queue_dirty = false;

        while self.active_jobs.len() < limit {
            let Some(job_idx) = self.jobs.iter().position(|j| j.state == JobState::Pending) else {
                break;
            };

            let out_dir = self.jobs[job_idx].output_directory.clone();
            if let Err(err) = fs::create_dir_all(&out_dir) {
                let job = &mut self.jobs[job_idx];
                job.state = JobState::Failed;
                let msg = format!("無法建立或存取儲存資料夾：{err}");
                job.last_error = Some(msg.clone());
                job.status_text = msg.clone();
                self.log
                    .append(&format!("[儲存路徑錯誤] {} ({msg})", out_dir.display()));
                queue_dirty = true;
                continue;
            }

            let job = &mut self.jobs[job_idx];
            job.reset_for_run();
            let job_id = job.id;
            let run_id = job.run_id;
            let args = build_arguments(job, &self.paths.bin_dir);
            let cmd_preview = format_command_for_log("yt-dlp.exe", &args);
            self.log.append(&format!("\n{cmd_preview}"));

            let cancel = CancellationToken::new();
            self.active_jobs.insert(job_id, cancel.clone());
            queue_dirty = true;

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
                },
            );

            spawned_tasks.push(Task::stream(stream));
        }

        if queue_dirty {
            self.persist_queue();
        }
        self.sync_taskbar_progress();

        if spawned_tasks.is_empty() {
            Task::none()
        } else {
            Task::batch(spawned_tasks)
        }
    }

    pub(super) fn handle_download_event(&mut self, ev: DownloadStreamEvent) -> Task<Message> {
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
                self.sync_taskbar_progress();
                if self.active_sheet == ActiveSheet::Logs {
                    self.sync_log_cache();
                    if self.log_auto_scroll {
                        return iced::widget::operation::snap_to_end(self.logs_scroll_id.clone());
                    }
                }
                Task::none()
            }

            DownloadStreamEvent::Finished {
                job_id,
                run_id,
                result,
            } => {
                self.active_jobs.remove(&job_id);

                let mut queued_self_heal = false;
                if let Some(job) = self.jobs.iter_mut().find(|j| j.id == job_id) {
                    if job.run_id != run_id || job.removed {
                        self.sync_taskbar_progress();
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
                                    job.status_text = if self.active_jobs.is_empty() {
                                        "偵測到元件過舊，正在自動更新 yt-dlp…"
                                    } else {
                                        "等待其他下載結束後自動更新核心…"
                                    }
                                    .to_string();
                                    queued_self_heal = true;
                                } else {
                                    job.state = JobState::Failed;
                                    job.status_text =
                                        format_friendly_error(job.last_error.as_deref())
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

                if queued_self_heal && !self.pending_self_heal_jobs.contains(&job_id) {
                    self.pending_self_heal_jobs.push(job_id);
                }

                self.persist_queue();
                self.sync_taskbar_progress();
                if self.active_sheet == ActiveSheet::Logs {
                    self.sync_log_cache();
                }
                self.pump_queue()
            }
        }
    }

    pub(super) fn toggle_start_stop(&mut self) -> Task<Message> {
        if !self.active_jobs.is_empty() || !self.pending_self_heal_jobs.is_empty() {
            self.stop_all_active_downloads();
            self.show_snackbar("已停止下載");
            self.persist_queue();
            self.sync_taskbar_progress();
            Task::none()
        } else {
            self.queue_paused = false;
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

    pub(super) fn stop_all_active_downloads(&mut self) {
        self.queue_paused = true;
        let active_ids: Vec<u64> = self.active_jobs.keys().copied().collect();
        for (_, cancel) in std::mem::take(&mut self.active_jobs) {
            cancel.cancel();
        }
        let heal_ids = std::mem::take(&mut self.pending_self_heal_jobs);
        for job in &mut self.jobs {
            if active_ids.contains(&job.id) || heal_ids.contains(&job.id) {
                job.stop_requested = true;
                job.state = JobState::Stopped;
                job.status_text = "已停止".to_string();
            }
        }
    }

    pub(super) fn retry_job(&mut self, job_id: u64) -> Task<Message> {
        let cur_cookies = self.settings.cookies_source.clone();
        let cur_cookies_file = self.settings.cookies_file_path.clone();
        let cur_proxy = QualityPresets::sanitize_proxy(&self.settings.proxy);
        let cur_rate = QualityPresets::sanitize_rate_limit(&self.settings.rate_limit);

        if let Some(job) = self.jobs.iter_mut().find(|j| j.id == job_id)
            && job.can_retry()
        {
            // 重試時同步最新連線與 Cookies 設定，方便使用者修正設定後直接重試
            job.cookies_source = cur_cookies;
            job.cookies_file_path = cur_cookies_file;
            job.proxy = cur_proxy;
            job.rate_limit = cur_rate;
            job.reset_for_retry();
            self.queue_paused = false;
            self.persist_queue();
            return self.pump_queue();
        }
        Task::none()
    }

    pub(super) fn clear_completed(&mut self) -> Task<Message> {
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
            self.persist_queue();
            self.sync_taskbar_progress();
        }
        Task::none()
    }

    pub(super) fn remove_job(&mut self, job_id: u64) -> Task<Message> {
        let cancel = self.active_jobs.remove(&job_id);
        let was_active = cancel.is_some();
        if let Some(job) = self.jobs.iter_mut().find(|j| j.id == job_id) {
            job.removed = true;
            job.stop_requested = true;
        }
        if let Some(c) = cancel {
            c.cancel();
        }
        self.pending_self_heal_jobs.retain(|&id| id != job_id);
        self.jobs.retain(|j| j.id != job_id);
        if self.selected_job_id == Some(job_id) {
            self.selected_job_id = None;
        }
        self.persist_queue();
        self.sync_taskbar_progress();
        if (was_active || !self.pending_self_heal_jobs.is_empty()) && !self.queue_paused {
            return self.pump_queue();
        }
        Task::none()
    }
}
