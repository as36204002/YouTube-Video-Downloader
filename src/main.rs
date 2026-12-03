#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod core;
mod ui;

use iced::{Font, Point, Size, window};

use crate::core::log_buffer::LogBuffer;
use crate::core::paths::AppPaths;
use crate::core::process_job::{
    SingleInstanceGuard, compute_instance_mutex_name, show_already_running_dialog,
};
use crate::core::settings::SettingsStore;
use crate::ui::app::App;

const DEFAULT_WIDTH: f32 = 980.0;
const DEFAULT_HEIGHT: f32 = 680.0;
const MIN_WIDTH: f32 = 820.0;
const MIN_HEIGHT: f32 = 580.0;

fn main() -> iced::Result {
    let paths = AppPaths::from_current_exe();

    // 同資料夾單一執行個體保護（允許不同目錄各開獨立免安裝副本）
    let mutex_name = compute_instance_mutex_name(&paths.app_dir);
    let Some(_instance_guard) = SingleInstanceGuard::try_acquire(&mutex_name) else {
        show_already_running_dialog();
        return Ok(());
    };

    let log = LogBuffer::new(3_000);
    let log_for_load = log.clone();
    let settings = SettingsStore::load(&paths.settings_path, &paths.default_download_dir, |err| {
        log_for_load.append(&format!("[設定警告] {err}"));
    });

    let width = settings
        .window_width
        .map(|w| (w as f32).clamp(MIN_WIDTH, 3840.0))
        .unwrap_or(DEFAULT_WIDTH);
    let height = settings
        .window_height
        .map(|h| (h as f32).clamp(MIN_HEIGHT, 2160.0))
        .unwrap_or(DEFAULT_HEIGHT);

    let position = match (settings.window_x, settings.window_y) {
        (Some(x), Some(y)) if (-10_000..=16_000).contains(&x) && (-10_000..=16_000).contains(&y) => {
            window::Position::Specific(Point::new(x as f32, y as f32))
        }
        _ => window::Position::Centered,
    };

    let app_icon = window::icon::from_file_data(include_bytes!("../app.ico"), None).ok();

    let window_settings = window::Settings {
        size: Size::new(width, height),
        min_size: Some(Size::new(MIN_WIDTH, MIN_HEIGHT)),
        position,
        icon: app_icon,
        exit_on_close_request: false,
        ..Default::default()
    };

    #[cfg(target_os = "windows")]
    let default_font = Font::with_name("Microsoft JhengHei UI");
    #[cfg(not(target_os = "windows"))]
    let default_font = Font::DEFAULT;

    let app_paths = paths.clone();
    let app_settings = settings.clone();
    let app_log = log.clone();

    iced::application(
        move || App::boot(app_paths.clone(), app_settings.clone(), app_log.clone()),
        App::update,
        App::view,
    )
    .title(App::title)
    .subscription(App::subscription)
    .theme(App::theme)
    .window(window_settings)
    .default_font(default_font)
    .antialiasing(true)
    .run()
}
