use crate::core::job::{DownloadJob, JobState};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TaskbarState {
    None,
    Indeterminate,
    /// `0..=1000` 千分比進度
    Normal(u16),
    /// `0..=1000` 千分比進度（暫停／黃條）
    Paused(u16),
    Error,
}

/// 依據目前佇列任務狀態計算 Windows 工作列圖示進度狀態（跨平台純函式）。
pub fn compute_taskbar_state(
    jobs: &[DownloadJob],
    is_updating_tool: bool,
    queue_paused: bool,
) -> TaskbarState {
    let active_jobs: Vec<&DownloadJob> = jobs.iter().filter(|j| j.is_active()).collect();
    if !active_jobs.is_empty() {
        if active_jobs.iter().all(|j| j.is_indeterminate()) {
            return TaskbarState::Indeterminate;
        }
        let sum: f32 = active_jobs.iter().map(|j| j.progress.clamp(0.0, 1.0)).sum();
        let avg = sum / active_jobs.len() as f32;
        return TaskbarState::Normal((avg * 1000.0).round().clamp(0.0, 1000.0) as u16);
    }

    if is_updating_tool {
        return TaskbarState::Indeterminate;
    }

    if jobs.iter().any(|j| j.state == JobState::Failed) {
        return TaskbarState::Error;
    }

    if queue_paused
        && jobs
            .iter()
            .any(|j| matches!(j.state, JobState::Pending | JobState::Stopped))
    {
        return TaskbarState::Paused(500);
    }

    TaskbarState::None
}

#[cfg(windows)]
mod imp {
    use std::ffi::c_void;
    use std::ptr;

    use windows_sys::Win32::Foundation::{HWND, RPC_E_CHANGED_MODE, S_FALSE, S_OK};
    use windows_sys::Win32::System::Com::{
        CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx,
        CoUninitialize,
    };
    use windows_sys::Win32::UI::Shell::{
        TBPF_ERROR, TBPF_INDETERMINATE, TBPF_NOPROGRESS, TBPF_NORMAL, TBPF_PAUSED, TBPFLAG,
        TaskbarList,
    };
    use windows_sys::core::{GUID, HRESULT};

    use super::TaskbarState;

    const IID_ITASKBARLIST3: GUID = GUID::from_u128(0xea1afb91_9e28_4b86_90e9_9e9f8a5eefaf);

    #[allow(dead_code)]
    #[repr(C)]
    struct ITaskbarList3Vtbl {
        query_interface:
            unsafe extern "system" fn(*mut ITaskbarList3, *const GUID, *mut *mut c_void) -> HRESULT,
        add_ref: unsafe extern "system" fn(*mut ITaskbarList3) -> u32,
        release: unsafe extern "system" fn(*mut ITaskbarList3) -> u32,
        hr_init: unsafe extern "system" fn(*mut ITaskbarList3) -> HRESULT,
        add_tab: unsafe extern "system" fn(*mut ITaskbarList3, HWND) -> HRESULT,
        delete_tab: unsafe extern "system" fn(*mut ITaskbarList3, HWND) -> HRESULT,
        activate_tab: unsafe extern "system" fn(*mut ITaskbarList3, HWND) -> HRESULT,
        set_active_alt: unsafe extern "system" fn(*mut ITaskbarList3, HWND) -> HRESULT,
        mark_fullscreen_window: unsafe extern "system" fn(*mut ITaskbarList3, HWND, i32) -> HRESULT,
        set_progress_value: unsafe extern "system" fn(*mut ITaskbarList3, HWND, u64, u64) -> HRESULT,
        set_progress_state: unsafe extern "system" fn(*mut ITaskbarList3, HWND, TBPFLAG) -> HRESULT,
    }

    #[repr(C)]
    struct ITaskbarList3 {
        vtbl: *const ITaskbarList3Vtbl,
    }

    pub struct TaskbarProgress {
        hwnd: HWND,
        taskbar: *mut ITaskbarList3,
        com_initialized: bool,
        last_state: TaskbarState,
    }

    impl TaskbarProgress {
        pub fn new() -> Self {
            Self {
                hwnd: ptr::null_mut(),
                taskbar: ptr::null_mut(),
                com_initialized: false,
                last_state: TaskbarState::None,
            }
        }

        pub fn attach_raw_window_id(&mut self, raw_id: u64) {
            self.hwnd = raw_id as usize as HWND;
            if self.hwnd.is_null() || !self.taskbar.is_null() {
                return;
            }

            unsafe {
                let hr_com = CoInitializeEx(ptr::null(), COINIT_APARTMENTTHREADED as u32);
                if hr_com == S_OK || hr_com == S_FALSE {
                    self.com_initialized = true;
                } else if hr_com != RPC_E_CHANGED_MODE {
                    return;
                }

                let mut obj: *mut c_void = ptr::null_mut();
                let hr = CoCreateInstance(
                    &TaskbarList,
                    ptr::null_mut(),
                    CLSCTX_INPROC_SERVER,
                    &IID_ITASKBARLIST3,
                    &mut obj,
                );
                if hr < 0 || obj.is_null() {
                    return;
                }

                let tb = obj.cast::<ITaskbarList3>();
                if ((*(*tb).vtbl).hr_init)(tb) < 0 {
                    ((*(*tb).vtbl).release)(tb);
                    return;
                }
                self.taskbar = tb;
            }
        }

        pub fn set_state(&mut self, state: TaskbarState) {
            if self.last_state == state {
                return;
            }
            self.last_state = state;
            if self.hwnd.is_null() || self.taskbar.is_null() {
                return;
            }

            unsafe {
                let vtbl = (*self.taskbar).vtbl;
                match state {
                    TaskbarState::None => {
                        let _ = ((*vtbl).set_progress_state)(self.taskbar, self.hwnd, TBPF_NOPROGRESS);
                    }
                    TaskbarState::Indeterminate => {
                        let _ = ((*vtbl).set_progress_state)(
                            self.taskbar,
                            self.hwnd,
                            TBPF_INDETERMINATE,
                        );
                    }
                    TaskbarState::Normal(permille) => {
                        let _ = ((*vtbl).set_progress_state)(self.taskbar, self.hwnd, TBPF_NORMAL);
                        let _ = ((*vtbl).set_progress_value)(
                            self.taskbar,
                            self.hwnd,
                            permille as u64,
                            1000,
                        );
                    }
                    TaskbarState::Paused(permille) => {
                        let _ = ((*vtbl).set_progress_state)(self.taskbar, self.hwnd, TBPF_PAUSED);
                        let _ = ((*vtbl).set_progress_value)(
                            self.taskbar,
                            self.hwnd,
                            permille as u64,
                            1000,
                        );
                    }
                    TaskbarState::Error => {
                        let _ = ((*vtbl).set_progress_state)(self.taskbar, self.hwnd, TBPF_ERROR);
                        let _ = ((*vtbl).set_progress_value)(self.taskbar, self.hwnd, 100, 100);
                    }
                }
            }
        }
    }

    impl Drop for TaskbarProgress {
        fn drop(&mut self) {
            unsafe {
                if !self.taskbar.is_null() {
                    ((*(*self.taskbar).vtbl).release)(self.taskbar);
                    self.taskbar = ptr::null_mut();
                }
                if self.com_initialized {
                    CoUninitialize();
                    self.com_initialized = false;
                }
            }
        }
    }
}

#[cfg(not(windows))]
mod imp {
    use super::TaskbarState;

    pub struct TaskbarProgress {
        last_state: TaskbarState,
    }

    impl TaskbarProgress {
        pub fn new() -> Self {
            Self {
                last_state: TaskbarState::None,
            }
        }

        pub fn attach_raw_window_id(&mut self, _raw_id: u64) {}

        pub fn set_state(&mut self, state: TaskbarState) {
            self.last_state = state;
        }
    }
}

pub use imp::TaskbarProgress;

impl Default for TaskbarProgress {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;
    use crate::core::job::JobConfig;
    use crate::core::settings::{MediaFormat, QualityPresets};

    fn sample_job(state: JobState, progress: f32) -> DownloadJob {
        let mut job = DownloadJob::new(JobConfig {
            url: "https://youtu.be/abc".to_string(),
            output_directory: PathBuf::from(r"D:\Downloads"),
            format: MediaFormat::Mp4,
            quality_label: "1080p".to_string(),
            max_video_height: 1080,
            audio_bitrate: "0".to_string(),
            compat_mode: false,
            download_playlist: false,
            embed_subtitles: false,
            include_auto_subtitles: false,
            keep_external_subtitles: false,
            cookies_source: QualityPresets::COOKIES_NONE.to_string(),
            cookies_file_path: String::new(),
            proxy: String::new(),
            rate_limit: QualityPresets::RATE_LIMIT_NONE.to_string(),
            clip_section: None,
        });
        job.state = state;
        job.progress = progress;
        job.status_text = if progress > 0.01 {
            format!("{}%", (progress * 100.0) as u32)
        } else {
            "解析中…".to_string()
        };
        job
    }

    #[test]
    fn computes_expected_taskbar_states() {
        assert_eq!(TaskbarState::None, compute_taskbar_state(&[], false, false));
        assert_eq!(
            TaskbarState::Indeterminate,
            compute_taskbar_state(&[], true, false)
        );
        assert_eq!(
            TaskbarState::Indeterminate,
            compute_taskbar_state(&[sample_job(JobState::Downloading, 0.0)], false, false)
        );
        assert_eq!(
            TaskbarState::Normal(500),
            compute_taskbar_state(
                &[
                    sample_job(JobState::Downloading, 0.4),
                    sample_job(JobState::Downloading, 0.6),
                ],
                false,
                false
            )
        );
        assert_eq!(
            TaskbarState::Error,
            compute_taskbar_state(&[sample_job(JobState::Failed, 0.0)], false, false)
        );
        assert_eq!(
            TaskbarState::Paused(500),
            compute_taskbar_state(&[sample_job(JobState::Stopped, 0.2)], false, true)
        );
        assert_eq!(
            TaskbarState::None,
            compute_taskbar_state(&[sample_job(JobState::Completed, 1.0)], false, false)
        );
    }
}
