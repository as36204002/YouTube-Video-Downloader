use std::path::Path;
use std::sync::OnceLock;

use regex::Regex;

use crate::core::job::DownloadJob;
use crate::core::settings::QualityPresets;
use crate::core::url_extractor::VideoPlatform;

pub const TITLE_PRINT_PREFIX: &str = "__YTD_TITLE__:";
pub const PATH_PRINT_PREFIX: &str = "__YTD_PATH__:";

fn timestamp_regex() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r"(?i)^(?:(?:\d{1,2}:)?\d{1,2}:\d{2}(?:\.\d+)?|\d+(?:\.\d+)?|inf)$")
            .expect("valid timestamp regex")
    })
}

/// 將起訖時間文字正規化為 `yt-dlp --download-sections` 所需的 `*START-END` 格式。
/// - 兩者皆空回傳 `None`（代表不裁切，正常下載完整內容）
/// - 格式不合法回傳 `None`（由 UI 驗證層另行提示）
pub fn normalize_clip_section(start: &str, end: &str) -> Option<String> {
    let s = start.trim();
    let e = end.trim();
    if s.is_empty() && e.is_empty() {
        return None;
    }

    let start_tok = if s.is_empty() {
        "0".to_string()
    } else if timestamp_regex().is_match(s) && !s.eq_ignore_ascii_case("inf") {
        s.to_string()
    } else {
        return None;
    };

    let end_tok = if e.is_empty() {
        "inf".to_string()
    } else if timestamp_regex().is_match(e) {
        if e.eq_ignore_ascii_case("inf") {
            "inf".to_string()
        } else {
            e.to_string()
        }
    } else {
        return None;
    };

    Some(format!("*{start_tok}-{end_tok}"))
}

pub fn validate_clip_section(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    let body = trimmed.strip_prefix('*').unwrap_or(trimmed);
    let (start, end) = body.split_once('-')?;
    normalize_clip_section(start, end)
}

pub fn build_arguments(job: &DownloadJob, bin_dir: &Path) -> Vec<String> {
    let mut args = vec![
        "--newline".to_string(),
        "--windows-filenames".to_string(),
        "--trim-filenames".to_string(),
        "180".to_string(),
        "--no-mtime".to_string(),
        "--retries".to_string(),
        "10".to_string(),
        "--fragment-retries".to_string(),
        "10".to_string(),
        "-N".to_string(),
        "4".to_string(),
        "--print".to_string(),
        format!("before_dl:{TITLE_PRINT_PREFIX}%(title)j"),
        "--print".to_string(),
        format!("after_move:{PATH_PRINT_PREFIX}%(filepath)j"),
        "--no-simulate".to_string(),
        "--no-quiet".to_string(),
        "--ffmpeg-location".to_string(),
        bin_dir.to_string_lossy().to_string(),
    ];

    let template = if job.download_playlist {
        "%(playlist_title&{}/|)s%(playlist_index&{} - |)s%(title)s [%(id)s].%(ext)s"
    } else {
        "%(title)s [%(id)s].%(ext)s"
    };

    // 使用 -P 傳遞目標資料夾，避免資料夾名稱含 '%' 時被 -o 模板誤解析
    args.push("-P".to_string());
    args.push(normalize_output_directory(
        &job.output_directory.to_string_lossy(),
    ));
    args.push("-o".to_string());
    args.push(template.to_string());
    args.push(if job.download_playlist {
        "--yes-playlist".to_string()
    } else {
        "--no-playlist".to_string()
    });

    let cookies = QualityPresets::sanitize_cookies(&job.cookies_source);
    if cookies == QualityPresets::COOKIES_FILE {
        let cookie_file = job.cookies_file_path.trim();
        if !cookie_file.is_empty() {
            args.push("--cookies".to_string());
            args.push(cookie_file.to_string());
        }
    } else if cookies != QualityPresets::COOKIES_NONE {
        args.push("--cookies-from-browser".to_string());
        args.push(cookies);
    }

    let proxy = QualityPresets::sanitize_proxy(&job.proxy);
    if !proxy.is_empty() {
        args.push("--proxy".to_string());
        args.push(proxy);
    }

    let rate = QualityPresets::sanitize_rate_limit(&job.rate_limit);
    if rate != QualityPresets::RATE_LIMIT_NONE {
        args.push("--limit-rate".to_string());
        args.push(rate);
    }

    if let Some(section) = job.clip_section.as_deref().and_then(validate_clip_section) {
        args.push("--download-sections".to_string());
        args.push(section);
    }

    // Bilibili 海外 CDN（Tencent Cloud EdgeOne / upos-sz-mirrorcosov.bilivideo.com）
    // 會對不帶 HTTP Range 標頭的完整影音串流請求回傳 HTTP 567 攔截；
    // 啟用分塊下載可讓 yt-dlp 僅對媒體串流帶上標準 Range 標頭，且不干擾網頁與 API 請求。
    if job.platform() == VideoPlatform::Bilibili {
        args.extend(["--http-chunk-size".to_string(), "10M".to_string()]);
    }

    if job.is_mp3() {
        args.extend([
            "-f".to_string(),
            "bestaudio/best".to_string(),
            "-x".to_string(),
            "--audio-format".to_string(),
            "mp3".to_string(),
            "--audio-quality".to_string(),
            job.audio_bitrate.clone(),
            "--embed-metadata".to_string(),
            "--embed-thumbnail".to_string(),
            "--convert-thumbnails".to_string(),
            "jpg".to_string(),
        ]);
    } else {
        let max_height = job.effective_max_video_height();
        let format_expr = if max_height > 0 {
            format!("bv*[height<={max_height}]+ba/b[height<={max_height}]/bv*+ba/b")
        } else {
            "bv*+ba/b".to_string()
        };

        args.extend([
            "-f".to_string(),
            format_expr,
            "--merge-output-format".to_string(),
            "mp4/mkv".to_string(),
        ]);

        if job.compat_mode {
            args.extend(["-S".to_string(), "vcodec:h264,res,acodec:m4a".to_string()]);
        }

        if job.embed_subtitles {
            // Bilibili 額外提供 ai-zh / zh-CN 字幕與 XML 彈幕 (danmaku)；
            // 明確排除 danmaku 以避免 ffmpeg 嘗試將 XML 彈幕嵌入 MP4 失敗。
            let sub_langs = if job.platform() == VideoPlatform::Bilibili {
                "zh-Hant,zh-TW,zh-Hans,zh-CN,zh,ai-zh,en,-danmaku"
            } else {
                "zh-Hant,zh-TW,zh-Hans,zh,en"
            };
            args.push("--write-subs".to_string());
            if job.include_auto_subtitles {
                args.push("--write-auto-subs".to_string());
            }
            args.extend([
                "--embed-subs".to_string(),
                "--sub-langs".to_string(),
                sub_langs.to_string(),
            ]);
            if job.keep_external_subtitles {
                args.extend(["--convert-subs".to_string(), "srt".to_string()]);
            } else {
                args.extend([
                    "--compat-options".to_string(),
                    "no-keep-subs".to_string(),
                ]);
            }
        }
    }

    // 防禦性參數終止符，確保網址永遠不會被解讀為旗標
    args.push("--".to_string());
    args.push(job.url.clone());

    args
}

pub fn normalize_output_directory(output_dir: &str) -> String {
    let trimmed = output_dir.trim();
    let without_trailing = trimmed.trim_end_matches(['\\', '/']);

    // 保留 Windows 磁碟根目錄尾端斜線（"D:\" 不可裁成 "D:"）
    let bytes = without_trailing.as_bytes();
    if bytes.len() == 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' {
        return format!("{without_trailing}\\");
    }

    if without_trailing.is_empty() {
        trimmed.to_string()
    } else {
        without_trailing.to_string()
    }
}

pub fn format_command_for_log(executable_name: &str, args: &[String]) -> String {
    let mut out = format!("> {executable_name}");
    for arg in args {
        out.push(' ');
        out.push_str(&quote_for_display(arg));
    }
    out
}

fn quote_for_display(value: &str) -> String {
    if value.is_empty() {
        return "\"\"".to_string();
    }
    if value.chars().any(|c| c.is_whitespace() || c == '"') {
        format!("\"{}\"", value.replace('"', "\\\""))
    } else {
        value.to_string()
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;
    use crate::core::job::JobConfig;
    use crate::core::settings::MediaFormat;

    fn arg_after<'a>(args: &'a [String], flag: &str) -> &'a str {
        let idx = args.iter().position(|a| a == flag).expect("flag present");
        &args[idx + 1]
    }

    fn base_cfg(url: &str) -> JobConfig {
        JobConfig {
            url: url.to_string(),
            output_directory: PathBuf::from(r"D:\Downloads\"),
            format: MediaFormat::Mp4,
            quality_label: "2160p".to_string(),
            max_video_height: 2160,
            audio_bitrate: "0".to_string(),
            compat_mode: true,
            download_playlist: false,
            embed_subtitles: true,
            include_auto_subtitles: false,
            keep_external_subtitles: false,
            cookies_source: "chrome".to_string(),
            cookies_file_path: String::new(),
            proxy: String::new(),
            rate_limit: QualityPresets::RATE_LIMIT_NONE.to_string(),
            clip_section: None,
        }
    }

    #[test]
    fn mp4_compat_clamps_to_1080p_and_uses_paths_and_terminator() {
        let job = DownloadJob::new(base_cfg("https://youtu.be/dQw4w9WgXcQ"));

        let args = build_arguments(&job, Path::new(r"D:\App\bin"));
        assert!(args.iter().any(|a| a == "--no-playlist"));
        assert_eq!("chrome", arg_after(&args, "--cookies-from-browser"));
        assert_eq!(
            "bv*[height<=1080]+ba/b[height<=1080]/bv*+ba/b",
            arg_after(&args, "-f")
        );
        assert_eq!("vcodec:h264,res,acodec:m4a", arg_after(&args, "-S"));
        assert!(!args.iter().any(|a| a == "--http-chunk-size"));
        assert!(args.iter().any(|a| a == "--embed-subs"));
        assert!(!args.iter().any(|a| a == "--write-auto-subs"));
        assert_eq!("no-keep-subs", arg_after(&args, "--compat-options"));
        assert_eq!("zh-Hant,zh-TW,zh-Hans,zh,en", arg_after(&args, "--sub-langs"));
        assert_eq!(r"D:\Downloads", arg_after(&args, "-P"));
        assert_eq!("%(title)s [%(id)s].%(ext)s", arg_after(&args, "-o"));
        assert_eq!("--", args[args.len() - 2]);
        assert_eq!("https://youtu.be/dQw4w9WgXcQ", args[args.len() - 1]);
    }

    #[test]
    fn bilibili_subtitles_exclude_danmaku_and_support_multipart_playlist() {
        let mut cfg = base_cfg("https://www.bilibili.com/video/BV1GJ411x7h7");
        cfg.quality_label = "1080p".to_string();
        cfg.max_video_height = 1080;
        cfg.download_playlist = true;
        cfg.cookies_source = "edge".to_string();
        let job = DownloadJob::new(cfg);

        let args = build_arguments(&job, Path::new(r"D:\App\bin"));
        assert!(args.iter().any(|a| a == "--yes-playlist"));
        assert_eq!("edge", arg_after(&args, "--cookies-from-browser"));
        assert_eq!("10M", arg_after(&args, "--http-chunk-size"));
        assert_eq!("vcodec:h264,res,acodec:m4a", arg_after(&args, "-S"));
        assert_eq!(
            "zh-Hant,zh-TW,zh-Hans,zh-CN,zh,ai-zh,en,-danmaku",
            arg_after(&args, "--sub-langs")
        );
        assert_eq!("--", args[args.len() - 2]);
        assert_eq!(
            "https://www.bilibili.com/video/BV1GJ411x7h7",
            args[args.len() - 1]
        );
    }

    #[test]
    fn supports_cookies_file_proxy_rate_limit_clip_and_external_auto_subs() {
        let mut cfg = base_cfg("https://youtu.be/dQw4w9WgXcQ");
        cfg.cookies_source = QualityPresets::COOKIES_FILE.to_string();
        cfg.cookies_file_path = r"D:\cookies\yt.txt".to_string();
        cfg.include_auto_subtitles = true;
        cfg.keep_external_subtitles = true;
        cfg.proxy = "http://127.0.0.1:7890".to_string();
        cfg.rate_limit = "5M".to_string();
        cfg.clip_section = normalize_clip_section("00:30", "01:45");
        let job = DownloadJob::new(cfg);

        let args = build_arguments(&job, Path::new(r"D:\App\bin"));
        assert!(!args.iter().any(|a| a == "--cookies-from-browser"));
        assert_eq!(r"D:\cookies\yt.txt", arg_after(&args, "--cookies"));
        assert_eq!("http://127.0.0.1:7890", arg_after(&args, "--proxy"));
        assert_eq!("5M", arg_after(&args, "--limit-rate"));
        assert_eq!("*00:30-01:45", arg_after(&args, "--download-sections"));
        assert!(args.iter().any(|a| a == "--write-auto-subs"));
        assert_eq!("srt", arg_after(&args, "--convert-subs"));
        assert!(!args.iter().any(|a| a == "--compat-options"));
    }

    #[test]
    fn clip_section_normalizes_open_bounds_and_rejects_invalid_input() {
        assert_eq!(None, normalize_clip_section("", ""));
        assert_eq!(Some("*0-02:00".to_string()), normalize_clip_section("", "02:00"));
        assert_eq!(
            Some("*01:10-inf".to_string()),
            normalize_clip_section("01:10", "")
        );
        assert_eq!(
            Some("*01:02:03-01:05:30".to_string()),
            normalize_clip_section("01:02:03", "01:05:30")
        );
        assert_eq!(None, normalize_clip_section("abc", "01:00"));
        assert_eq!(None, normalize_clip_section("inf", "01:00"));
        assert_eq!(None, validate_clip_section("*00:10;rm -rf"));
    }

    #[test]
    fn percent_directory_and_drive_roots_handled_safely() {
        assert_eq!(r"D:\", normalize_output_directory(r"D:\"));
        assert_eq!(r"D:\", normalize_output_directory(r"D:\\"));
        assert_eq!(r"D:\", normalize_output_directory("D:/"));
        assert_eq!(r"D:\", normalize_output_directory("D:"));
        assert_eq!(
            r"D:\100% 音樂\%(not_a_token)s",
            normalize_output_directory(r"D:\100% 音樂\%(not_a_token)s\")
        );
    }
}
