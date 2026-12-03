use std::path::Path;

use sha2::{Digest, Sha256};

/// 依免安裝資料夾路徑產生單實例 Mutex 名稱，避免同資料夾多開造成 `bin/` 與 `settings.ini` 衝突。
pub fn compute_instance_mutex_name(app_dir: &Path) -> String {
    let normalized = app_dir.to_string_lossy().to_uppercase();
    let hash = Sha256::digest(normalized.as_bytes());
    let mut hex = String::with_capacity(16);
    for b in &hash[..8] {
        use std::fmt::Write as _;
        let _ = write!(&mut hex, "{b:02X}");
    }
    format!("Local\\YtDownloader_{hex}")
}

#[cfg(windows)]
mod imp {
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;
    use std::os::windows::io::RawHandle;

    use windows_sys::Win32::Foundation::{CloseHandle, ERROR_ALREADY_EXISTS, GetLastError, HANDLE};
    use windows_sys::Win32::System::JobObjects::{
        AssignProcessToJobObject, CreateJobObjectW, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
        JOBOBJECT_EXTENDED_LIMIT_INFORMATION, JobObjectExtendedLimitInformation,
        SetInformationJobObject, TerminateJobObject,
    };
    use windows_sys::Win32::System::Threading::CreateMutexW;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        MB_ICONINFORMATION, MB_OK, MessageBoxW,
    };

    fn to_wide_null(s: &str) -> Vec<u16> {
        OsStr::new(s)
            .encode_wide()
            .chain(std::iter::once(0))
            .collect()
    }

    pub struct SingleInstanceGuard {
        handle: HANDLE,
    }

    unsafe impl Send for SingleInstanceGuard {}
    unsafe impl Sync for SingleInstanceGuard {}

    impl SingleInstanceGuard {
        pub fn try_acquire(mutex_name: &str) -> Option<Self> {
            let wide = to_wide_null(mutex_name);
            unsafe {
                let handle = CreateMutexW(std::ptr::null(), 1, wide.as_ptr());
                if handle.is_null() {
                    return Some(Self {
                        handle: std::ptr::null_mut(),
                    });
                }
                if GetLastError() == ERROR_ALREADY_EXISTS {
                    CloseHandle(handle);
                    return None;
                }
                Some(Self { handle })
            }
        }
    }

    impl Drop for SingleInstanceGuard {
        fn drop(&mut self) {
            if !self.handle.is_null() {
                unsafe {
                    CloseHandle(self.handle);
                }
                self.handle = std::ptr::null_mut();
            }
        }
    }

    pub fn show_already_running_dialog() {
        let text = to_wide_null("YT 下載器已在此資料夾執行中。");
        let title = to_wide_null("YT 下載器");
        unsafe {
            MessageBoxW(
                std::ptr::null_mut(),
                text.as_ptr(),
                title.as_ptr(),
                MB_OK | MB_ICONINFORMATION,
            );
        }
    }

    /// 封裝 Win32 Job Object（`KILL_ON_JOB_CLOSE`），確保取消或主程式結束時完整終止子行程樹。
    pub struct ProcessJobObject {
        handle: HANDLE,
    }

    unsafe impl Send for ProcessJobObject {}
    unsafe impl Sync for ProcessJobObject {}

    impl ProcessJobObject {
        pub fn new() -> Self {
            unsafe {
                let handle = CreateJobObjectW(std::ptr::null(), std::ptr::null());
                if handle.is_null() {
                    return Self {
                        handle: std::ptr::null_mut(),
                    };
                }

                let mut info: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = std::mem::zeroed();
                info.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;

                let ok = SetInformationJobObject(
                    handle,
                    JobObjectExtendedLimitInformation,
                    (&raw const info).cast(),
                    std::mem::size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32,
                );
                if ok == 0 {
                    CloseHandle(handle);
                    return Self {
                        handle: std::ptr::null_mut(),
                    };
                }

                Self { handle }
            }
        }

        #[cfg(test)]
        pub fn is_valid(&self) -> bool {
            !self.handle.is_null()
        }

        pub fn try_assign_raw_handle(&self, process_handle: RawHandle) -> bool {
            if self.handle.is_null() || process_handle.is_null() {
                return false;
            }
            unsafe { AssignProcessToJobObject(self.handle, process_handle) != 0 }
        }

        pub fn terminate(&self, exit_code: u32) {
            if !self.handle.is_null() {
                unsafe {
                    TerminateJobObject(self.handle, exit_code);
                }
            }
        }
    }

    impl Drop for ProcessJobObject {
        fn drop(&mut self) {
            if !self.handle.is_null() {
                unsafe {
                    CloseHandle(self.handle);
                }
                self.handle = std::ptr::null_mut();
            }
        }
    }
}

#[cfg(not(windows))]
mod imp {
    pub struct SingleInstanceGuard;

    impl SingleInstanceGuard {
        pub fn try_acquire(_mutex_name: &str) -> Option<Self> {
            Some(Self)
        }
    }

    pub fn show_already_running_dialog() {}

    pub struct ProcessJobObject;

    impl ProcessJobObject {
        pub fn new() -> Self {
            Self
        }

        #[allow(dead_code)]
        pub fn is_valid(&self) -> bool {
            false
        }

        pub fn terminate(&self, _exit_code: u32) {}
    }
}

pub use imp::{ProcessJobObject, SingleInstanceGuard, show_already_running_dialog};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mutex_name_is_case_insensitive_and_fixed_length() {
        let a = compute_instance_mutex_name(Path::new(r"D:\Tools\YT-Downloader"));
        let b = compute_instance_mutex_name(Path::new(r"d:\tools\yt-downloader"));
        assert_eq!(a, b);
        assert!(a.starts_with("Local\\YtDownloader_"));
        assert_eq!("Local\\YtDownloader_".len() + 16, a.len());
    }

    #[cfg(windows)]
    #[test]
    fn win32_job_object_is_valid_and_terminates_child() {
        use std::os::windows::io::AsRawHandle;
        use std::os::windows::process::CommandExt;
        use std::process::Command;

        const CREATE_NO_WINDOW: u32 = 0x0800_0000;

        let job = ProcessJobObject::new();
        assert!(job.is_valid());

        let mut child = Command::new("cmd.exe")
            .args(["/c", "ping", "-n", "30", "127.0.0.1", ">nul"])
            .creation_flags(CREATE_NO_WINDOW)
            .spawn()
            .expect("spawn cmd");

        assert!(job.try_assign_raw_handle(child.as_raw_handle()));
        job.terminate(1);
        let status = child.wait().expect("wait child");
        assert!(!status.success());
    }
}
