use std::collections::HashSet;
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::Path;
use std::time::{Duration, Instant};

use futures_util::StreamExt;
use reqwest::{Client, redirect::Policy};
use sha2::{Digest, Sha256};
use tokio::io::AsyncWriteExt;
use tokio_util::sync::CancellationToken;
use zip::ZipArchive;

use crate::core::paths::AppPaths;
use crate::core::{unique_temp_suffix, user_agent};

const YT_DLP_REPO: &str = "yt-dlp/yt-dlp";
const FFMPEG_REPO: &str = "yt-dlp/FFmpeg-Builds";
const DENO_REPO: &str = "denoland/deno";

const YT_DLP_ASSET: &str = "yt-dlp.exe";
const FFMPEG_ASSET: &str = "ffmpeg-master-latest-win64-gpl.zip";
const DENO_ASSET: &str = "deno-x86_64-pc-windows-msvc.zip";

#[derive(Debug, Clone)]
pub struct BootstrapProgress {
    pub title: String,
    pub detail: String,
    pub fraction: f32,
    pub indeterminate: bool,
}

pub struct ToolBootstrapper {
    http: Client,
    no_redirect_http: Client,
}

impl ToolBootstrapper {
    pub fn new() -> Result<Self, String> {
        let ua = user_agent();
        let http = Client::builder()
            .user_agent(&ua)
            .timeout(Duration::from_secs(15 * 60))
            .build()
            .map_err(|e| format!("建立 HTTP 用戶端失敗：{e}"))?;

        let no_redirect_http = Client::builder()
            .user_agent(&ua)
            .redirect(Policy::none())
            .timeout(Duration::from_secs(20))
            .build()
            .map_err(|e| format!("建立 HTTP 用戶端失敗：{e}"))?;

        Ok(Self {
            http,
            no_redirect_http,
        })
    }

    pub async fn ensure_tools<P, L, Y>(
        &self,
        paths: &AppPaths,
        on_progress: P,
        on_log: L,
        on_yt_dlp_installed: Y,
        cancel: CancellationToken,
    ) -> Result<(), String>
    where
        P: Fn(BootstrapProgress) + Send + Sync,
        L: Fn(String) + Send + Sync,
        Y: Fn() + Send + Sync,
    {
        if paths.are_all_tools_present() {
            return Ok(());
        }

        if cfg!(windows) && !cfg!(target_pointer_width = "64") {
            return Err("目前核心元件（ffmpeg / deno）僅支援 64 位元 Windows 作業系統。".to_string());
        }

        fs::create_dir_all(&paths.bin_dir)
            .map_err(|e| format!("無法建立 bin 資料夾：{e}"))?;

        if !paths.yt_dlp_path.is_file() {
            self.install_yt_dlp(paths, &on_progress, &on_log, &cancel)
                .await?;
            on_yt_dlp_installed();
        }

        if !paths.ffmpeg_path.is_file() || !paths.ffprobe_path.is_file() {
            self.install_ffmpeg(paths, &on_progress, &on_log, &cancel)
                .await?;
        }

        if !paths.deno_path.is_file() {
            self.install_deno(paths, &on_progress, &on_log, &cancel)
                .await?;
        }

        Ok(())
    }

    async fn install_yt_dlp<P, L>(
        &self,
        paths: &AppPaths,
        on_progress: &P,
        on_log: &L,
        cancel: &CancellationToken,
    ) -> Result<(), String>
    where
        P: Fn(BootstrapProgress) + Send + Sync,
        L: Fn(String) + Send + Sync,
    {
        let title = "首次使用，正在準備元件 (1/3)  yt-dlp";
        let tag = self.try_resolve_latest_tag(YT_DLP_REPO, on_log, cancel).await?;
        let base_url = build_release_download_base_url(YT_DLP_REPO, tag.as_deref());

        let expected_hash = self
            .try_fetch_checksum(
                &format!("{base_url}SHA2-256SUMS"),
                YT_DLP_ASSET,
                on_log,
                cancel,
            )
            .await?;

        self.download_file(
            &format!("{base_url}{YT_DLP_ASSET}"),
            &paths.yt_dlp_path,
            title,
            expected_hash.as_deref(),
            true,
            on_progress,
            on_log,
            cancel,
        )
        .await
    }

    async fn install_ffmpeg<P, L>(
        &self,
        paths: &AppPaths,
        on_progress: &P,
        on_log: &L,
        cancel: &CancellationToken,
    ) -> Result<(), String>
    where
        P: Fn(BootstrapProgress) + Send + Sync,
        L: Fn(String) + Send + Sync,
    {
        let title = "首次使用，正在準備元件 (2/3)  ffmpeg";
        let tag = self.try_resolve_latest_tag(FFMPEG_REPO, on_log, cancel).await?;
        let base_url = build_release_download_base_url(FFMPEG_REPO, tag.as_deref());

        let expected_hash = self
            .try_fetch_checksum(
                &format!("{base_url}checksums.sha256"),
                FFMPEG_ASSET,
                on_log,
                cancel,
            )
            .await?;

        let zip_path =
            std::env::temp_dir().join(format!("ytd_ffmpeg_{}.zip", unique_temp_suffix()));

        let res = async {
            self.download_file(
                &format!("{base_url}{FFMPEG_ASSET}"),
                &zip_path,
                title,
                expected_hash.as_deref(),
                false,
                on_progress,
                on_log,
                cancel,
            )
            .await?;

            on_progress(BootstrapProgress {
                title: title.to_string(),
                detail: "解壓縮中，請稍候…".to_string(),
                fraction: 1.0,
                indeterminate: true,
            });

            let zip_clone = zip_path.clone();
            let bin_clone = paths.bin_dir.clone();
            let cancel_clone = cancel.clone();
            tokio::task::spawn_blocking(move || {
                extract_executables_atomically(
                    &zip_clone,
                    &bin_clone,
                    &["ffmpeg.exe", "ffprobe.exe"],
                    &cancel_clone,
                )
            })
            .await
            .map_err(|e| format!("解壓工作異常：{e}"))??;

            Ok(())
        }
        .await;

        let _ = fs::remove_file(&zip_path);
        res
    }

    async fn install_deno<P, L>(
        &self,
        paths: &AppPaths,
        on_progress: &P,
        on_log: &L,
        cancel: &CancellationToken,
    ) -> Result<(), String>
    where
        P: Fn(BootstrapProgress) + Send + Sync,
        L: Fn(String) + Send + Sync,
    {
        let title = "首次使用，正在準備元件 (3/3)  deno";
        let tag = self.try_resolve_latest_tag(DENO_REPO, on_log, cancel).await?;
        let base_url = build_release_download_base_url(DENO_REPO, tag.as_deref());

        let expected_hash = self
            .try_fetch_checksum(
                &format!("{base_url}{DENO_ASSET}.sha256sum"),
                DENO_ASSET,
                on_log,
                cancel,
            )
            .await?;

        let zip_path =
            std::env::temp_dir().join(format!("ytd_deno_{}.zip", unique_temp_suffix()));

        let res = async {
            self.download_file(
                &format!("{base_url}{DENO_ASSET}"),
                &zip_path,
                title,
                expected_hash.as_deref(),
                false,
                on_progress,
                on_log,
                cancel,
            )
            .await?;

            on_progress(BootstrapProgress {
                title: title.to_string(),
                detail: "解壓縮中，請稍候…".to_string(),
                fraction: 1.0,
                indeterminate: true,
            });

            let zip_clone = zip_path.clone();
            let bin_clone = paths.bin_dir.clone();
            let cancel_clone = cancel.clone();
            tokio::task::spawn_blocking(move || {
                extract_executables_atomically(
                    &zip_clone,
                    &bin_clone,
                    &["deno.exe"],
                    &cancel_clone,
                )
            })
            .await
            .map_err(|e| format!("解壓工作異常：{e}"))??;

            Ok(())
        }
        .await;

        let _ = fs::remove_file(&zip_path);
        res
    }

    async fn try_resolve_latest_tag<L>(
        &self,
        repo: &str,
        on_log: &L,
        cancel: &CancellationToken,
    ) -> Result<Option<String>, String>
    where
        L: Fn(String) + Send + Sync,
    {
        if cancel.is_cancelled() {
            return Err("已取消".to_string());
        }

        let url = format!("https://github.com/{repo}/releases/latest");
        let resp = tokio::select! {
            _ = cancel.cancelled() => return Err("已取消".to_string()),
            r = self.no_redirect_http.head(&url).send() => r,
        };

        match resp {
            Ok(r) => {
                if let Some(loc) = r.headers().get(reqwest::header::LOCATION)
                    && let Ok(loc_str) = loc.to_str()
                {
                    let marker = "/releases/tag/";
                    if let Some(idx) = loc_str.to_ascii_lowercase().find(marker) {
                        let tag = loc_str[idx + marker.len()..].trim_matches('/');
                        if !tag.is_empty() {
                            return Ok(Some(tag.to_string()));
                        }
                    }
                }
                Ok(None)
            }
            Err(e) => {
                on_log(format!(
                    "[Bootstrap] 解析 {repo} 最新版本標籤失敗，改用 latest 連結：{e}"
                ));
                Ok(None)
            }
        }
    }

    async fn try_fetch_checksum<L>(
        &self,
        checksum_url: &str,
        target_file: &str,
        on_log: &L,
        cancel: &CancellationToken,
    ) -> Result<Option<String>, String>
    where
        L: Fn(String) + Send + Sync,
    {
        for attempt in 0..2 {
            if cancel.is_cancelled() {
                return Err("已取消".to_string());
            }

            let resp = tokio::select! {
                _ = cancel.cancelled() => return Err("已取消".to_string()),
                r = self.http.get(checksum_url).send() => r,
            };

            match resp {
                Ok(r) if r.status().is_success() => {
                    let text = tokio::select! {
                        _ = cancel.cancelled() => return Err("已取消".to_string()),
                        t = r.text() => t,
                    };
                    match text {
                        Ok(content) => {
                            let parsed = parse_sha256_sum(&content, target_file);
                            if parsed.is_some() {
                                on_log(format!(
                                    "[Bootstrap] 已取得 {target_file} SHA-256 校驗值。"
                                ));
                                return Ok(parsed);
                            }
                            on_log(format!(
                                "[Bootstrap 警告] 校驗檔內未找到 {target_file}，將略過 SHA-256 雜湊比對。"
                            ));
                            return Ok(None);
                        }
                        Err(e) if attempt == 0 => {
                            on_log(format!(
                                "[Bootstrap] 讀取校驗檔失敗，1 秒後重試：{e}"
                            ));
                        }
                        Err(e) => {
                            on_log(format!(
                                "[Bootstrap 警告] 讀取校驗檔失敗，將略過 SHA-256 比對（仍會檢查檔案完整性／PE 標頭）：{e}"
                            ));
                            return Ok(None);
                        }
                    }
                }
                Ok(r) if r.status().is_server_error() && attempt == 0 => {
                    on_log(format!(
                        "[Bootstrap] 校驗檔伺服器暫時錯誤 ({})，1 秒後重試：{checksum_url}",
                        r.status().as_u16()
                    ));
                }
                Ok(r) => {
                    on_log(format!(
                        "[Bootstrap 警告] 未取得校驗檔 ({})，將略過 SHA-256 比對：{checksum_url}",
                        r.status().as_u16()
                    ));
                    return Ok(None);
                }
                Err(e) if attempt == 0 => {
                    on_log(format!(
                        "[Bootstrap] 連線校驗檔失敗，1 秒後重試：{e}"
                    ));
                }
                Err(e) => {
                    on_log(format!(
                        "[Bootstrap 警告] 無法取得校驗檔，將略過 SHA-256 比對（仍會檢查檔案完整性／PE 標頭）：{e}"
                    ));
                    return Ok(None);
                }
            }

            tokio::select! {
                _ = cancel.cancelled() => return Err("已取消".to_string()),
                _ = tokio::time::sleep(Duration::from_secs(1)) => {}
            }
        }

        Ok(None)
    }

    #[allow(clippy::too_many_arguments)]
    async fn download_file<P, L>(
        &self,
        url: &str,
        destination: &Path,
        title: &str,
        expected_sha256: Option<&str>,
        expect_pe_header: bool,
        on_progress: &P,
        on_log: &L,
        cancel: &CancellationToken,
    ) -> Result<(), String>
    where
        P: Fn(BootstrapProgress) + Send + Sync,
        L: Fn(String) + Send + Sync,
    {
        on_progress(BootstrapProgress {
            title: title.to_string(),
            detail: "連線中…".to_string(),
            fraction: 0.0,
            indeterminate: true,
        });

        let temp_path = destination.with_extension(format!("part.{}", unique_temp_suffix()));

        let res: Result<(), String> = async {
            let resp = tokio::select! {
                _ = cancel.cancelled() => return Err("已取消".to_string()),
                r = self.http.get(url).send() => r.map_err(|e| format!("下載連線失敗：{e}"))?,
            };

            if !resp.status().is_success() {
                return Err(format!("伺服器回傳錯誤狀態碼：{}", resp.status()));
            }

            let total_bytes = resp.content_length();
            let mut stream = resp.bytes_stream();
            let mut file = tokio::fs::File::create(&temp_path)
                .await
                .map_err(|e| format!("建立暫存檔失敗：{e}"))?;

            let mut hasher = Sha256::new();
            let mut received: u64 = 0;
            let mut last_report = Instant::now() - Duration::from_secs(1);

            while let Some(chunk_res) = tokio::select! {
                _ = cancel.cancelled() => return Err("已取消".to_string()),
                c = stream.next() => c,
            } {
                let chunk = chunk_res.map_err(|e| format!("下載串流中斷：{e}"))?;
                file.write_all(&chunk)
                    .await
                    .map_err(|e| format!("寫入檔案失敗：{e}"))?;
                hasher.update(&chunk);
                received = received.saturating_add(chunk.len() as u64);

                let finished = total_bytes.is_some_and(|t| received >= t);
                if last_report.elapsed() >= Duration::from_millis(60) || finished {
                    last_report = Instant::now();
                    let (fraction, detail, indeterminate) = match total_bytes {
                        Some(total) if total > 0 => (
                            (received as f32 / total as f32).clamp(0.0, 1.0),
                            format!("{} / {}", format_mb(received), format_mb(total)),
                            false,
                        ),
                        _ => (0.0, format_mb(received), true),
                    };
                    on_progress(BootstrapProgress {
                        title: title.to_string(),
                        detail,
                        fraction,
                        indeterminate,
                    });
                }
            }

            file.flush()
                .await
                .map_err(|e| format!("重新整理檔案緩衝失敗：{e}"))?;
            drop(file);

            if let Some(expected) = expected_sha256 {
                let digest = hasher.finalize();
                let actual = bytes_to_lower_hex(&digest);
                if !actual.eq_ignore_ascii_case(expected) {
                    return Err(format!(
                        "下載檔案雜湊校驗失敗（預期 {}…，實際 {}…）。",
                        &expected[..12.min(expected.len())],
                        &actual[..12.min(actual.len())]
                    ));
                }
                let name = destination
                    .file_name()
                    .and_then(|s| s.to_str())
                    .unwrap_or("檔案");
                on_log(format!("[Bootstrap] {name} SHA-256 校驗通過。"));
            }

            if expect_pe_header {
                validate_pe_header(&temp_path)?;
            }

            replace_file_atomically(&temp_path, destination)?;
            Ok(())
        }
        .await;

        if res.is_err() {
            let _ = fs::remove_file(&temp_path);
        }
        res
    }
}

pub fn build_release_download_base_url(repo: &str, tag: Option<&str>) -> String {
    match tag.map(str::trim).filter(|t| !t.is_empty()) {
        None => format!("https://github.com/{repo}/releases/latest/download/"),
        Some(t) => format!(
            "https://github.com/{repo}/releases/download/{}/",
            percent_encode_path_segment(t)
        ),
    }
}

fn percent_encode_path_segment(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for b in input.bytes() {
        let safe = b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~');
        if safe {
            out.push(b as char);
        } else {
            use std::fmt::Write as _;
            let _ = write!(&mut out, "%{b:02X}");
        }
    }
    out
}

pub fn parse_sha256_sum(content: &str, target_file: &str) -> Option<String> {
    for raw_line in content.lines() {
        let line = raw_line.trim();
        if line.len() < 64 {
            continue;
        }
        let mut parts = line.split_whitespace();
        let hash = parts.next()?;
        if !is_hex_sha256(hash) {
            continue;
        }

        match parts.next() {
            None => return Some(hash.to_ascii_lowercase()),
            Some(rest) => {
                let name = rest.trim_start_matches('*');
                let file_name = name.rsplit(['\\', '/']).next().unwrap_or(name);
                if file_name.eq_ignore_ascii_case(target_file) {
                    return Some(hash.to_ascii_lowercase());
                }
            }
        }
    }
    None
}

fn is_hex_sha256(candidate: &str) -> bool {
    candidate.len() == 64 && candidate.bytes().all(|b| b.is_ascii_hexdigit())
}

pub fn extract_executables_atomically(
    zip_path: &Path,
    bin_dir: &Path,
    required_files: &[&str],
    cancel: &CancellationToken,
) -> Result<(), String> {
    let file = File::open(zip_path).map_err(|e| format!("開啟壓縮檔失敗：{e}"))?;
    let mut archive = ZipArchive::new(file).map_err(|e| format!("壓縮檔格式無效：{e}"))?;
    let mut found = HashSet::<String>::new();

    for i in 0..archive.len() {
        if cancel.is_cancelled() {
            return Err("已取消".to_string());
        }

        let mut entry = archive
            .by_index(i)
            .map_err(|e| format!("讀取壓縮項目失敗：{e}"))?;
        if entry.is_dir() {
            continue;
        }

        // 僅取檔名（忽略壓縮內層目錄），天然防禦 Zip Slip 路徑穿越攻擊
        let raw_name = entry.name().to_string();
        let base_name = raw_name.rsplit(['\\', '/']).next().unwrap_or("");
        let Some(&matched) = required_files
            .iter()
            .find(|&&req| req.eq_ignore_ascii_case(base_name))
        else {
            continue;
        };

        let target_path = bin_dir.join(matched);
        let temp_path = target_path.with_extension(format!("part.{}", unique_temp_suffix()));

        let extract_res = (|| -> Result<(), String> {
            let mut out = File::create(&temp_path)
                .map_err(|e| format!("建立解壓暫存檔失敗：{e}"))?;
            std::io::copy(&mut entry, &mut out)
                .map_err(|e| format!("解壓 {matched} 失敗：{e}"))?;
            out.flush().map_err(|e| format!("寫入 {matched} 失敗：{e}"))?;
            drop(out);

            validate_pe_header(&temp_path)?;
            replace_file_atomically(&temp_path, &target_path)?;
            Ok(())
        })();

        if extract_res.is_err() {
            let _ = fs::remove_file(&temp_path);
            return extract_res;
        }

        found.insert(matched.to_ascii_lowercase());
    }

    for &required in required_files {
        if !found.contains(&required.to_ascii_lowercase()) {
            return Err(format!("壓縮檔內缺少必要元件：{required}"));
        }
    }

    Ok(())
}

pub fn validate_pe_header(exe_path: &Path) -> Result<(), String> {
    let mut file = File::open(exe_path).map_err(|e| format!("無法驗證檔案：{e}"))?;
    let mut header = [0u8; 2];
    let n = file.read(&mut header).map_err(|e| format!("無法讀取檔案標頭：{e}"))?;
    if n < 2 || header != *b"MZ" {
        let name = exe_path
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("檔案");
        return Err(format!("檔案格式無效（非有效 Windows 執行檔）：{name}"));
    }
    Ok(())
}

fn replace_file_atomically(temp_path: &Path, destination: &Path) -> Result<(), String> {
    if let Err(err) = fs::rename(temp_path, destination) {
        if destination.exists() {
            let _ = fs::remove_file(destination);
            fs::rename(temp_path, destination)
                .map_err(|e2| format!("無法替換目標檔案：{e2}（原錯誤：{err}）"))?;
        } else {
            return Err(format!("無法移動檔案至目標位置：{err}"));
        }
    }
    Ok(())
}

fn bytes_to_lower_hex(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        use std::fmt::Write as _;
        let _ = write!(&mut out, "{b:02x}");
    }
    out
}

fn format_mb(bytes: u64) -> String {
    format!("{:.1} MB", bytes as f64 / 1_048_576.0)
}

#[cfg(test)]
mod tests {
    use zip::write::SimpleFileOptions;

    use super::*;

    const FAKE_PE: &[u8] = b"MZ\x90\x00\x03\x00";

    #[test]
    fn parse_sha256_sum_handles_multi_and_single_formats() {
        let sample = "\
0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef  yt-dlp.exe
fedcba9876543210fedcba9876543210fedcba9876543210fedcba9876543210  yt-dlp_linux
";
        assert_eq!(
            Some("0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef".to_string()),
            parse_sha256_sum(sample, "yt-dlp.exe")
        );

        let single = "ABCDEF0123456789ABCDEF0123456789ABCDEF0123456789ABCDEF0123456789";
        assert_eq!(
            Some(single.to_ascii_lowercase()),
            parse_sha256_sum(single, "deno.zip")
        );
    }

    #[test]
    fn build_release_url_encodes_tag() {
        assert_eq!(
            "https://github.com/yt-dlp/yt-dlp/releases/latest/download/",
            build_release_download_base_url("yt-dlp/yt-dlp", None)
        );
        assert_eq!(
            "https://github.com/denoland/deno/releases/download/v2.5.0%2Bbuild/",
            build_release_download_base_url("denoland/deno", Some("v2.5.0+build"))
        );
    }

    #[test]
    fn extract_atomically_neutralizes_zip_slip_and_rejects_bad_pe() {
        let tmp = std::env::temp_dir().join(format!("ytd_zip_{}", unique_temp_suffix()));
        let bin_dir = tmp.join("nested").join("bin");
        fs::create_dir_all(&bin_dir).unwrap();
        let zip_path = tmp.join("bundle.zip");

        {
            let file = File::create(&zip_path).unwrap();
            let mut writer = zip::ZipWriter::new(file);
            let opts = SimpleFileOptions::default();
            writer.start_file("../../escaped/ffmpeg.exe", opts).unwrap();
            writer.write_all(FAKE_PE).unwrap();
            writer
                .start_file("ffmpeg-master/bin/ffprobe.exe", opts)
                .unwrap();
            writer.write_all(FAKE_PE).unwrap();
            writer.finish().unwrap();
        }

        let cancel = CancellationToken::new();
        extract_executables_atomically(&zip_path, &bin_dir, &["ffmpeg.exe", "ffprobe.exe"], &cancel)
            .expect("extract succeeds");

        assert!(bin_dir.join("ffmpeg.exe").is_file());
        assert!(bin_dir.join("ffprobe.exe").is_file());
        assert!(!tmp.join("escaped").exists());

        // 測試無效 PE 標頭應被拒絕
        let bad_zip = tmp.join("bad.zip");
        {
            let file = File::create(&bad_zip).unwrap();
            let mut writer = zip::ZipWriter::new(file);
            writer
                .start_file("deno.exe", SimpleFileOptions::default())
                .unwrap();
            writer.write_all(b"<html>not pe</html>").unwrap();
            writer.finish().unwrap();
        }

        let err = extract_executables_atomically(&bad_zip, &bin_dir, &["deno.exe"], &cancel)
            .unwrap_err();
        assert!(err.contains("非有效 Windows 執行檔"));
        assert!(!bin_dir.join("deno.exe").exists());

        let _ = fs::remove_dir_all(&tmp);
    }
}
