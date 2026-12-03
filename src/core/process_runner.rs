use std::path::Path;
use std::process::Stdio;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::process::Command;
use tokio_util::sync::CancellationToken;

use crate::core::process_job::ProcessJobObject;

#[derive(Debug, Clone)]
pub struct ProcessCaptureResult {
    pub exit_code: i32,
    pub combined_output: String,
}

/// 統一管理外部工具（yt-dlp）的非同步串流執行：
/// 強制 UTF-8（PYTHONUTF8=1）、前置 `bin/` 到 PATH、並行讀取 stdout/stderr、並掛載 Win32 Job Object。
pub async fn run_streaming<F>(
    executable: &Path,
    args: &[String],
    bin_dir: &Path,
    on_line: F,
    cancel: CancellationToken,
    use_job_object: bool,
) -> Result<i32, String>
where
    F: Fn(String) + Send + Sync + 'static,
{
    if cancel.is_cancelled() {
        return Ok(-1);
    }

    let mut cmd = Command::new(executable);
    cmd.args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .env("PYTHONUTF8", "1")
        .env("PYTHONIOENCODING", "utf-8");

    let sep = if cfg!(windows) { ";" } else { ":" };
    let existing_path = std::env::var("PATH").unwrap_or_default();
    let new_path = if existing_path.is_empty() {
        bin_dir.to_string_lossy().to_string()
    } else {
        format!("{}{sep}{existing_path}", bin_dir.to_string_lossy())
    };
    cmd.env("PATH", new_path);

    #[cfg(windows)]
    {
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }

    let mut child = cmd
        .spawn()
        .map_err(|e| format!("無法啟動外部程式 {}：{e}", executable.display()))?;

    let job_object = if use_job_object {
        let job = ProcessJobObject::new();
        #[cfg(windows)]
        if let Some(raw) = child.raw_handle() {
            let _ = job.try_assign_raw_handle(raw);
        }
        Some(Arc::new(job))
    } else {
        None
    };

    let stdout = child.stdout.take();
    let stderr = child.stderr.take();
    let on_line = Arc::new(on_line);

    let out_task = {
        let cb = Arc::clone(&on_line);
        tokio::spawn(async move {
            if let Some(out) = stdout {
                let mut reader = BufReader::new(out).lines();
                while let Ok(Some(line)) = reader.next_line().await {
                    cb(line);
                }
            }
        })
    };

    let err_task = {
        let cb = Arc::clone(&on_line);
        tokio::spawn(async move {
            if let Some(err) = stderr {
                let mut reader = BufReader::new(err).lines();
                while let Ok(Some(line)) = reader.next_line().await {
                    cb(line);
                }
            }
        })
    };

    let exit_code = tokio::select! {
        status = child.wait() => {
            status.ok().and_then(|s| s.code()).unwrap_or(-1)
        }
        _ = cancel.cancelled() => {
            if let Some(job) = &job_object {
                job.terminate(1);
            }
            let _ = child.start_kill();
            let _ = tokio::time::timeout(Duration::from_secs(3), child.wait()).await;
            -1
        }
    };

    if cancel.is_cancelled() {
        let _ = tokio::time::timeout(Duration::from_millis(1500), async {
            let _ = out_task.await;
            let _ = err_task.await;
        })
        .await;
    } else {
        let _ = out_task.await;
        let _ = err_task.await;
    }

    drop(job_object);
    Ok(exit_code)
}

pub async fn run_capture(
    executable: &Path,
    args: &[String],
    bin_dir: &Path,
    cancel: CancellationToken,
    use_job_object: bool,
) -> Result<ProcessCaptureResult, String> {
    let lines = Arc::new(Mutex::new(Vec::<String>::new()));
    let lines_cb = Arc::clone(&lines);

    let exit_code = run_streaming(
        executable,
        args,
        bin_dir,
        move |line| {
            let mut guard = lines_cb.lock().unwrap_or_else(|e| e.into_inner());
            guard.push(line);
        },
        cancel,
        use_job_object,
    )
    .await?;

    let combined_output = lines
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .join("\n")
        .trim()
        .to_string();

    Ok(ProcessCaptureResult {
        exit_code,
        combined_output,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn pre_cancelled_token_returns_without_starting_process() {
        let cancel = CancellationToken::new();
        cancel.cancel();

        let code = run_streaming(
            Path::new("non-existent-binary-should-never-start.exe"),
            &["--version".to_string()],
            &std::env::temp_dir(),
            |_| panic!("should not emit output"),
            cancel,
            false,
        )
        .await
        .expect("returns Ok(-1)");

        assert_eq!(-1, code);
    }
}
