use std::fs;
use std::path::Path;
use std::process::Command;

const SAFE_MEDIA_EXTENSIONS: &[&str] = &[
    "mp4", "mkv", "webm", "mov", "avi", "m4v", "mp3", "m4a", "opus", "ogg", "flac", "wav", "aac",
    "wma",
];

pub fn is_safe_media_extension(path: &Path) -> bool {
    let Some(ext) = path.extension().and_then(|e| e.to_str()) else {
        return false;
    };
    SAFE_MEDIA_EXTENSIONS
        .iter()
        .any(|&safe| safe.eq_ignore_ascii_case(ext))
}

pub fn open_media_or_location(file_path: Option<&Path>, fallback_dir: &Path) -> Result<(), String> {
    if let Some(p) = file_path
        && p.is_file()
    {
        if is_safe_media_extension(p) {
            return open_path_default(p);
        }
        return select_file_in_explorer(Some(p), fallback_dir);
    }
    open_directory(fallback_dir)
}

pub fn select_file_in_explorer(file_path: Option<&Path>, fallback_dir: &Path) -> Result<(), String> {
    if let Some(p) = file_path
        && p.is_file()
    {
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;

            let full = fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf());
            let clean = strip_windows_verbatim_prefix(&full.to_string_lossy()).replace('"', "");
            Command::new("explorer.exe")
                .raw_arg(format!("/select,\"{clean}\""))
                .spawn()
                .map_err(|e| format!("無法開啟檔案總管：{e}"))?;
            return Ok(());
        }

        #[cfg(not(windows))]
        {
            let parent = p.parent().unwrap_or(fallback_dir);
            return open_directory(parent);
        }
    }

    open_directory(fallback_dir)
}

pub fn is_safe_http_url(url: &str) -> bool {
    let trimmed = url.trim();
    if trimmed.is_empty() || trimmed.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return false;
    }
    trimmed.starts_with("https://") || trimmed.starts_with("http://")
}

pub fn open_url(url: &str) -> Result<(), String> {
    let trimmed = url.trim();
    if !is_safe_http_url(trimmed) {
        return Err("不安全的連結協定，已拒絕開啟".to_string());
    }
    open_path_default(Path::new(trimmed))
}

pub fn open_directory(dir: &Path) -> Result<(), String> {
    fs::create_dir_all(dir).map_err(|e| format!("無法建立資料夾：{e}"))?;
    open_path_default(dir)
}

fn open_path_default(path: &Path) -> Result<(), String> {
    #[cfg(windows)]
    {
        use std::ffi::OsStr;
        use std::os::windows::ffi::OsStrExt;

        use windows_sys::Win32::UI::Shell::ShellExecuteW;
        use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

        let op: Vec<u16> = OsStr::new("open")
            .encode_wide()
            .chain(std::iter::once(0))
            .collect();
        let file: Vec<u16> = path
            .as_os_str()
            .encode_wide()
            .chain(std::iter::once(0))
            .collect();

        let ret = unsafe {
            ShellExecuteW(
                std::ptr::null_mut(),
                op.as_ptr(),
                file.as_ptr(),
                std::ptr::null(),
                std::ptr::null(),
                SW_SHOWNORMAL,
            )
        };
        if (ret as isize) <= 32 {
            return Err(format!("無法開啟項目（錯誤代碼 {}）", ret as isize));
        }
        Ok(())
    }

    #[cfg(target_os = "macos")]
    {
        Command::new("open")
            .arg(path)
            .spawn()
            .map_err(|e| format!("無法開啟：{e}"))?;
        Ok(())
    }

    #[cfg(all(unix, not(target_os = "macos")))]
    {
        Command::new("xdg-open")
            .arg(path)
            .spawn()
            .map_err(|e| format!("無法開啟：{e}"))?;
        Ok(())
    }
}

#[cfg(windows)]
fn strip_windows_verbatim_prefix(path: &str) -> &str {
    path.strip_prefix(r"\\?\").unwrap_or(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn enforces_safe_media_extension_whitelist() {
        assert!(is_safe_media_extension(Path::new(r"D:\Downloads\video.mp4")));
        assert!(is_safe_media_extension(Path::new(r"D:\Downloads\song.MP3")));
        assert!(is_safe_media_extension(Path::new(r"D:\Downloads\clip.mkv")));
        assert!(!is_safe_media_extension(Path::new(r"D:\Downloads\bad.exe")));
        assert!(!is_safe_media_extension(Path::new(r"D:\Downloads\run.bat")));
        assert!(!is_safe_media_extension(Path::new(r"D:\Downloads\a.lnk")));
        assert!(!is_safe_media_extension(Path::new("")));
    }

    #[test]
    fn validates_safe_http_urls() {
        assert!(is_safe_http_url(
            "https://github.com/as36204002/YouTube-Video-Downloader/releases/tag/v2.2.0"
        ));
        assert!(is_safe_http_url("http://127.0.0.1:8080/test"));
        assert!(!is_safe_http_url("file:///C:/Windows/System32/cmd.exe"));
        assert!(!is_safe_http_url("javascript:alert(1)"));
        assert!(!is_safe_http_url("https://example.com/with space"));
        assert!(!is_safe_http_url(""));
    }
}
