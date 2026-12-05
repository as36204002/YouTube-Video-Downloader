use std::io::{BufRead, BufReader, Read};
use std::path::Path;
use std::process::Stdio;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use tokio::process::Command;
use tokio_util::sync::CancellationToken;

use crate::core::process_job::ProcessJobObject;

#[derive(Debug, Clone)]
pub struct ProcessCaptureResult {
    pub exit_code: i32,
    pub combined_output: String,
}

/// 統一管理外部工具（yt-dlp）的非同步串流執行：
/// 使用標準匿名管線（`std::io::pipe`，Windows 上即原生 `CreatePipe`）搭配原始位元組逐行讀取，
/// 避免 `yt-dlp.exe`（PyInstaller）輸出非 UTF-8 系統字碼頁（如 CP950/GBK）時中斷管線造成 `[Errno 22] Invalid argument`；
/// 同時前置 `bin/` 到 PATH、並行讀取 stdout/stderr、並掛載 Win32 Job Object。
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

    let (stdout_reader, stdout_writer) =
        std::io::pipe().map_err(|e| format!("無法建立標準輸出管線：{e}"))?;
    let (stderr_reader, stderr_writer) =
        std::io::pipe().map_err(|e| format!("無法建立標準錯誤管線：{e}"))?;

    let mut cmd = Command::new(executable);
    cmd.args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::from(stdout_writer))
        .stderr(Stdio::from(stderr_writer))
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

    // 立即釋放父行程中由 Command 持有的寫入端複本，確保子行程結束時讀取端能正常收到 EOF
    drop(cmd);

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

    let on_line = Arc::new(on_line);

    let out_task = {
        let cb = Arc::clone(&on_line);
        tokio::task::spawn_blocking(move || read_pipe_lines(stdout_reader, |line| cb(line)))
    };

    let err_task = {
        let cb = Arc::clone(&on_line);
        tokio::task::spawn_blocking(move || read_pipe_lines(stderr_reader, |line| cb(line)))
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

/// 以原始位元組逐行讀取子行程輸出，絕不因非 UTF-8 位元組（例如 Windows CP950/GBK）提早關閉管線。
fn read_pipe_lines<R, F>(reader: R, mut cb: F)
where
    R: Read,
    F: FnMut(String),
{
    let mut buf_reader = BufReader::new(reader);
    let mut raw = Vec::with_capacity(256);
    loop {
        raw.clear();
        match buf_reader.read_until(b'\n', &mut raw) {
            Ok(0) => break,
            Ok(_) => cb(decode_line_bytes(&raw)),
            Err(err) if err.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(_) => break,
        }
    }
}

fn trim_line_endings(mut bytes: &[u8]) -> &[u8] {
    while let Some(&last) = bytes.last() {
        if last == b'\n' || last == b'\r' {
            bytes = &bytes[..bytes.len() - 1];
        } else {
            break;
        }
    }
    bytes
}

/// 優先以 UTF-8 解碼；若遇到非 UTF-8（Windows PyInstaller/CRT 輸出系統字碼頁如 CP950/GBK），
/// 在 Windows 上以系統 ANSI 字碼頁（`CP_ACP`）轉回正確 Unicode，其他情況則安全降級為 lossy UTF-8。
fn decode_line_bytes(raw: &[u8]) -> String {
    let trimmed = trim_line_endings(raw);
    if trimmed.is_empty() {
        return String::new();
    }
    if let Ok(s) = std::str::from_utf8(trimmed) {
        return s.to_string();
    }
    #[cfg(windows)]
    if let Some(decoded) = decode_windows_ansi(trimmed) {
        return decoded;
    }
    String::from_utf8_lossy(trimmed).into_owned()
}

#[cfg(windows)]
fn decode_windows_ansi(bytes: &[u8]) -> Option<String> {
    use windows_sys::Win32::Globalization::{CP_ACP, MultiByteToWideChar};

    let len = i32::try_from(bytes.len()).ok()?;
    if len == 0 {
        return Some(String::new());
    }

    let needed = unsafe {
        MultiByteToWideChar(CP_ACP, 0, bytes.as_ptr(), len, std::ptr::null_mut(), 0)
    };
    if needed <= 0 {
        return None;
    }

    let mut wide = vec![0u16; needed as usize];
    let written = unsafe {
        MultiByteToWideChar(
            CP_ACP,
            0,
            bytes.as_ptr(),
            len,
            wide.as_mut_ptr(),
            needed,
        )
    };
    if written <= 0 {
        return None;
    }

    wide.truncate(written as usize);
    Some(String::from_utf16_lossy(&wide))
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
    use std::io::Write;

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

    #[test]
    fn read_pipe_lines_does_not_abort_or_close_pipe_on_non_utf8_bytes() {
        let (reader, mut writer) = std::io::pipe().expect("create anonymous pipe");

        let producer = std::thread::spawn(move || {
            // 模擬 Windows CP950/Big5 輸出（例如 Bilibili 的「高清 1080P」）後再繼續寫入後續行；
            // 讀取端絕不可關閉管線，否則下一次 write_all / flush 會失敗。
            writer
                .write_all(b"[BiliBili] Format(s) \xb0\xaa\xb2M 1080P are missing\r\n")
                .expect("write non-utf8 line");
            writer.flush().expect("flush after non-utf8 line");
            writer
                .write_all(b"__YTD_TITLE__:\"\\u4e2d\\u6587\"\r\n")
                .expect("write subsequent utf8 line without broken pipe");
            writer.flush().expect("flush second line");
            writer
                .write_all(b"[download] 100% of 12.34MiB")
                .expect("write final line without trailing newline");
        });

        let mut received = Vec::new();
        read_pipe_lines(reader, |line| received.push(line));
        producer.join().expect("producer completed cleanly");

        assert_eq!(3, received.len());
        assert!(received[0].starts_with("[BiliBili] Format(s) "));
        assert!(received[0].ends_with(" 1080P are missing"));
        assert_eq!(r#"__YTD_TITLE__:"\u4e2d\u6587""#, received[1]);
        assert_eq!("[download] 100% of 12.34MiB", received[2]);
    }

    #[test]
    fn decode_line_bytes_strips_crlf_and_preserves_utf8() {
        assert_eq!(
            "中文標題 1080p",
            decode_line_bytes("中文標題 1080p\r\n".as_bytes())
        );
        assert_eq!("", decode_line_bytes(b"\r\n"));
    }
}
