use std::fs::File;
use std::future::Future;
use std::path::Path;
use std::time::{Duration, Instant};

use tokio_util::sync::CancellationToken;

use crate::core::paths::AppPaths;
use crate::core::process_runner::{self, ProcessCaptureResult};

#[derive(Debug, Clone)]
pub struct ToolUpdateResult {
    pub succeeded: bool,
    pub exit_code: i32,
    pub output: String,
    pub cancelled: bool,
}

/// 執行 `yt-dlp -U` 自我更新（不掛載 Job Object），回報明確成功與取消狀態，並在實際替換時輪詢執行檔解除鎖定。
pub async fn update_yt_dlp(
    paths: &AppPaths,
    cancel: CancellationToken,
) -> Result<ToolUpdateResult, String> {
    update_yt_dlp_core(
        &paths.yt_dlp_path,
        &paths.bin_dir,
        |exe, args, bin, ct, use_job| {
            let exe = exe.to_path_buf();
            let args = args.to_vec();
            let bin = bin.to_path_buf();
            async move { process_runner::run_capture(&exe, &args, &bin, ct, use_job).await }
        },
        |exe, ct| {
            let exe = exe.to_path_buf();
            async move { wait_for_executable_ready(&exe, ct, 400, 12_000, 250).await }
        },
        cancel,
    )
    .await
}

pub async fn update_yt_dlp_core<RunFn, RunFut, WaitFn, WaitFut>(
    yt_dlp_path: &Path,
    bin_dir: &Path,
    run_capture: RunFn,
    wait_for_ready: WaitFn,
    cancel: CancellationToken,
) -> Result<ToolUpdateResult, String>
where
    RunFn: FnOnce(&Path, &[String], &Path, CancellationToken, bool) -> RunFut,
    RunFut: Future<Output = Result<ProcessCaptureResult, String>>,
    WaitFn: FnOnce(&Path, CancellationToken) -> WaitFut,
    WaitFut: Future<Output = Result<(), ()>>,
{
    if cancel.is_cancelled() {
        return Ok(ToolUpdateResult {
            succeeded: false,
            exit_code: -1,
            output: String::new(),
            cancelled: true,
        });
    }

    let args = vec!["-U".to_string()];
    let res = run_capture(yt_dlp_path, &args, bin_dir, cancel.clone(), false).await?;

    if cancel.is_cancelled() {
        return Ok(ToolUpdateResult {
            succeeded: false,
            exit_code: res.exit_code,
            output: res.combined_output,
            cancelled: true,
        });
    }

    let succeeded = res.exit_code == 0;
    let already_latest = res
        .combined_output
        .to_ascii_lowercase()
        .contains("is up to date");

    if succeeded && !already_latest && wait_for_ready(yt_dlp_path, cancel.clone()).await.is_err() {
        return Ok(ToolUpdateResult {
            succeeded: false,
            exit_code: res.exit_code,
            output: res.combined_output,
            cancelled: true,
        });
    }

    let display_output = if res.combined_output.trim().is_empty() {
        format!("更新程序已結束（代碼 {}）", res.exit_code)
    } else {
        res.combined_output
    };

    Ok(ToolUpdateResult {
        succeeded,
        exit_code: res.exit_code,
        output: display_output,
        cancelled: false,
    })
}

pub async fn wait_for_executable_ready(
    exe_path: &Path,
    cancel: CancellationToken,
    initial_delay_ms: u64,
    timeout_ms: u64,
    poll_interval_ms: u64,
) -> Result<(), ()> {
    if initial_delay_ms > 0 {
        tokio::select! {
            _ = cancel.cancelled() => return Err(()),
            _ = tokio::time::sleep(Duration::from_millis(initial_delay_ms)) => {}
        }
    }

    let deadline = Instant::now() + Duration::from_millis(timeout_ms);
    while Instant::now() < deadline {
        if cancel.is_cancelled() {
            return Err(());
        }
        if can_open_non_empty(exe_path) {
            return Ok(());
        }
        tokio::select! {
            _ = cancel.cancelled() => return Err(()),
            _ = tokio::time::sleep(Duration::from_millis(poll_interval_ms)) => {}
        }
    }
    Ok(())
}

fn can_open_non_empty(path: &Path) -> bool {
    File::open(path)
        .and_then(|f| f.metadata())
        .map(|m| m.len() > 0)
        .unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, Ordering};

    use super::*;
    use crate::core::unique_temp_suffix;

    #[tokio::test]
    async fn up_to_date_succeeds_and_skips_wait() {
        let waited = Arc::new(AtomicBool::new(false));
        let w2 = Arc::clone(&waited);
        let res = update_yt_dlp_core(
            Path::new("yt-dlp.exe"),
            Path::new("bin"),
            |_, args, _, _, use_job| {
                assert_eq!(vec!["-U"], args);
                assert!(!use_job);
                async {
                    Ok(ProcessCaptureResult {
                        exit_code: 0,
                        combined_output: "yt-dlp is up to date".to_string(),
                    })
                }
            },
            move |_, _| {
                w2.store(true, Ordering::SeqCst);
                async { Ok(()) }
            },
            CancellationToken::new(),
        )
        .await
        .unwrap();

        assert!(res.succeeded);
        assert!(!res.cancelled);
        assert!(!waited.load(Ordering::SeqCst));
    }

    #[tokio::test]
    async fn failure_skips_wait_and_reports_non_zero() {
        let waited = Arc::new(AtomicBool::new(false));
        let w2 = Arc::clone(&waited);
        let res = update_yt_dlp_core(
            Path::new("yt-dlp.exe"),
            Path::new("bin"),
            |_, _, _, _, _| async {
                Ok(ProcessCaptureResult {
                    exit_code: 100,
                    combined_output: "ERROR: network".to_string(),
                })
            },
            move |_, _| {
                w2.store(true, Ordering::SeqCst);
                async { Ok(()) }
            },
            CancellationToken::new(),
        )
        .await
        .unwrap();

        assert!(!res.succeeded);
        assert_eq!(100, res.exit_code);
        assert!(!waited.load(Ordering::SeqCst));
    }

    #[tokio::test]
    async fn cancel_during_run_marks_cancelled_and_skips_wait() {
        let cancel = CancellationToken::new();
        let c2 = cancel.clone();
        let waited = Arc::new(AtomicBool::new(false));
        let w2 = Arc::clone(&waited);

        let res = update_yt_dlp_core(
            Path::new("yt-dlp.exe"),
            Path::new("bin"),
            move |_, _, _, _, _| {
                c2.cancel();
                async {
                    Ok(ProcessCaptureResult {
                        exit_code: -1,
                        combined_output: String::new(),
                    })
                }
            },
            move |_, _| {
                w2.store(true, Ordering::SeqCst);
                async { Ok(()) }
            },
            cancel,
        )
        .await
        .unwrap();

        assert!(res.cancelled);
        assert!(!res.succeeded);
        assert!(!waited.load(Ordering::SeqCst));
    }

    #[tokio::test]
    async fn wait_for_ready_waits_until_file_appears() {
        let tmp = std::env::temp_dir().join(format!("ytd_upd_{}", unique_temp_suffix()));
        std::fs::create_dir_all(&tmp).unwrap();
        let exe = tmp.join("yt-dlp.exe");
        let exe_writer = exe.clone();

        tokio::spawn(async move {
            tokio::time::sleep(Duration::from_millis(30)).await;
            let _ = std::fs::write(exe_writer, b"MZ\x90\x00");
        });

        let ok = wait_for_executable_ready(&exe, CancellationToken::new(), 0, 2000, 15).await;
        assert!(ok.is_ok());
        assert!(exe.is_file());
        let _ = std::fs::remove_dir_all(&tmp);
    }
}
