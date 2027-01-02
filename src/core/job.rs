use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

use crate::core::settings::MediaFormat;
use crate::core::url_extractor::{VideoPlatform, detect_platform};

static NEXT_JOB_ID: AtomicU64 = AtomicU64::new(1);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JobState {
    Pending,
    Downloading,
    Completed,
    Failed,
    Stopped,
    UpdatingTool,
}

#[derive(Debug, Clone)]
pub struct DownloadJob {
    pub id: u64,
    pub url: String,
    pub output_directory: PathBuf,
    pub format: MediaFormat,
    pub quality_label: String,
    pub max_video_height: u32,
    pub audio_bitrate: String,
    pub compat_mode: bool,
    pub download_playlist: bool,
    pub embed_subtitles: bool,
    pub include_auto_subtitles: bool,
    pub keep_external_subtitles: bool,
    pub cookies_source: String,
    pub cookies_file_path: String,
    pub proxy: String,
    pub rate_limit: String,
    pub clip_section: Option<String>,

    pub title: Option<String>,
    pub final_path: Option<PathBuf>,
    pub last_error: Option<String>,

    pub state: JobState,
    pub progress: f32,
    /// 平滑動畫用的目前畫面進度（向 `progress` 阻尼追趕）
    pub displayed_progress: f32,
    pub status_text: String,

    pub stop_requested: bool,
    pub removed: bool,
    pub self_heal_attempted: bool,
    pub run_id: u64,

    /// 加入時間，用來驅動任務卡片進場滑入與淡入動畫
    pub created_at: Instant,

    // 輸出解析內部階段狀態
    pub stage: u32,
    pub item_index: u32,
    pub item_total: u32,
    pub in_auxiliary_file: bool,
    pub has_printed_title: bool,
    pub has_printed_path: bool,
}

#[derive(Debug, Clone)]
pub struct JobConfig {
    pub url: String,
    pub output_directory: PathBuf,
    pub format: MediaFormat,
    pub quality_label: String,
    pub max_video_height: u32,
    pub audio_bitrate: String,
    pub compat_mode: bool,
    pub download_playlist: bool,
    pub embed_subtitles: bool,
    pub include_auto_subtitles: bool,
    pub keep_external_subtitles: bool,
    pub cookies_source: String,
    pub cookies_file_path: String,
    pub proxy: String,
    pub rate_limit: String,
    pub clip_section: Option<String>,
}

impl DownloadJob {
    pub fn new(cfg: JobConfig) -> Self {
        let is_mp4 = cfg.format == MediaFormat::Mp4;
        Self {
            id: NEXT_JOB_ID.fetch_add(1, Ordering::Relaxed),
            url: cfg.url,
            output_directory: cfg.output_directory,
            format: cfg.format,
            quality_label: cfg.quality_label,
            max_video_height: cfg.max_video_height,
            audio_bitrate: cfg.audio_bitrate,
            compat_mode: cfg.compat_mode && is_mp4,
            download_playlist: cfg.download_playlist,
            embed_subtitles: cfg.embed_subtitles && is_mp4,
            include_auto_subtitles: cfg.include_auto_subtitles && is_mp4,
            keep_external_subtitles: cfg.keep_external_subtitles && is_mp4,
            cookies_source: cfg.cookies_source,
            cookies_file_path: cfg.cookies_file_path,
            proxy: cfg.proxy,
            rate_limit: cfg.rate_limit,
            clip_section: cfg.clip_section,
            title: None,
            final_path: None,
            last_error: None,
            state: JobState::Pending,
            progress: 0.0,
            displayed_progress: 0.0,
            status_text: String::new(),
            stop_requested: false,
            removed: false,
            self_heal_attempted: false,
            run_id: 0,
            created_at: Instant::now(),
            stage: 0,
            item_index: 1,
            item_total: 1,
            in_auxiliary_file: false,
            has_printed_title: false,
            has_printed_path: false,
        }
    }

    pub fn is_mp3(&self) -> bool {
        self.format == MediaFormat::Mp3
    }

    pub fn platform(&self) -> VideoPlatform {
        detect_platform(&self.url)
    }

    pub fn display_title(&self) -> &str {
        self.title
            .as_deref()
            .filter(|t| !t.is_empty())
            .unwrap_or(&self.url)
    }

    pub fn effective_max_video_height(&self) -> u32 {
        if self.compat_mode {
            if self.max_video_height > 0 {
                self.max_video_height.min(1080)
            } else {
                1080
            }
        } else {
            self.max_video_height
        }
    }

    pub fn format_badge(&self) -> String {
        if self.is_mp3() {
            format!("MP3 · {}", self.quality_label)
        } else if self.compat_mode {
            format!("MP4 · {}p 相容", self.effective_max_video_height())
        } else {
            format!("MP4 · {}", self.quality_label)
        }
    }

    pub fn clip_badge(&self) -> Option<String> {
        self.clip_section
            .as_deref()
            .map(|s| s.strip_prefix('*').unwrap_or(s).to_string())
            .filter(|s| !s.is_empty())
    }

    pub fn is_active(&self) -> bool {
        matches!(self.state, JobState::Downloading | JobState::UpdatingTool)
    }

    pub fn is_duplicate_candidate(&self) -> bool {
        matches!(
            self.state,
            JobState::Pending | JobState::Downloading | JobState::UpdatingTool | JobState::Stopped
        )
    }

    pub fn is_indeterminate(&self) -> bool {
        match self.state {
            JobState::UpdatingTool => true,
            JobState::Downloading => {
                self.progress <= 0.001
                    || self.status_text.contains("解析中")
                    || self.status_text.contains("合併影音")
                    || self.status_text.contains("轉換 MP3")
                    || self.status_text.contains("寫入封面")
            }
            _ => false,
        }
    }

    pub fn can_retry(&self) -> bool {
        matches!(
            self.state,
            JobState::Failed | JobState::Stopped | JobState::Completed
        )
    }

    pub fn reset_for_run(&mut self) {
        self.run_id += 1;
        self.state = JobState::Downloading;
        self.progress = 0.0;
        self.displayed_progress = 0.0;
        self.status_text = "解析中…".to_string();
        self.last_error = None;
        self.stop_requested = false;
        self.stage = 0;
        self.item_index = 1;
        self.item_total = 1;
        self.in_auxiliary_file = false;
        self.has_printed_title = false;
        self.has_printed_path = false;
    }

    pub fn reset_for_retry(&mut self) {
        self.state = JobState::Pending;
        self.progress = 0.0;
        self.displayed_progress = 0.0;
        self.status_text.clear();
        self.last_error = None;
        self.stop_requested = false;
        self.self_heal_attempted = false;
    }
}

#[derive(Debug)]
pub struct EnqueueBatchResult {
    pub added_jobs: Vec<DownloadJob>,
    pub duplicate_count: usize,
}

impl EnqueueBatchResult {
    pub fn added_count(&self) -> usize {
        self.added_jobs.len()
    }

    #[cfg(test)]
    pub fn has_any_valid_url(&self) -> bool {
        !self.added_jobs.is_empty() || self.duplicate_count > 0
    }

    pub fn should_start_queue(&self) -> bool {
        !self.added_jobs.is_empty()
    }
}

pub fn plan_enqueue<F>(
    existing_jobs: &[DownloadJob],
    urls: &[String],
    format: MediaFormat,
    mut factory: F,
) -> EnqueueBatchResult
where
    F: FnMut(String) -> DownloadJob,
{
    let mut active_urls: HashSet<String> = existing_jobs
        .iter()
        .filter(|j| j.format == format && j.is_duplicate_candidate())
        .map(|j| j.url.clone())
        .collect();

    let mut added_jobs = Vec::new();
    let mut duplicate_count = 0usize;

    for url in urls {
        if !active_urls.insert(url.clone()) {
            duplicate_count += 1;
            continue;
        }
        added_jobs.push(factory(url.clone()));
    }

    EnqueueBatchResult {
        added_jobs,
        duplicate_count,
    }
}

pub fn format_summary(jobs: &[DownloadJob]) -> String {
    if jobs.is_empty() {
        return "佇列是空的".to_string();
    }

    let done = jobs.iter().filter(|j| j.state == JobState::Completed).count();
    let failed = jobs.iter().filter(|j| j.state == JobState::Failed).count();

    if failed > 0 {
        format!("共 {} 項 · 完成 {} · 失敗 {}", jobs.len(), done, failed)
    } else {
        format!("共 {} 項 · 完成 {}", jobs.len(), done)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::settings::QualityPresets;

    fn sample_job(url: &str, format: MediaFormat, state: JobState) -> DownloadJob {
        let mut job = DownloadJob::new(JobConfig {
            url: url.to_string(),
            output_directory: PathBuf::from(r"D:\Downloads"),
            format,
            quality_label: if format == MediaFormat::Mp4 {
                "1080p".to_string()
            } else {
                "320K".to_string()
            },
            max_video_height: if format == MediaFormat::Mp4 { 1080 } else { 0 },
            audio_bitrate: if format == MediaFormat::Mp3 {
                "320K".to_string()
            } else {
                "0".to_string()
            },
            compat_mode: false,
            download_playlist: false,
            embed_subtitles: false,
            include_auto_subtitles: false,
            keep_external_subtitles: false,
            cookies_source: QualityPresets::COOKIES_NONE.to_string(),
            cookies_file_path: String::new(),
            proxy: String::new(),
            rate_limit: QualityPresets::RATE_LIMIT_NONE.to_string(),
            clip_section: None,
        });
        job.state = state;
        job
    }

    #[test]
    fn plan_enqueue_pure_duplicates_does_not_start_queue() {
        let existing = vec![
            sample_job("https://youtu.be/aaa11111", MediaFormat::Mp4, JobState::Stopped),
            sample_job("https://youtu.be/bbb22222", MediaFormat::Mp4, JobState::Pending),
        ];
        let urls = vec![
            "https://youtu.be/aaa11111".to_string(),
            "https://youtu.be/bbb22222".to_string(),
        ];

        let batch = plan_enqueue(&existing, &urls, MediaFormat::Mp4, |u| {
            sample_job(&u, MediaFormat::Mp4, JobState::Pending)
        });

        assert_eq!(0, batch.added_count());
        assert_eq!(2, batch.duplicate_count);
        assert!(batch.has_any_valid_url());
        assert!(!batch.should_start_queue());
    }

    #[test]
    fn plan_enqueue_allows_completed_failed_and_other_format() {
        let existing = vec![
            sample_job("https://youtu.be/dup", MediaFormat::Mp4, JobState::Downloading),
            sample_job("https://youtu.be/done", MediaFormat::Mp4, JobState::Completed),
            sample_job("https://youtu.be/fail", MediaFormat::Mp4, JobState::Failed),
            sample_job("https://youtu.be/audio", MediaFormat::Mp3, JobState::Pending),
        ];
        let urls: Vec<String> = [
            "https://youtu.be/dup",
            "https://youtu.be/done",
            "https://youtu.be/fail",
            "https://youtu.be/audio",
            "https://youtu.be/new",
            "https://youtu.be/new",
        ]
        .into_iter()
        .map(String::from)
        .collect();

        let batch = plan_enqueue(&existing, &urls, MediaFormat::Mp4, |u| {
            sample_job(&u, MediaFormat::Mp4, JobState::Pending)
        });

        assert_eq!(4, batch.added_count());
        assert_eq!(2, batch.duplicate_count);
        assert!(batch.should_start_queue());
    }

    #[test]
    fn format_badge_and_effective_height_reflect_compat_mode() {
        let mut cfg = JobConfig {
            url: "https://youtu.be/x".to_string(),
            output_directory: PathBuf::from(r"D:\Downloads"),
            format: MediaFormat::Mp4,
            quality_label: "2160p".to_string(),
            max_video_height: 2160,
            audio_bitrate: "0".to_string(),
            compat_mode: true,
            download_playlist: false,
            embed_subtitles: false,
            include_auto_subtitles: true,
            keep_external_subtitles: true,
            cookies_source: QualityPresets::COOKIES_NONE.to_string(),
            cookies_file_path: String::new(),
            proxy: String::new(),
            rate_limit: QualityPresets::RATE_LIMIT_NONE.to_string(),
            clip_section: Some("*00:30-01:45".to_string()),
        };
        let job = DownloadJob::new(cfg.clone());
        assert_eq!(1080, job.effective_max_video_height());
        assert_eq!("MP4 · 1080p 相容", job.format_badge());
        assert_eq!(Some("00:30-01:45".to_string()), job.clip_badge());

        cfg.max_video_height = 720;
        cfg.quality_label = "720p".to_string();
        let job720 = DownloadJob::new(cfg.clone());
        assert_eq!(720, job720.effective_max_video_height());
        assert_eq!("MP4 · 720p 相容", job720.format_badge());

        cfg.format = MediaFormat::Mp3;
        cfg.quality_label = "320K".to_string();
        let mp3 = DownloadJob::new(cfg);
        assert!(!mp3.compat_mode);
        assert!(!mp3.include_auto_subtitles);
        assert!(!mp3.keep_external_subtitles);
        assert_eq!("MP3 · 320K", mp3.format_badge());
    }

    #[test]
    fn reset_for_run_increments_run_id() {
        let mut job = sample_job("https://youtu.be/1", MediaFormat::Mp4, JobState::Pending);
        assert_eq!(0, job.run_id);
        job.reset_for_run();
        assert_eq!(1, job.run_id);
        job.reset_for_retry();
        assert_eq!(1, job.run_id);
        job.reset_for_run();
        assert_eq!(2, job.run_id);
    }

    #[test]
    fn platform_detects_youtube_bilibili_and_other() {
        let yt = sample_job(
            "https://www.youtube.com/watch?v=dQw4w9WgXcQ",
            MediaFormat::Mp4,
            JobState::Pending,
        );
        let bili = sample_job(
            "https://www.bilibili.com/video/BV1GJ411x7h7",
            MediaFormat::Mp4,
            JobState::Pending,
        );
        let b23 = sample_job(
            "https://b23.tv/AbCdEfG",
            MediaFormat::Mp3,
            JobState::Pending,
        );
        let other = sample_job(
            "https://vimeo.com/123456",
            MediaFormat::Mp4,
            JobState::Pending,
        );

        assert_eq!(VideoPlatform::YouTube, yt.platform());
        assert_eq!(VideoPlatform::Bilibili, bili.platform());
        assert_eq!(VideoPlatform::Bilibili, b23.platform());
        assert_eq!(VideoPlatform::Other, other.platform());
    }
}
