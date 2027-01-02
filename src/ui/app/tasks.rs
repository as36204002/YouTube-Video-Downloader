use iced::Task;
use iced::futures::SinkExt;
use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;

use crate::core::APP_VERSION;
use crate::core::app_updater::{self, AppUpdateInfo};
use crate::core::bootstrapper::ToolBootstrapper;
use crate::core::job::JobState;
use crate::core::output_parser::format_friendly_error;
use crate::core::settings::utc_now_dotnet_ticks;
use crate::core::updater::{self, ToolUpdateResult};

use super::{
    AUTO_UPDATE_INTERVAL_TICKS, ActiveSheet, App, BootstrapStatus, BootstrapStreamEvent, Message,
};

impl App {
    pub(super) fn start_bootstrap(&mut self) -> Task<Message> {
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

    pub(super) fn handle_bootstrap_event(&mut self, ev: BootstrapStreamEvent) -> Task<Message> {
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
                if self.active_sheet == ActiveSheet::Logs {
                    self.sync_log_cache();
                }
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

    pub(super) fn maybe_start_startup_auto_update(&mut self) -> Option<Task<Message>> {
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
        Some(self.start_tool_update(false, false))
    }

    pub(super) fn start_tool_update(&mut self, manual: bool, from_self_heal: bool) -> Task<Message> {
        if let Some(old) = self.update_cancel.take() {
            old.cancel();
        }
        let cancel = CancellationToken::new();
        self.update_cancel = Some(cancel.clone());
        self.is_updating_tool = true;
        self.footer_status = "正在檢查並更新 yt-dlp…".to_string();
        self.log.append("開始執行 yt-dlp -U 自我更新…");

        if from_self_heal {
            for &job_id in &self.pending_self_heal_jobs {
                if let Some(job) = self.jobs.iter_mut().find(|j| j.id == job_id) {
                    job.status_text = "偵測到元件過舊，正在自動更新 yt-dlp…".to_string();
                }
            }
        }
        self.sync_taskbar_progress();

        let paths = self.paths.clone();
        Task::perform(
            async move { updater::update_yt_dlp(&paths, cancel).await },
            move |result| Message::ToolUpdateFinished {
                manual,
                from_self_heal,
                result,
            },
        )
    }

    pub(super) fn handle_tool_update_finished(
        &mut self,
        manual: bool,
        from_self_heal: bool,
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

        if from_self_heal {
            let succeeded = matches!(&result, Ok(r) if r.succeeded);
            let heal_ids = std::mem::take(&mut self.pending_self_heal_jobs);
            for job_id in heal_ids {
                if let Some(job) = self.jobs.iter_mut().find(|j| j.id == job_id)
                    && !job.removed
                    && !job.stop_requested
                {
                    if succeeded {
                        job.state = JobState::Pending;
                        job.status_text = "元件已更新，準備重試…".to_string();
                    } else {
                        job.state = JobState::Failed;
                        job.status_text = format_friendly_error(job.last_error.as_deref())
                            .unwrap_or_else(|| "下載失敗（自動更新核心失敗）".to_string());
                    }
                }
            }
            self.persist_queue();
        }

        if self.active_sheet == ActiveSheet::Logs {
            self.sync_log_cache();
        }
        self.sync_taskbar_progress();
        self.pump_queue()
    }

    pub(super) fn start_app_update_check(&mut self, manual: bool) -> Task<Message> {
        if self.is_checking_app_update {
            return Task::none();
        }
        self.is_checking_app_update = true;
        Task::perform(
            async move { app_updater::check_latest_release(APP_VERSION).await },
            move |result| Message::AppUpdateChecked { manual, result },
        )
    }

    pub(super) fn handle_app_update_checked(
        &mut self,
        manual: bool,
        result: Result<Option<AppUpdateInfo>, String>,
    ) {
        self.is_checking_app_update = false;
        match result {
            Ok(Some(info)) => {
                self.log
                    .append(&format!("[版本檢查] 發現新版應用程式：{}", info.latest_tag));
                if manual {
                    self.show_snackbar(format!("發現新版本 {}，可於右上角或設定中下載", info.latest_tag));
                }
                self.available_app_update = Some(info);
            }
            Ok(None) => {
                self.available_app_update = None;
                if manual {
                    self.show_snackbar(format!("目前版本 v{APP_VERSION} 已是最新"));
                }
            }
            Err(err) => {
                self.log.append(&format!("[版本檢查] {err}"));
                if manual {
                    self.show_snackbar("檢查新版本失敗，請稍後再試");
                }
            }
        }
    }

    pub(super) fn pick_cookies_file(&self) -> Task<Message> {
        let current = std::path::PathBuf::from(&self.settings.cookies_file_path);
        Task::perform(
            async move {
                let mut dialog = rfd::AsyncFileDialog::new()
                    .set_title("選擇 cookies.txt 檔案")
                    .add_filter("Cookies 文字檔", &["txt"]);
                if let Some(parent) = current.parent()
                    && parent.is_dir()
                {
                    dialog = dialog.set_directory(parent);
                }
                dialog.pick_file().await.map(|h| h.path().to_path_buf())
            },
            Message::CookiesFilePicked,
        )
    }
}
