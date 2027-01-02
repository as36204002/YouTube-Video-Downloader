use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use regex::Regex;

use crate::core::command_builder::{PATH_PRINT_PREFIX, TITLE_PRINT_PREFIX};
use crate::core::job::{DownloadJob, JobState};

const AUXILIARY_EXTENSIONS: &[&str] = &[
    "vtt",
    "srt",
    "ass",
    "ssa",
    "lrc",
    "ttml",
    "srv1",
    "srv2",
    "srv3",
    "json3",
    "sbv",
    "jpg",
    "jpeg",
    "webp",
    "png",
    "json",
    "xml",
    "description",
];

fn progress_regex() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(
            r"^\[download\]\s+(\d+(?:\.\d+)?)%(?:\s+of\s+~?\s*(\S+))?(?:\s+at\s+(\S+))?(?:\s+ETA\s+(\S+))?",
        )
        .expect("valid progress regex")
    })
}

fn playlist_item_regex() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r"Downloading (?:item|video) (\d+) of (\d+)").expect("valid playlist regex")
    })
}

fn destination_regex() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"^\[download\] Destination: (.+)$").expect("valid dest regex"))
}

fn merger_regex() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r#"^\[Merger\] Merging formats into "(.+)"$"#).expect("valid merger regex")
    })
}

fn extract_audio_regex() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r"^\[ExtractAudio\] Destination: (.+)$").expect("valid extract audio regex")
    })
}

fn already_downloaded_regex() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r"^\[download\] (.+) has already been downloaded").expect("valid already regex")
    })
}

fn trailing_video_id_regex() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r"\s*\[[\w\-]{6,}\](?:\.f\w+)?$").expect("valid trailing video id regex")
    })
}

/// 逐行解析 `yt-dlp` 輸出並更新 `DownloadJob` 狀態。
/// 回傳 `true` 表示視覺狀態有變化。
pub fn parse_line(job: &mut DownloadJob, line: &str) -> bool {
    if job.removed || job.stop_requested || job.state != JobState::Downloading || line.is_empty() {
        return false;
    }

    if let Some(rest) = line.strip_prefix(TITLE_PRINT_PREFIX) {
        if let Some(title) = unescape_json_string(rest)
            && !title.is_empty()
        {
            job.title = Some(title.replace(['\r', '\n'], " ").trim().to_string());
            job.has_printed_title = true;
            return true;
        }
        return false;
    }

    if let Some(rest) = line.strip_prefix(PATH_PRINT_PREFIX) {
        if let Some(path) = unescape_json_string(rest)
            && !path.is_empty()
        {
            job.final_path = Some(PathBuf::from(path));
            job.has_printed_path = true;
            return true;
        }
        return false;
    }

    if let Some(caps) = progress_regex().captures(line) {
        if job.in_auxiliary_file {
            return false;
        }
        let Ok(pct) = caps[1].parse::<f64>() else {
            return false;
        };

        let pct = pct.clamp(0.0, 100.0);
        let expected_stages = if job.is_mp3() { 1 } else { 2 };
        let current_stage = job.stage.clamp(1, expected_stages);
        let inner = ((current_stage - 1) as f64 + pct / 100.0) / expected_stages as f64;
        let overall = ((job.item_index.saturating_sub(1)) as f64 + inner)
            / job.item_total.max(1) as f64;
        job.progress = (overall as f32).clamp(0.0, 0.99);

        let speed = caps.get(3).map(|m| m.as_str()).unwrap_or("");
        let eta = caps.get(4).map(|m| m.as_str()).unwrap_or("");

        let mut status = format!("{}%", (job.progress * 100.0) as u32);
        if job.item_total > 1 {
            status = format!("{}/{}  {status}", job.item_index, job.item_total);
        }
        if !speed.is_empty() {
            status.push_str("  ");
            status.push_str(speed);
        }
        if !eta.is_empty() && !eta.to_ascii_lowercase().starts_with("unknown") {
            status.push_str("  ");
            status.push_str(eta);
        }

        job.status_text = status;
        return true;
    }

    if let Some(caps) = playlist_item_regex().captures(line)
        && let (Ok(idx), Ok(total)) = (caps[1].parse::<u32>(), caps[2].parse::<u32>())
        && idx >= 1
        && total >= 1
    {
        job.item_index = idx;
        job.item_total = total;
        job.stage = 0;
        job.in_auxiliary_file = false;
        job.has_printed_title = false;
        job.has_printed_path = false;
        return true;
    }

    if let Some(caps) = destination_regex().captures(line) {
        let path_str = caps[1].trim();
        job.in_auxiliary_file = is_auxiliary_file(path_str);
        if job.in_auxiliary_file {
            return false;
        }

        job.stage = job.stage.saturating_add(1);
        if job.stage == 1 && !job.has_printed_title {
            job.title = Some(safe_title_from_path(path_str));
        }
        if !job.has_printed_path {
            job.final_path = Some(PathBuf::from(path_str));
        }
        return true;
    }

    if let Some(caps) = merger_regex().captures(line) {
        if !job.has_printed_path {
            job.final_path = Some(PathBuf::from(caps[1].trim()));
        }
        job.status_text = "合併影音…".to_string();
        return true;
    }

    if let Some(caps) = extract_audio_regex().captures(line) {
        if !job.has_printed_path {
            job.final_path = Some(PathBuf::from(caps[1].trim()));
        }
        job.status_text = "轉換 MP3…".to_string();
        return true;
    }

    if let Some(caps) = already_downloaded_regex().captures(line) {
        let path_str = caps[1].trim();
        if is_auxiliary_file(path_str) {
            return false;
        }
        if !job.has_printed_path {
            job.final_path = Some(PathBuf::from(path_str));
        }
        if job.title.as_deref().unwrap_or("").is_empty() {
            job.title = Some(safe_title_from_path(path_str));
        }
        return true;
    }

    if line.starts_with("[EmbedThumbnail]") || line.starts_with("[Metadata]") {
        job.status_text = "寫入封面與標籤…".to_string();
        return true;
    }

    if let Some(err) = line.strip_prefix("ERROR:") {
        job.last_error = Some(err.replace('\r', "").trim().to_string());
    }

    false
}

pub fn unescape_json_string(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed == "null" || trimmed == "NA" || !trimmed.starts_with('"') {
        return None;
    }
    serde_json::from_str::<String>(trimmed).ok()
}

pub fn is_auxiliary_file(path: &str) -> bool {
    let trimmed = path.trim();
    if trimmed.is_empty() {
        return false;
    }
    // 支援 Windows 與 POSIX 路徑分隔符的副檔名提取
    let file_name = trimmed.rsplit(['\\', '/']).next().unwrap_or(trimmed);
    let Some(ext) = Path::new(file_name).extension().and_then(|e| e.to_str()) else {
        return false;
    };
    AUXILIARY_EXTENSIONS
        .iter()
        .any(|&aux| aux.eq_ignore_ascii_case(ext))
}

pub fn safe_title_from_path(path: &str) -> String {
    let file_name = path.rsplit(['\\', '/']).next().unwrap_or(path);
    let stem = Path::new(file_name)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or(file_name);
    trailing_video_id_regex().replace(stem, "").to_string()
}

pub fn format_friendly_error(error: Option<&str>) -> Option<String> {
    let err = error?.trim();
    if err.is_empty() {
        return None;
    }

    let lower = err.to_ascii_lowercase();
    if (lower.contains("could not copy") && lower.contains("cookie"))
        || lower.contains("cookie database")
        || lower.contains("failed to decrypt")
        || lower.contains("dpapi")
    {
        return Some("讀取瀏覽器 Cookies 失敗，請先完全關閉該瀏覽器後重試".to_string());
    }
    if lower.contains("412") || lower.contains("precondition failed") {
        return Some("B 站風控攔截 (412)，請於設定選擇瀏覽器 Cookies 或更新 yt-dlp".to_string());
    }
    if lower.contains("http error 567") || lower.contains("status 567") {
        return Some("B 站 CDN 防護攔截 (567)，請重試或更新 yt-dlp".to_string());
    }
    if lower.contains("vip") || err.contains("大会员") || err.contains("大會員") {
        return Some("需要 B 站大會員權限（設定 → Cookies）".to_string());
    }
    if lower.contains("area limit")
        || lower.contains("not available in your")
        || lower.contains("geo-restricted")
        || lower.contains("geo restricted")
        || err.contains("仅限")
        || err.contains("僅限")
        || err.contains("地区限制")
        || err.contains("地區限制")
    {
        return Some("此影片有地區限制".to_string());
    }
    if lower.contains("sign in")
        || lower.contains("not a bot")
        || lower.contains("login required")
        || lower.contains("logged in")
        || lower.contains("cookies")
    {
        return Some("需要登入驗證（設定 → Cookies）".to_string());
    }
    if lower.contains("private video") {
        return Some("這是私人影片".to_string());
    }
    if lower.contains("unavailable") || lower.contains("not available") {
        return Some("影片無法使用".to_string());
    }
    if lower.contains("unsupported url") {
        return Some("不支援的網址".to_string());
    }
    if lower.contains("403") {
        return Some("被拒絕 (403)，請更新 yt-dlp".to_string());
    }
    if lower.contains("ffmpeg") {
        return Some("ffmpeg 發生錯誤".to_string());
    }
    if lower.contains("urlopen") || lower.contains("timed out") || lower.contains("getaddrinfo") {
        return Some("網路連線錯誤".to_string());
    }

    let chars: Vec<char> = err.chars().collect();
    if chars.len() > 36 {
        let truncated: String = chars[..36].iter().collect();
        Some(format!("{truncated}…"))
    } else {
        Some(err.to_string())
    }
}

pub fn needs_tool_update(error: Option<&str>) -> bool {
    let Some(err) = error else {
        return false;
    };
    let lower = err.to_ascii_lowercase();
    lower.contains("403")
        || lower.contains("412")
        || lower.contains("precondition failed")
        || lower.contains("http error 567")
        || lower.contains("unable to extract")
        || lower.contains("nsig")
        || lower.contains("player response")
        || lower.contains("no video formats")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::job::JobConfig;
    use crate::core::settings::{MediaFormat, QualityPresets};

    fn create_job(format: MediaFormat) -> DownloadJob {
        DownloadJob::new(JobConfig {
            url: "https://youtu.be/test1234".to_string(),
            output_directory: PathBuf::from(r"D:\Downloads"),
            format,
            quality_label: if format == MediaFormat::Mp4 {
                "1080p".to_string()
            } else {
                "320K".to_string()
            },
            max_video_height: 1080,
            audio_bitrate: "320K".to_string(),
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
        })
    }

    #[test]
    fn parses_unicode_json_title_and_path() {
        let mut job = create_job(MediaFormat::Mp4);
        job.reset_for_run();

        let line1 = format!(
            "{TITLE_PRINT_PREFIX}\"\\u4e2d\\u6587\\u6a19\\u984c \\uD83D\\uDE00\\nLine2\""
        );
        assert!(parse_line(&mut job, &line1));
        assert_eq!(Some("中文標題 😀 Line2"), job.title.as_deref());

        let line2 = format!("{PATH_PRINT_PREFIX}\"D:\\\\Downloads\\\\\\u65e5\\u672c\\u8a9e.mp4\"");
        assert!(parse_line(&mut job, &line2));
        assert_eq!(
            Some(PathBuf::from(r"D:\Downloads\日本語.mp4").as_path()),
            job.final_path.as_deref()
        );
    }

    #[test]
    fn ignores_auxiliary_files_and_tracks_playlist_progress() {
        let mut job = create_job(MediaFormat::Mp4);
        job.reset_for_run();

        parse_line(
            &mut job,
            r"[download] Destination: D:\Downloads\video [abc12345].zh-Hant.vtt",
        );
        assert!(job.in_auxiliary_file);
        assert_eq!(0, job.stage);

        parse_line(
            &mut job,
            r"[download] Destination: D:\Downloads\bili [BV1GJ411x7h7].danmaku.xml",
        );
        assert!(job.in_auxiliary_file);
        assert_eq!(0, job.stage);

        parse_line(
            &mut job,
            "[download]  50.0% of 10.00KiB at 500KiB/s ETA 00:00",
        );
        assert_eq!(0.0, job.progress);

        parse_line(
            &mut job,
            r"[download] Destination: D:\Downloads\video [abc12345].f137.mp4",
        );
        assert!(!job.in_auxiliary_file);
        assert_eq!(1, job.stage);

        parse_line(
            &mut job,
            "[download]  50.0% of 100.00MiB at 5.20MiB/s ETA 00:10",
        );
        assert!((job.progress - 0.25).abs() < 0.001);
        assert!(job.status_text.contains("25%"));
    }

    #[test]
    fn ignores_late_output_when_stopped_or_stop_requested() {
        let mut job = create_job(MediaFormat::Mp4);
        job.reset_for_run();
        job.stop_requested = true;
        job.state = JobState::Stopped;
        job.status_text = "已停止".to_string();

        assert!(!parse_line(
            &mut job,
            "[download]  80.0% of 100.00MiB at 8.00MiB/s ETA 00:03"
        ));
        assert!(!parse_line(&mut job, "ERROR: HTTP Error 403: Forbidden"));
        assert_eq!("已停止", job.status_text);
        assert!(job.last_error.is_none());
    }

    #[test]
    fn friendly_error_and_needs_update_work() {
        assert!(needs_tool_update(Some("HTTP Error 403: Forbidden")));
        assert!(needs_tool_update(Some(
            "Unable to download webpage: HTTP Error 412: Precondition Failed"
        )));
        assert_eq!(
            Some("被拒絕 (403)，請更新 yt-dlp".to_string()),
            format_friendly_error(Some("HTTP Error 403: Forbidden"))
        );
        assert_eq!(
            Some("需要登入驗證（設定 → Cookies）".to_string()),
            format_friendly_error(Some("Sign in to confirm you're not a bot"))
        );
        assert_eq!(
            Some("B 站風控攔截 (412)，請於設定選擇瀏覽器 Cookies 或更新 yt-dlp".to_string()),
            format_friendly_error(Some("HTTP Error 412: Precondition Failed"))
        );
        assert!(needs_tool_update(Some(
            "[download] Got error: HTTP Error 567: Unknown Status. Giving up after 10 retries"
        )));
        assert_eq!(
            Some("B 站 CDN 防護攔截 (567)，請重試或更新 yt-dlp".to_string()),
            format_friendly_error(Some(
                "[download] Got error: HTTP Error 567: Unknown Status. Giving up after 10 retries"
            ))
        );
        assert_eq!(
            Some("需要 B 站大會員權限（設定 → Cookies）".to_string()),
            format_friendly_error(Some("[BiliBili] 仅限大会员观看"))
        );
        assert_eq!(
            Some("此影片有地區限制".to_string()),
            format_friendly_error(Some("[BiliBiliBangumi] Sorry, this video is not available in your area"))
        );
        assert_eq!(
            Some("讀取瀏覽器 Cookies 失敗，請先完全關閉該瀏覽器後重試".to_string()),
            format_friendly_error(Some("Could not copy Chrome cookie database"))
        );
    }
}
