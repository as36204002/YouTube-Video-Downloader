use std::path::Path;

use crate::core::job::DownloadJob;
use crate::core::settings::QualityPresets;
use crate::core::url_extractor::VideoPlatform;

pub const TITLE_PRINT_PREFIX: &str = "__YTD_TITLE__:";
pub const PATH_PRINT_PREFIX: &str = "__YTD_PATH__:";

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
    if cookies != QualityPresets::COOKIES_NONE {
        args.push("--cookies-from-browser".to_string());
        args.push(cookies);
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
            args.extend([
                "--write-subs".to_string(),
                "--embed-subs".to_string(),
                "--sub-langs".to_string(),
                sub_langs.to_string(),
            ]);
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

    #[test]
    fn mp4_compat_clamps_to_1080p_and_uses_paths_and_terminator() {
        let job = DownloadJob::new(JobConfig {
            url: "https://youtu.be/dQw4w9WgXcQ".to_string(),
            output_directory: PathBuf::from(r"D:\Downloads\"),
            format: MediaFormat::Mp4,
            quality_label: "2160p".to_string(),
            max_video_height: 2160,
            audio_bitrate: "0".to_string(),
            compat_mode: true,
            download_playlist: false,
            embed_subtitles: true,
            cookies_source: "chrome".to_string(),
        });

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
        assert_eq!("zh-Hant,zh-TW,zh-Hans,zh,en", arg_after(&args, "--sub-langs"));
        assert_eq!(r"D:\Downloads", arg_after(&args, "-P"));
        assert_eq!("%(title)s [%(id)s].%(ext)s", arg_after(&args, "-o"));
        assert_eq!("--", args[args.len() - 2]);
        assert_eq!("https://youtu.be/dQw4w9WgXcQ", args[args.len() - 1]);
    }

    #[test]
    fn bilibili_subtitles_exclude_danmaku_and_support_multipart_playlist() {
        let job = DownloadJob::new(JobConfig {
            url: "https://www.bilibili.com/video/BV1GJ411x7h7".to_string(),
            output_directory: PathBuf::from(r"D:\Downloads"),
            format: MediaFormat::Mp4,
            quality_label: "1080p".to_string(),
            max_video_height: 1080,
            audio_bitrate: "0".to_string(),
            compat_mode: true,
            download_playlist: true,
            embed_subtitles: true,
            cookies_source: "edge".to_string(),
        });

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
