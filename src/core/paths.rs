use std::fs::{self, OpenOptions};
use std::path::{Path, PathBuf};

use crate::core::unique_temp_suffix;

/// 管理免安裝（Portable）架構下，相對於執行檔所在目錄的所有路徑。
#[derive(Debug, Clone)]
pub struct AppPaths {
    pub app_dir: PathBuf,
    pub bin_dir: PathBuf,
    pub yt_dlp_path: PathBuf,
    pub ffmpeg_path: PathBuf,
    pub ffprobe_path: PathBuf,
    pub deno_path: PathBuf,
    pub settings_path: PathBuf,
    pub queue_path: PathBuf,
    pub default_download_dir: PathBuf,
}

impl AppPaths {
    pub fn from_current_exe() -> Self {
        let base = std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(Path::to_path_buf))
            .unwrap_or_else(|| std::env::current_dir().unwrap_or_else(|_| PathBuf::from(".")));
        Self::new(base)
    }

    pub fn new(base_dir: impl Into<PathBuf>) -> Self {
        let app_dir = base_dir.into();
        let bin_dir = app_dir.join("bin");
        let exe = |name: &str| bin_dir.join(format!("{name}.exe"));

        Self {
            yt_dlp_path: exe("yt-dlp"),
            ffmpeg_path: exe("ffmpeg"),
            ffprobe_path: exe("ffprobe"),
            deno_path: exe("deno"),
            settings_path: app_dir.join("settings.ini"),
            queue_path: app_dir.join("queue.json"),
            default_download_dir: app_dir.join("Downloads"),
            bin_dir,
            app_dir,
        }
    }

    pub fn are_all_tools_present(&self) -> bool {
        self.yt_dlp_path.is_file()
            && self.ffmpeg_path.is_file()
            && self.ffprobe_path.is_file()
            && self.deno_path.is_file()
    }

    /// 測試程式目錄是否可寫入（避免放在 Program Files 等唯讀資料夾無法儲存 bin/ 與設定）。
    pub fn check_writable(&self) -> Result<(), String> {
        fs::create_dir_all(&self.app_dir).map_err(|e| self.format_write_error(&e))?;
        let probe = self
            .app_dir
            .join(format!(".write-test-{}.tmp", unique_temp_suffix()));

        let res = OpenOptions::new().write(true).create_new(true).open(&probe);
        match res {
            Ok(file) => {
                drop(file);
                let _ = fs::remove_file(&probe);
                Ok(())
            }
            Err(e) => Err(self.format_write_error(&e)),
        }
    }

    fn format_write_error(&self, err: &std::io::Error) -> String {
        format!(
            "程式所在資料夾無法寫入：\n{}\n\n請將整個資料夾移到桌面、文件或非系統磁碟後再執行。\n({})",
            self.app_dir.display(),
            err
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn are_all_tools_present_requires_all_four_including_ffprobe() {
        let tmp = std::env::temp_dir().join(format!("ytd_paths_{}", unique_temp_suffix()));
        fs::create_dir_all(&tmp).unwrap();
        let paths = AppPaths::new(&tmp);
        fs::create_dir_all(&paths.bin_dir).unwrap();

        fs::write(&paths.yt_dlp_path, b"stub").unwrap();
        fs::write(&paths.ffmpeg_path, b"stub").unwrap();
        fs::write(&paths.deno_path, b"stub").unwrap();
        assert!(!paths.are_all_tools_present());

        fs::write(&paths.ffprobe_path, b"stub").unwrap();
        assert!(paths.are_all_tools_present());

        let _ = fs::remove_dir_all(&tmp);
    }

    #[test]
    fn check_writable_succeeds_for_temp_dir() {
        let tmp = std::env::temp_dir().join(format!("ytd_write_{}", unique_temp_suffix()));
        let paths = AppPaths::new(&tmp);
        assert!(paths.check_writable().is_ok());
        let _ = fs::remove_dir_all(&tmp);
    }
}
