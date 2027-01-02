pub mod app_updater;
pub mod bootstrapper;
pub mod command_builder;
pub mod job;
pub mod log_buffer;
pub mod output_parser;
pub mod paths;
pub mod process_job;
pub mod process_runner;
pub mod queue_store;
pub mod settings;
pub mod shell_launcher;
pub mod taskbar;
pub mod updater;
pub mod url_extractor;

pub const APP_VERSION: &str = env!("CARGO_PKG_VERSION");

pub fn user_agent() -> String {
    format!("Mozilla/5.0 YT-Downloader/{APP_VERSION}")
}

pub fn unique_temp_suffix() -> String {
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::time::{SystemTime, UNIX_EPOCH};

    static COUNTER: AtomicU64 = AtomicU64::new(1);
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(0);
    let seq = COUNTER.fetch_add(1, Ordering::Relaxed);
    format!("{:x}-{:x}-{:x}", std::process::id(), nanos, seq)
}
