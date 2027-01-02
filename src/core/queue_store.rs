use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::core::job::{DownloadJob, JobConfig, JobState};
use crate::core::output_parser::format_friendly_error;
use crate::core::settings::MediaFormat;
use crate::core::unique_temp_suffix;

#[derive(Debug, Clone, Serialize, Deserialize)]
struct PersistedJob {
    url: String,
    output_directory: PathBuf,
    format: MediaFormat,
    quality_label: String,
    max_video_height: u32,
    audio_bitrate: String,
    compat_mode: bool,
    download_playlist: bool,
    embed_subtitles: bool,
    #[serde(default)]
    include_auto_subtitles: bool,
    #[serde(default)]
    keep_external_subtitles: bool,
    cookies_source: String,
    #[serde(default)]
    cookies_file_path: String,
    #[serde(default)]
    proxy: String,
    #[serde(default)]
    rate_limit: String,
    #[serde(default)]
    clip_section: Option<String>,
    #[serde(default)]
    title: Option<String>,
    #[serde(default)]
    last_error: Option<String>,
    /// `"pending"` | `"stopped"` | `"failed"`
    state: String,
    #[serde(default)]
    was_active: bool,
}

/// 持久化未完成的下載佇列至 `queue.json`，重開程式後可接續下載或重試。
pub struct QueueStore;

impl QueueStore {
    pub fn save(queue_path: &Path, jobs: &[DownloadJob], mut on_error: impl FnMut(String)) {
        let entries: Vec<PersistedJob> = jobs
            .iter()
            .filter(|j| j.state != JobState::Completed && !j.removed)
            .map(|j| {
                let was_active = j.is_active();
                let state = match j.state {
                    JobState::Pending => "pending",
                    JobState::Failed => "failed",
                    JobState::Downloading | JobState::UpdatingTool | JobState::Stopped => "stopped",
                    JobState::Completed => unreachable!(),
                };
                PersistedJob {
                    url: j.url.clone(),
                    output_directory: j.output_directory.clone(),
                    format: j.format,
                    quality_label: j.quality_label.clone(),
                    max_video_height: j.max_video_height,
                    audio_bitrate: j.audio_bitrate.clone(),
                    compat_mode: j.compat_mode,
                    download_playlist: j.download_playlist,
                    embed_subtitles: j.embed_subtitles,
                    include_auto_subtitles: j.include_auto_subtitles,
                    keep_external_subtitles: j.keep_external_subtitles,
                    cookies_source: j.cookies_source.clone(),
                    cookies_file_path: j.cookies_file_path.clone(),
                    proxy: j.proxy.clone(),
                    rate_limit: j.rate_limit.clone(),
                    clip_section: j.clip_section.clone(),
                    title: j.title.clone(),
                    last_error: j.last_error.clone(),
                    state: state.to_string(),
                    was_active,
                }
            })
            .collect();

        if entries.is_empty() {
            if queue_path.exists() {
                let _ = fs::remove_file(queue_path);
            }
            return;
        }

        let json = match serde_json::to_string_pretty(&entries) {
            Ok(s) => s,
            Err(err) => {
                on_error(format!("序列化下載佇列失敗：{err}"));
                return;
            }
        };

        let temp_path = queue_path.with_extension(format!("json.{}.tmp", unique_temp_suffix()));
        if let Some(parent) = queue_path.parent()
            && let Err(err) = fs::create_dir_all(parent)
        {
            on_error(format!("建立佇列資料夾失敗：{err}"));
            return;
        }

        if let Err(err) = fs::write(&temp_path, json.as_bytes()) {
            on_error(format!("寫入下載佇列失敗：{err}"));
            let _ = fs::remove_file(&temp_path);
            return;
        }

        if let Err(rename_err) = fs::rename(&temp_path, queue_path) {
            if queue_path.exists() {
                let _ = fs::remove_file(queue_path);
                if let Err(err2) = fs::rename(&temp_path, queue_path) {
                    on_error(format!("寫入下載佇列失敗：{err2}（原錯誤：{rename_err}）"));
                    let _ = fs::remove_file(&temp_path);
                }
            } else {
                on_error(format!("寫入下載佇列失敗：{rename_err}"));
                let _ = fs::remove_file(&temp_path);
            }
        }
    }

    pub fn load(queue_path: &Path, mut on_error: impl FnMut(String)) -> Vec<DownloadJob> {
        if !queue_path.is_file() {
            return Vec::new();
        }

        let content = match fs::read_to_string(queue_path) {
            Ok(s) => s,
            Err(err) => {
                on_error(format!("讀取下載佇列失敗（略過還原）：{err}"));
                return Vec::new();
            }
        };

        let entries: Vec<PersistedJob> = match serde_json::from_str(&content) {
            Ok(list) => list,
            Err(err) => {
                on_error(format!("解析下載佇列失敗（略過還原）：{err}"));
                return Vec::new();
            }
        };

        entries
            .into_iter()
            .filter(|e| !e.url.trim().is_empty())
            .map(|e| {
                let mut job = DownloadJob::new(JobConfig {
                    url: e.url,
                    output_directory: e.output_directory,
                    format: e.format,
                    quality_label: e.quality_label,
                    max_video_height: e.max_video_height,
                    audio_bitrate: e.audio_bitrate,
                    compat_mode: e.compat_mode,
                    download_playlist: e.download_playlist,
                    embed_subtitles: e.embed_subtitles,
                    include_auto_subtitles: e.include_auto_subtitles,
                    keep_external_subtitles: e.keep_external_subtitles,
                    cookies_source: e.cookies_source,
                    cookies_file_path: e.cookies_file_path,
                    proxy: e.proxy,
                    rate_limit: e.rate_limit,
                    clip_section: e.clip_section,
                });
                job.title = e.title;
                job.last_error = e.last_error;
                match e.state.as_str() {
                    "failed" => {
                        job.state = JobState::Failed;
                        job.status_text = format_friendly_error(job.last_error.as_deref())
                            .unwrap_or_else(|| "下載失敗".to_string());
                    }
                    "stopped" => {
                        job.state = JobState::Stopped;
                        job.status_text = if e.was_active {
                            "上次中斷（可重試或繼續）".to_string()
                        } else {
                            "已停止".to_string()
                        };
                    }
                    _ => {
                        job.state = JobState::Pending;
                    }
                }
                job
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::settings::QualityPresets;

    fn make_job(url: &str, state: JobState) -> DownloadJob {
        let mut job = DownloadJob::new(JobConfig {
            url: url.to_string(),
            output_directory: PathBuf::from(r"D:\Downloads"),
            format: MediaFormat::Mp4,
            quality_label: "1080p".to_string(),
            max_video_height: 1080,
            audio_bitrate: "0".to_string(),
            compat_mode: false,
            download_playlist: true,
            embed_subtitles: true,
            include_auto_subtitles: true,
            keep_external_subtitles: false,
            cookies_source: QualityPresets::COOKIES_FILE.to_string(),
            cookies_file_path: r"D:\cookies.txt".to_string(),
            proxy: "http://127.0.0.1:7890".to_string(),
            rate_limit: "10M".to_string(),
            clip_section: Some("*00:10-01:20".to_string()),
        });
        job.state = state;
        job.title = Some(format!("title-{url}"));
        job
    }

    #[test]
    fn round_trips_unfinished_jobs_and_converts_active_to_stopped() {
        let tmp = std::env::temp_dir().join(format!("ytd_q_{}", unique_temp_suffix()));
        fs::create_dir_all(&tmp).unwrap();
        let path = tmp.join("queue.json");

        let mut failed = make_job("https://youtu.be/fail", JobState::Failed);
        failed.last_error = Some("HTTP Error 403: Forbidden".to_string());

        let jobs = vec![
            make_job("https://youtu.be/done", JobState::Completed),
            make_job("https://youtu.be/pending", JobState::Pending),
            make_job("https://youtu.be/active", JobState::Downloading),
            failed,
        ];

        QueueStore::save(&path, &jobs, |e| panic!("save failed: {e}"));
        let loaded = QueueStore::load(&path, |e| panic!("load failed: {e}"));

        assert_eq!(3, loaded.len());
        assert_eq!("https://youtu.be/pending", loaded[0].url);
        assert_eq!(JobState::Pending, loaded[0].state);
        assert_eq!(Some("*00:10-01:20".to_string()), loaded[0].clip_section);

        assert_eq!("https://youtu.be/active", loaded[1].url);
        assert_eq!(JobState::Stopped, loaded[1].state);
        assert_eq!("上次中斷（可重試或繼續）", loaded[1].status_text);

        assert_eq!("https://youtu.be/fail", loaded[2].url);
        assert_eq!(JobState::Failed, loaded[2].state);
        assert_eq!("被拒絕 (403)，請更新 yt-dlp", loaded[2].status_text);

        // 僅剩已完成任務時應自動清除 queue.json
        QueueStore::save(
            &path,
            &[make_job("https://youtu.be/done", JobState::Completed)],
            |e| panic!("save failed: {e}"),
        );
        assert!(!path.exists());

        let _ = fs::remove_dir_all(&tmp);
    }

    #[test]
    fn handles_corrupted_json_gracefully() {
        let tmp = std::env::temp_dir().join(format!("ytd_q_bad_{}", unique_temp_suffix()));
        fs::create_dir_all(&tmp).unwrap();
        let path = tmp.join("queue.json");
        fs::write(&path, "{not valid json").unwrap();

        let mut warned = false;
        let loaded = QueueStore::load(&path, |_| warned = true);
        assert!(loaded.is_empty());
        assert!(warned);

        let _ = fs::remove_dir_all(&tmp);
    }
}
