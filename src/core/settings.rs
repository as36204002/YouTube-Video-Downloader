use regex::Regex;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::time::{SystemTime, UNIX_EPOCH};

use crate::core::unique_temp_suffix;

/// .NET `DateTime.UtcNow.Ticks` 對應 Unix Epoch (1970-01-01) 的偏移量，維持與舊版 `settings.ini` 100% 相容。
const DOTNET_UNIX_EPOCH_TICKS: i64 = 621_355_968_000_000_000;
const TICKS_PER_SECOND: i64 = 10_000_000;
pub const TICKS_PER_DAY: i64 = 864_000_000_000;

pub fn utc_now_dotnet_ticks() -> i64 {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    DOTNET_UNIX_EPOCH_TICKS.saturating_add(secs.saturating_mul(TICKS_PER_SECOND))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum MediaFormat {
    Mp4,
    Mp3,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ThemePreference {
    System,
    Light,
    Dark,
}

impl ThemePreference {
    pub fn as_ini_str(self) -> &'static str {
        match self {
            Self::System => "system",
            Self::Light => "light",
            Self::Dark => "dark",
        }
    }

    pub fn from_ini_str(raw: &str) -> Self {
        match raw.trim().to_ascii_lowercase().as_str() {
            "light" => Self::Light,
            "dark" => Self::Dark,
            _ => Self::System,
        }
    }

    pub fn next(self) -> Self {
        match self {
            Self::System => Self::Light,
            Self::Light => Self::Dark,
            Self::Dark => Self::System,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::System => "跟隨系統",
            Self::Light => "淺色模式",
            Self::Dark => "深色模式",
        }
    }
}

pub struct QualityPresets;

impl QualityPresets {
    pub const VIDEO_LABELS: &'static [&'static str] =
        &["最高", "2160p", "1440p", "1080p", "720p", "480p", "360p"];
    pub const VIDEO_HEIGHTS: &'static [u32] = &[0, 2160, 1440, 1080, 720, 480, 360];

    pub const AUDIO_LABELS: &'static [&'static str] = &["最佳", "320K", "256K", "192K", "128K"];
    pub const AUDIO_BITRATES: &'static [&'static str] = &["0", "320K", "256K", "192K", "128K"];

    pub const COOKIES_NONE: &'static str = "不使用";
    pub const COOKIES_FILE: &'static str = "file";
    pub const COOKIE_SOURCES: &'static [&'static str] = &[
        Self::COOKIES_NONE,
        "chrome",
        "edge",
        "firefox",
        "brave",
        Self::COOKIES_FILE,
    ];

    pub const RATE_LIMIT_NONE: &'static str = "不限速";
    pub const RATE_LIMIT_PRESETS: &'static [&'static str] =
        &[Self::RATE_LIMIT_NONE, "2M", "5M", "10M", "20M", "50M"];

    pub fn cookie_source_label(value: &str) -> &'static str {
        match value.trim().to_ascii_lowercase().as_str() {
            Self::COOKIES_FILE | "cookies.txt" => "cookies.txt",
            "chrome" => "chrome",
            "edge" => "edge",
            "firefox" => "firefox",
            "brave" => "brave",
            _ => Self::COOKIES_NONE,
        }
    }

    pub fn clamp_video_index(index: isize) -> usize {
        index.clamp(0, (Self::VIDEO_LABELS.len() - 1) as isize) as usize
    }

    pub fn clamp_audio_index(index: isize) -> usize {
        index.clamp(0, (Self::AUDIO_LABELS.len() - 1) as isize) as usize
    }

    pub fn clamp_concurrency(value: isize) -> u8 {
        value.clamp(1, 3) as u8
    }

    pub fn sanitize_cookies(value: &str) -> String {
        let trimmed = value.trim();
        if trimmed.eq_ignore_ascii_case("cookies.txt") {
            return Self::COOKIES_FILE.to_string();
        }
        for &allowed in Self::COOKIE_SOURCES {
            if allowed.eq_ignore_ascii_case(trimmed) {
                return allowed.to_string();
            }
        }
        Self::COOKIES_NONE.to_string()
    }

    pub fn sanitize_rate_limit(value: &str) -> String {
        let cleaned = sanitize_single_line(value);
        if cleaned.is_empty() || cleaned == Self::RATE_LIMIT_NONE {
            return Self::RATE_LIMIT_NONE.to_string();
        }
        for &preset in Self::RATE_LIMIT_PRESETS {
            if preset.eq_ignore_ascii_case(&cleaned) {
                return preset.to_string();
            }
        }
        static RATE_RE: OnceLock<Regex> = OnceLock::new();
        let re = RATE_RE
            .get_or_init(|| Regex::new(r"^\d+(?:\.\d+)?[KMGkmg]?$").expect("valid rate regex"));
        if re.is_match(&cleaned) {
            cleaned.to_ascii_uppercase()
        } else {
            Self::RATE_LIMIT_NONE.to_string()
        }
    }

    pub fn sanitize_proxy(value: &str) -> String {
        let cleaned = sanitize_single_line(value);
        if cleaned.is_empty()
            || cleaned.chars().any(|c| c.is_whitespace() || c.is_control())
        {
            return String::new();
        }
        let lower = cleaned.to_ascii_lowercase();
        if lower.starts_with("http://")
            || lower.starts_with("https://")
            || lower.starts_with("socks4://")
            || lower.starts_with("socks5://")
            || lower.starts_with("socks5h://")
        {
            cleaned
        } else {
            String::new()
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppSettings {
    pub save_directory: PathBuf,
    pub format: MediaFormat,
    pub video_quality_index: usize,
    pub audio_quality_index: usize,
    pub compat_mode: bool,
    pub download_playlist: bool,
    pub cookies_source: String,
    pub cookies_file_path: String,
    pub embed_subtitles: bool,
    pub include_auto_subtitles: bool,
    pub keep_external_subtitles: bool,
    pub max_concurrent_downloads: u8,
    pub rate_limit: String,
    pub proxy: String,
    pub auto_update: bool,
    pub last_update_check_utc_ticks: i64,
    pub theme: ThemePreference,
    pub window_width: Option<u32>,
    pub window_height: Option<u32>,
    pub window_x: Option<i32>,
    pub window_y: Option<i32>,
}

impl AppSettings {
    pub fn default_with_dir(default_download_dir: PathBuf) -> Self {
        Self {
            save_directory: default_download_dir,
            format: MediaFormat::Mp4,
            video_quality_index: 0,
            audio_quality_index: 0,
            compat_mode: false,
            download_playlist: false,
            cookies_source: QualityPresets::COOKIES_NONE.to_string(),
            cookies_file_path: String::new(),
            embed_subtitles: false,
            include_auto_subtitles: false,
            keep_external_subtitles: false,
            max_concurrent_downloads: 1,
            rate_limit: QualityPresets::RATE_LIMIT_NONE.to_string(),
            proxy: String::new(),
            auto_update: true,
            last_update_check_utc_ticks: 0,
            theme: ThemePreference::System,
            window_width: None,
            window_height: None,
            window_x: None,
            window_y: None,
        }
    }
}

/// 讀寫免安裝設定檔 `settings.ini`，100% 向下相容舊版格式，並以暫存檔原子替換寫入。
pub struct SettingsStore;

impl SettingsStore {
    pub fn load(
        settings_path: &Path,
        default_download_dir: &Path,
        mut on_error: impl FnMut(String),
    ) -> AppSettings {
        if !settings_path.exists() {
            return AppSettings::default_with_dir(default_download_dir.to_path_buf());
        }

        let mut map: HashMap<String, String> = HashMap::new();
        match fs::read_to_string(settings_path) {
            Ok(content) => {
                let content = content.strip_prefix('\u{feff}').unwrap_or(&content);
                for line in content.lines() {
                    if let Some((k, v)) = line.split_once('=') {
                        let key = k.trim().to_ascii_lowercase();
                        let val = v.trim().to_string();
                        if !key.is_empty() {
                            map.insert(key, val);
                        }
                    }
                }
            }
            Err(err) => {
                on_error(format!("讀取設定檔失敗（改用預設值）：{err}"));
            }
        }

        let settings_dir = settings_path.parent();
        let raw_dir = map
            .get("dir")
            .map(String::as_str)
            .unwrap_or_default();
        let save_directory = sanitize_directory(raw_dir, default_download_dir, settings_dir);

        let format = if map.get("fmt").map(String::as_str) == Some("1") {
            MediaFormat::Mp3
        } else {
            MediaFormat::Mp4
        };

        let video_quality_index = map
            .get("qv")
            .and_then(|v| v.parse::<isize>().ok())
            .map(QualityPresets::clamp_video_index)
            .unwrap_or(0);

        let audio_quality_index = map
            .get("qa")
            .and_then(|v| v.parse::<isize>().ok())
            .map(QualityPresets::clamp_audio_index)
            .unwrap_or(0);

        let cookies_source = map
            .get("cookies")
            .map(|v| QualityPresets::sanitize_cookies(v))
            .unwrap_or_else(|| QualityPresets::COOKIES_NONE.to_string());

        let cookies_file_path = map
            .get("cookiesfile")
            .map(|v| sanitize_single_line(v))
            .filter(|v| !v.contains('\0'))
            .unwrap_or_default();

        let max_concurrent_downloads = map
            .get("concurrent")
            .and_then(|v| v.parse::<isize>().ok())
            .map(QualityPresets::clamp_concurrency)
            .unwrap_or(1);

        let rate_limit = map
            .get("ratelimit")
            .map(|v| QualityPresets::sanitize_rate_limit(v))
            .unwrap_or_else(|| QualityPresets::RATE_LIMIT_NONE.to_string());

        let proxy = map
            .get("proxy")
            .map(|v| QualityPresets::sanitize_proxy(v))
            .unwrap_or_default();

        let theme = map
            .get("theme")
            .map(|v| ThemePreference::from_ini_str(v))
            .unwrap_or(ThemePreference::System);

        AppSettings {
            save_directory,
            format,
            video_quality_index,
            audio_quality_index,
            compat_mode: map.get("compat").map(String::as_str) == Some("1"),
            download_playlist: map.get("playlist").map(String::as_str) == Some("1"),
            cookies_source,
            cookies_file_path,
            embed_subtitles: map.get("subs").map(String::as_str) == Some("1"),
            include_auto_subtitles: map.get("autosubs").map(String::as_str) == Some("1"),
            keep_external_subtitles: map.get("keepsubs").map(String::as_str) == Some("1"),
            max_concurrent_downloads,
            rate_limit,
            proxy,
            auto_update: map.get("autoupdate").map(String::as_str) != Some("0"),
            last_update_check_utc_ticks: map
                .get("lastcheck")
                .and_then(|v| v.parse::<i64>().ok())
                .unwrap_or(0),
            theme,
            window_width: map.get("w").and_then(|v| v.parse::<u32>().ok()),
            window_height: map.get("h").and_then(|v| v.parse::<u32>().ok()),
            window_x: map.get("x").and_then(|v| v.parse::<i32>().ok()),
            window_y: map.get("y").and_then(|v| v.parse::<i32>().ok()),
        }
    }

    pub fn save(
        settings_path: &Path,
        settings: &AppSettings,
        mut on_error: impl FnMut(String),
    ) {
        let mut lines = Vec::with_capacity(22);
        let dir_clean = sanitize_single_line(&settings.save_directory.to_string_lossy());
        lines.push(format!("dir={dir_clean}"));
        lines.push(format!(
            "fmt={}",
            if settings.format == MediaFormat::Mp3 { "1" } else { "0" }
        ));
        lines.push(format!(
            "qv={}",
            QualityPresets::clamp_video_index(settings.video_quality_index as isize)
        ));
        lines.push(format!(
            "qa={}",
            QualityPresets::clamp_audio_index(settings.audio_quality_index as isize)
        ));
        lines.push(format!("compat={}", if settings.compat_mode { "1" } else { "0" }));
        lines.push(format!(
            "playlist={}",
            if settings.download_playlist { "1" } else { "0" }
        ));
        lines.push(format!(
            "cookies={}",
            QualityPresets::sanitize_cookies(&settings.cookies_source)
        ));
        lines.push(format!(
            "cookiesfile={}",
            sanitize_single_line(&settings.cookies_file_path)
        ));
        lines.push(format!(
            "subs={}",
            if settings.embed_subtitles { "1" } else { "0" }
        ));
        lines.push(format!(
            "autosubs={}",
            if settings.include_auto_subtitles { "1" } else { "0" }
        ));
        lines.push(format!(
            "keepsubs={}",
            if settings.keep_external_subtitles { "1" } else { "0" }
        ));
        lines.push(format!(
            "concurrent={}",
            QualityPresets::clamp_concurrency(settings.max_concurrent_downloads as isize)
        ));
        lines.push(format!(
            "ratelimit={}",
            QualityPresets::sanitize_rate_limit(&settings.rate_limit)
        ));
        lines.push(format!(
            "proxy={}",
            QualityPresets::sanitize_proxy(&settings.proxy)
        ));
        lines.push(format!(
            "autoupdate={}",
            if settings.auto_update { "1" } else { "0" }
        ));
        lines.push(format!("lastcheck={}", settings.last_update_check_utc_ticks));
        lines.push(format!("theme={}", settings.theme.as_ini_str()));

        if let Some(w) = settings.window_width {
            lines.push(format!("w={w}"));
        }
        if let Some(h) = settings.window_height {
            lines.push(format!("h={h}"));
        }
        if let Some(x) = settings.window_x {
            lines.push(format!("x={x}"));
        }
        if let Some(y) = settings.window_y {
            lines.push(format!("y={y}"));
        }

        let content = lines.join("\r\n") + "\r\n";
        let temp_path = settings_path.with_extension(format!("ini.{}.tmp", unique_temp_suffix()));

        if let Some(parent) = settings_path.parent()
            && let Err(err) = fs::create_dir_all(parent)
        {
            on_error(format!("建立設定資料夾失敗：{err}"));
            return;
        }

        if let Err(err) = fs::write(&temp_path, content.as_bytes()) {
            on_error(format!("寫入設定檔失敗：{err}"));
            let _ = fs::remove_file(&temp_path);
            return;
        }

        // Windows 下 fs::rename 若目標已存在可能失敗，先嘗試 rename，失敗時退回 replace 策略
        if let Err(rename_err) = fs::rename(&temp_path, settings_path) {
            if settings_path.exists() {
                let _ = fs::remove_file(settings_path);
                if let Err(err2) = fs::rename(&temp_path, settings_path) {
                    on_error(format!("寫入設定檔失敗：{err2}（原錯誤：{rename_err}）"));
                    let _ = fs::remove_file(&temp_path);
                }
            } else {
                on_error(format!("寫入設定檔失敗：{rename_err}"));
                let _ = fs::remove_file(&temp_path);
            }
        }
    }
}

fn sanitize_single_line(value: &str) -> String {
    value.replace(['\r', '\n'], "").trim().to_string()
}

fn sanitize_directory(candidate: &str, fallback: &Path, base_dir: Option<&Path>) -> PathBuf {
    let cleaned = sanitize_single_line(candidate);
    if cleaned.is_empty() || cleaned.contains('\0') {
        return fallback.to_path_buf();
    }

    let path = PathBuf::from(&cleaned);
    if path.is_absolute() || is_windows_rooted(&cleaned) {
        return path;
    }

    match base_dir {
        Some(base) => base.join(path),
        None => path,
    }
}

fn is_windows_rooted(path: &str) -> bool {
    let bytes = path.as_bytes();
    (bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':')
        || path.starts_with("\\\\")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn save_and_load_round_trips_all_settings_in_legacy_ini_format() {
        let tmp = std::env::temp_dir().join(format!("ytd_cfg_{}", unique_temp_suffix()));
        fs::create_dir_all(&tmp).unwrap();
        let ini_path = tmp.join("settings.ini");
        let default_dir = tmp.join("Downloads");

        let original = AppSettings {
            save_directory: tmp.join("我的影片"),
            format: MediaFormat::Mp3,
            video_quality_index: 3,
            audio_quality_index: 1,
            compat_mode: true,
            download_playlist: true,
            cookies_source: "file".to_string(),
            cookies_file_path: r"D:\cookies\bilibili.txt".to_string(),
            embed_subtitles: true,
            include_auto_subtitles: true,
            keep_external_subtitles: true,
            max_concurrent_downloads: 3,
            rate_limit: "10M".to_string(),
            proxy: "socks5://127.0.0.1:1080".to_string(),
            auto_update: false,
            last_update_check_utc_ticks: 638_000_000_000_000_000,
            theme: ThemePreference::Dark,
            window_width: Some(1024),
            window_height: Some(700),
            window_x: Some(120),
            window_y: Some(80),
        };

        SettingsStore::save(&ini_path, &original, |e| panic!("unexpected save error: {e}"));
        let loaded = SettingsStore::load(&ini_path, &default_dir, |e| {
            panic!("unexpected load error: {e}")
        });

        assert_eq!(original, loaded);
        let _ = fs::remove_dir_all(&tmp);
    }

    #[test]
    fn load_sanitizes_invalid_values_and_resolves_relative_dir() {
        let tmp = std::env::temp_dir().join(format!("ytd_cfg_san_{}", unique_temp_suffix()));
        fs::create_dir_all(&tmp).unwrap();
        let ini_path = tmp.join("settings.ini");
        let default_dir = tmp.join("Downloads");

        fs::write(
            &ini_path,
            "dir=MyVideos\nqv=999\nqa=-5\ncookies=malicious;rm -rf\nconcurrent=99\nratelimit=fast\nproxy=ftp://bad\ntheme=unknown\n",
        )
        .unwrap();

        let loaded = SettingsStore::load(&ini_path, &default_dir, |_| {});
        assert_eq!(tmp.join("MyVideos"), loaded.save_directory);
        assert_eq!(QualityPresets::VIDEO_LABELS.len() - 1, loaded.video_quality_index);
        assert_eq!(0, loaded.audio_quality_index);
        assert_eq!(QualityPresets::COOKIES_NONE, loaded.cookies_source);
        assert_eq!(3, loaded.max_concurrent_downloads);
        assert_eq!(QualityPresets::RATE_LIMIT_NONE, loaded.rate_limit);
        assert_eq!("", loaded.proxy);
        assert_eq!(ThemePreference::System, loaded.theme);

        let _ = fs::remove_dir_all(&tmp);
    }

    #[test]
    fn load_legacy_v2_1_ini_uses_safe_defaults_for_new_fields() {
        let tmp = std::env::temp_dir().join(format!("ytd_cfg_leg_{}", unique_temp_suffix()));
        fs::create_dir_all(&tmp).unwrap();
        let ini_path = tmp.join("settings.ini");
        let default_dir = tmp.join("Downloads");

        fs::write(
            &ini_path,
            "fmt=0\nqv=3\nqa=1\ncookies=edge\nsubs=1\nautoupdate=1\ntheme=dark\n",
        )
        .unwrap();

        let loaded = SettingsStore::load(&ini_path, &default_dir, |_| {});
        assert_eq!("edge", loaded.cookies_source);
        assert_eq!("", loaded.cookies_file_path);
        assert!(loaded.embed_subtitles);
        assert!(!loaded.include_auto_subtitles);
        assert!(!loaded.keep_external_subtitles);
        assert_eq!(1, loaded.max_concurrent_downloads);
        assert_eq!(QualityPresets::RATE_LIMIT_NONE, loaded.rate_limit);
        assert_eq!("", loaded.proxy);

        let _ = fs::remove_dir_all(&tmp);
    }
}
