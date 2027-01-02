use iced::widget::{
    Column, Row, Space, column, container, mouse_area, pick_list, row, scrollable, text,
    text_input, tooltip,
};
use iced::{Alignment, Background, Border, Element, Length, Padding};

use crate::core::job::{DownloadJob, JobState, format_summary};
use crate::core::settings::{MediaFormat, QualityPresets, ThemePreference};
use crate::core::url_extractor::{VideoPlatform, detect_platform};
use crate::ui::icons;
use crate::ui::m3_theme::{FONT_MEDIUM, M3Scheme};
use crate::ui::motion::{emphasized_decelerate, shake_offset};
use crate::ui::widgets::{
    M3CircularSpinner, M3LinearProgress, m3_badge, m3_card_style, m3_danger_tonal_button,
    m3_filled_button, m3_filter_chip, m3_icon_button, m3_job_card_style, m3_menu_style,
    m3_outlined_button, m3_pick_list_style, m3_scrollable_style, m3_segmented_button,
    m3_text_button, m3_text_input_style, m3_tonal_button, m3_tooltip,
};

use super::{ActiveSheet, App, BootstrapStatus, Message, SHAKE_DURATION_SECS, truncate_chars};

impl App {
    pub(super) fn view_top_app_bar(&self, scheme: M3Scheme) -> Element<'_, Message> {
        let brand_icon = container(icons::icon(icons::DOWNLOAD, 21.0, scheme.on_primary_container))
            .center_x(Length::Fixed(38.0))
            .center_y(Length::Fixed(38.0))
            .style(move |_| container::Style {
                background: Some(Background::Color(scheme.primary_container)),
                border: Border {
                    radius: 12.0.into(),
                    ..Default::default()
                },
                ..Default::default()
            });

        let title = row![
            brand_icon,
            text("影音下載器")
                .font(FONT_MEDIUM)
                .size(19)
                .color(scheme.on_surface),
            m3_badge(
                "YouTube · Bilibili · 多平台",
                scheme.surface_container_high,
                scheme.on_surface_variant,
            ),
        ]
        .spacing(12)
        .align_y(Alignment::Center);

        let theme_icon = match self.settings.theme {
            ThemePreference::System => icons::CONTRAST,
            ThemePreference::Light => icons::LIGHT_MODE,
            ThemePreference::Dark => icons::DARK_MODE,
        };
        let theme_tip = format!("切換外觀主題（目前：{}）", self.settings.theme.label());

        let mut right_actions = Row::new().spacing(4).align_y(Alignment::Center);

        if let Some(info) = &self.available_app_update {
            let update_pill = m3_tonal_button(
                row![
                    icons::icon(icons::SYSTEM_UPDATE, 16.0, scheme.on_secondary_container),
                    text(format!("有新版 {}", info.latest_tag))
                        .font(FONT_MEDIUM)
                        .size(13.5),
                ]
                .spacing(6)
                .align_y(Alignment::Center),
                scheme,
            )
            .padding(Padding::from([6, 12]))
            .on_press(Message::OpenAppUpdateUrl);
            right_actions = right_actions
                .push(m3_tooltip(
                    update_pill,
                    "開啟 GitHub Releases 下載頁面",
                    tooltip::Position::Bottom,
                    scheme,
                ))
                .push(Space::new().width(6));
        }

        if self.is_updating_tool {
            right_actions = right_actions.push(
                container(
                    row![
                        M3CircularSpinner {
                            phase_secs: self.phase_secs,
                            color: scheme.primary,
                            size: 16.0,
                        }
                        .view(),
                        text("更新核心中…")
                            .font(FONT_MEDIUM)
                            .size(13.5)
                            .color(scheme.on_secondary_container),
                    ]
                    .spacing(7)
                    .align_y(Alignment::Center),
                )
                .padding(Padding::from([6, 12]))
                .style(move |_| container::Style {
                    background: Some(Background::Color(scheme.secondary_container)),
                    border: Border {
                        radius: 16.0.into(),
                        ..Default::default()
                    },
                    ..Default::default()
                }),
            );
            right_actions = right_actions.push(Space::new().width(6));
        }

        right_actions = right_actions
            .push(m3_tooltip(
                m3_icon_button(theme_icon, scheme, scheme.on_surface_variant, 22.0, 38.0)
                    .on_press(Message::CycleTheme),
                theme_tip,
                tooltip::Position::Bottom,
                scheme,
            ))
            .push(m3_tooltip(
                m3_icon_button(
                    icons::TERMINAL,
                    scheme,
                    scheme.on_surface_variant,
                    22.0,
                    38.0,
                )
                .on_press(Message::OpenSheet(ActiveSheet::Logs)),
                "執行記錄",
                tooltip::Position::Bottom,
                scheme,
            ))
            .push(m3_tooltip(
                m3_icon_button(
                    icons::SETTINGS,
                    scheme,
                    scheme.on_surface_variant,
                    22.0,
                    38.0,
                )
                .on_press(Message::OpenSheet(ActiveSheet::Settings)),
                "設定",
                tooltip::Position::Bottom,
                scheme,
            ));

        container(
            row![title, Space::new().width(Length::Fill), right_actions]
                .align_y(Alignment::Center)
                .width(Length::Fill),
        )
        .padding(Padding::from([12, 22]))
        .width(Length::Fill)
        .into()
    }

    pub(super) fn view_input_and_options_card(&self, scheme: M3Scheme) -> Element<'_, Message> {
        let shake_dx = self
            .input_shake_at
            .map(|t| shake_offset(t.elapsed().as_secs_f32(), SHAKE_DURATION_SECS))
            .unwrap_or(0.0);
        let is_error = self.input_shake_at.is_some();

        let url_field = text_input(
            "貼上 YouTube / Bilibili / X / Twitch / TikTok 網址或 BV 號，按 Enter 加入…",
            &self.url_input,
        )
        .on_input(Message::UrlInputChanged)
        .on_submit(Message::SubmitUrlInput)
        .padding(Padding::from([11, 16]))
        .size(15)
        .style(move |_theme, status| m3_text_input_style(scheme, status, is_error));

        let add_btn = m3_filled_button(
            row![
                icons::icon(icons::ADD, 19.0, scheme.on_primary),
                text("加入佇列").font(FONT_MEDIUM).size(15),
            ]
            .spacing(6)
            .align_y(Alignment::Center),
            scheme,
        )
        .padding(Padding::from([10, 22]))
        .on_press(Message::SubmitUrlInput);

        let left_pad = (shake_dx.max(0.0)) as u16;
        let right_pad = ((-shake_dx).max(0.0)) as u16;
        let input_row = row![
            Space::new().width(Length::Fixed(left_pad as f32)),
            url_field,
            Space::new().width(Length::Fixed(right_pad as f32)),
            add_btn,
        ]
        .spacing(10)
        .align_y(Alignment::Center);

        let format_segmented = m3_segmented_button(
            &[
                (
                    "MP4 影片",
                    self.settings.format == MediaFormat::Mp4,
                    Message::SetFormat(MediaFormat::Mp4),
                ),
                (
                    "MP3 音訊",
                    self.settings.format == MediaFormat::Mp3,
                    Message::SetFormat(MediaFormat::Mp3),
                ),
            ],
            scheme,
        );

        let quality_options: Vec<String> = match self.settings.format {
            MediaFormat::Mp4 => QualityPresets::VIDEO_LABELS
                .iter()
                .map(|s| (*s).to_string())
                .collect(),
            MediaFormat::Mp3 => QualityPresets::AUDIO_LABELS
                .iter()
                .map(|s| (*s).to_string())
                .collect(),
        };
        let selected_quality = match self.settings.format {
            MediaFormat::Mp4 => {
                let idx =
                    QualityPresets::clamp_video_index(self.settings.video_quality_index as isize);
                Some(QualityPresets::VIDEO_LABELS[idx].to_string())
            }
            MediaFormat::Mp3 => {
                let idx =
                    QualityPresets::clamp_audio_index(self.settings.audio_quality_index as isize);
                Some(QualityPresets::AUDIO_LABELS[idx].to_string())
            }
        };

        let quality_picker = pick_list(quality_options, selected_quality, Message::SetQualityLabel)
            .padding(Padding::from([8, 14]))
            .text_size(14.5)
            .width(Length::Fixed(104.0))
            .style(move |_theme, status| m3_pick_list_style(scheme, status))
            .menu_style(move |_theme| m3_menu_style(scheme));

        let compat_enabled = self.settings.format == MediaFormat::Mp4;
        let compat_chip = m3_tooltip(
            m3_filter_chip(
                "相容模式",
                self.settings.compat_mode && compat_enabled,
                compat_enabled,
                scheme,
                Message::ToggleCompatMode,
            ),
            "強制 H.264 + AAC（最高 1080p），提升各播放器相容性",
            tooltip::Position::Bottom,
            scheme,
        );
        let playlist_chip = m3_tooltip(
            m3_filter_chip(
                "清單／分P",
                self.settings.download_playlist,
                true,
                scheme,
                Message::TogglePlaylist,
            ),
            "一次下載整個播放清單或 Bilibili 多分 P 合集",
            tooltip::Position::Bottom,
            scheme,
        );
        let clip_chip = m3_tooltip(
            m3_filter_chip(
                "片段裁切",
                self.clip_enabled,
                true,
                scheme,
                Message::ToggleClipEnabled,
            ),
            "僅下載指定起訖時間範圍（需 FFmpeg）",
            tooltip::Position::Bottom,
            scheme,
        );

        let folder_label = self
            .settings
            .save_directory
            .file_name()
            .and_then(|n| n.to_str())
            .filter(|s| !s.is_empty())
            .map(ToString::to_string)
            .unwrap_or_else(|| self.settings.save_directory.to_string_lossy().to_string());

        let folder_btn = m3_tooltip(
            m3_outlined_button(
                row![
                    icons::icon(icons::FOLDER, 17.0, scheme.primary),
                    text(truncate_chars(&folder_label, 14))
                        .font(FONT_MEDIUM)
                        .size(14),
                ]
                .spacing(6)
                .align_y(Alignment::Center),
                scheme,
            )
            .on_press(Message::PickSaveFolder),
            format!("變更儲存位置（{}）", self.settings.save_directory.display()),
            tooltip::Position::Bottom,
            scheme,
        );

        let options_row = row![
            format_segmented,
            quality_picker,
            compat_chip,
            playlist_chip,
            clip_chip,
            Space::new().width(Length::Fill),
            folder_btn,
        ]
        .spacing(8)
        .align_y(Alignment::Center);

        let mut card_col = Column::new().spacing(12).push(input_row);

        // 剪貼簿自動偵測多平台影音連結輕量提示條
        if let Some(hint_url) = &self.clipboard_hint_url {
            let hint_platform = detect_platform(hint_url);
            let (raw_bg, hint_fg) = if hint_platform == VideoPlatform::YouTube {
                (scheme.secondary_container, scheme.on_secondary_container)
            } else {
                scheme.platform_badge_colors(hint_platform)
            };
            let hint_bg = M3Scheme::with_alpha(raw_bg, 0.80);
            let hint_accent = if hint_platform == VideoPlatform::YouTube {
                scheme.primary
            } else {
                hint_fg
            };
            let hint_prefix = if hint_platform == VideoPlatform::Other {
                "剪貼簿連結：".to_string()
            } else {
                format!("剪貼簿 {} 連結：", hint_platform.label())
            };

            let hint_bar = container(
                row![
                    icons::icon(icons::LINK, 17.0, hint_fg),
                    text(format!("{hint_prefix}{}", truncate_chars(hint_url, 48)))
                        .size(14)
                        .color(hint_fg),
                    Space::new().width(Length::Fill),
                    m3_text_button(
                        text("一鍵加入").font(FONT_MEDIUM).size(14),
                        scheme,
                        hint_accent,
                    )
                    .padding(Padding::from([5, 12]))
                    .on_press(Message::AcceptClipboardHint),
                    m3_tooltip(
                        m3_icon_button(icons::CLOSE, scheme, hint_fg, 17.0, 30.0)
                            .on_press(Message::DismissClipboardHint),
                        "忽略此剪貼簿連結",
                        tooltip::Position::Left,
                        scheme,
                    ),
                ]
                .spacing(8)
                .align_y(Alignment::Center),
            )
            .padding(Padding::from([7, 14]))
            .width(Length::Fill)
            .style(move |_| container::Style {
                background: Some(Background::Color(hint_bg)),
                border: Border {
                    radius: 10.0.into(),
                    ..Default::default()
                },
                ..Default::default()
            });
            card_col = card_col.push(hint_bar);
        }

        card_col = card_col.push(options_row);

        // 片段裁切起訖時間列
        if self.clip_enabled {
            let start_field = text_input("00:00", &self.clip_start_input)
                .on_input(Message::ClipStartChanged)
                .padding(Padding::from([6, 10]))
                .size(13.5)
                .width(Length::Fixed(96.0))
                .style(move |_theme, status| m3_text_input_style(scheme, status, false));

            let end_field = text_input("01:30", &self.clip_end_input)
                .on_input(Message::ClipEndChanged)
                .padding(Padding::from([6, 10]))
                .size(13.5)
                .width(Length::Fixed(96.0))
                .style(move |_theme, status| m3_text_input_style(scheme, status, false));

            let has_clip_text =
                !self.clip_start_input.is_empty() || !self.clip_end_input.is_empty();
            let mut clip_row = row![
                icons::icon(icons::CONTENT_CUT, 16.0, scheme.primary),
                text("起")
                    .font(FONT_MEDIUM)
                    .size(13.5)
                    .color(scheme.on_surface_variant),
                start_field,
                text("—").size(14).color(scheme.on_surface_variant),
                text("訖")
                    .font(FONT_MEDIUM)
                    .size(13.5)
                    .color(scheme.on_surface_variant),
                end_field,
                text("留空代表從頭或到尾（支援 HH:MM:SS 或秒數）")
                    .size(13)
                    .color(scheme.on_surface_variant),
                Space::new().width(Length::Fill),
            ]
            .spacing(8)
            .align_y(Alignment::Center);

            if has_clip_text {
                clip_row = clip_row.push(
                    m3_text_button(
                        text("清空").font(FONT_MEDIUM).size(13),
                        scheme,
                        scheme.on_surface_variant,
                    )
                    .padding(Padding::from([4, 10]))
                    .on_press(Message::ClearClipInputs),
                );
            }

            let clip_bar = container(clip_row)
                .padding(Padding::from([8, 12]))
                .width(Length::Fill)
                .style(move |_| container::Style {
                    background: Some(Background::Color(scheme.surface_container_low)),
                    border: Border {
                        radius: 10.0.into(),
                        width: 1.0,
                        color: M3Scheme::with_alpha(scheme.outline_variant, 0.45),
                    },
                    ..Default::default()
                });
            card_col = card_col.push(clip_bar);
        }

        container(card_col)
            .padding(Padding::from([16, 18]))
            .width(Length::Fill)
            .style(move |_| m3_card_style(scheme))
            .into()
    }

    pub(super) fn view_queue_header(&self, scheme: M3Scheme) -> Element<'_, Message> {
        let summary = format_summary(&self.jobs);
        let completed_count = self
            .jobs
            .iter()
            .filter(|j| j.state == JobState::Completed)
            .count();

        let mut clear_btn = m3_text_button(
            text("清除已完成").font(FONT_MEDIUM).size(14),
            scheme,
            scheme.on_surface_variant,
        )
        .padding(Padding::from([6, 12]));

        if completed_count > 0 {
            clear_btn = clear_btn.on_press(Message::ClearCompleted);
        }

        row![
            text("下載佇列")
                .font(FONT_MEDIUM)
                .size(15)
                .color(scheme.on_surface_variant),
            m3_badge(summary, scheme.surface_container_high, scheme.on_surface_variant),
            Space::new().width(Length::Fill),
            clear_btn,
        ]
        .spacing(10)
        .align_y(Alignment::Center)
        .into()
    }

    pub(super) fn view_queue_body(&self, scheme: M3Scheme) -> Element<'_, Message> {
        if self.jobs.is_empty() {
            let empty_icon = container(icons::icon(icons::DOWNLOAD, 30.0, scheme.on_surface_variant))
                .center_x(Length::Fixed(64.0))
                .center_y(Length::Fixed(64.0))
                .style(move |_| container::Style {
                    background: Some(Background::Color(scheme.surface_container_high)),
                    border: Border {
                        radius: 32.0.into(),
                        ..Default::default()
                    },
                    ..Default::default()
                });

            return container(
                column![
                    empty_icon,
                    text("尚無下載項目")
                        .font(FONT_MEDIUM)
                        .size(17)
                        .color(scheme.on_surface),
                    text("貼上 YouTube／Bilibili／X／Twitch／TikTok／Niconico 網址或 BV 號，或按 Ctrl+V／拖曳文字檔")
                        .size(14)
                        .color(scheme.on_surface_variant),
                ]
                .spacing(10)
                .align_x(Alignment::Center),
            )
            .width(Length::Fill)
            .height(Length::Fill)
            .center_x(Length::Fill)
            .center_y(Length::Fill)
            .into();
        }

        let mut list = Column::new().spacing(10).padding(Padding {
            top: 0.0,
            right: 6.0,
            bottom: 8.0,
            left: 0.0,
        });

        for job in &self.jobs {
            list = list.push(self.view_job_card(job, scheme));
        }

        scrollable(list)
            .height(Length::Fill)
            .width(Length::Fill)
            .style(move |_theme, status| m3_scrollable_style(scheme, status))
            .into()
    }

    fn view_job_card<'a>(&self, job: &'a DownloadJob, scheme: M3Scheme) -> Element<'a, Message> {
        let selected = self.selected_job_id == Some(job.id);
        let active = job.is_active();
        let job_id = job.id;

        let age = job.created_at.elapsed().as_secs_f32();
        let enter_t = emphasized_decelerate((age / 0.32).clamp(0.0, 1.0));
        let enter_offset = ((1.0 - enter_t) * 10.0).max(0.0);

        let (status_label, badge_bg, badge_fg, bar_color) = match job.state {
            JobState::Pending => (
                "排隊中".to_string(),
                scheme.surface_container_highest,
                scheme.on_surface_variant,
                scheme.outline,
            ),
            JobState::Downloading => {
                let lbl = if job.is_indeterminate() {
                    if job.status_text.is_empty() {
                        "解析中…".to_string()
                    } else {
                        job.status_text.clone()
                    }
                } else {
                    format!("{:.0}%", (job.displayed_progress * 100.0).clamp(0.0, 100.0))
                };
                (
                    lbl,
                    scheme.primary_container,
                    scheme.on_primary_container,
                    scheme.primary,
                )
            }
            JobState::UpdatingTool => (
                "更新核心中".to_string(),
                scheme.primary_container,
                scheme.on_primary_container,
                scheme.primary,
            ),
            JobState::Completed => (
                "已完成".to_string(),
                scheme.tertiary_container,
                scheme.on_tertiary_container,
                scheme.tertiary,
            ),
            JobState::Failed => (
                "失敗".to_string(),
                scheme.error_container,
                scheme.on_error_container,
                scheme.error,
            ),
            JobState::Stopped => (
                "已停止".to_string(),
                scheme.surface_container_highest,
                scheme.on_surface_variant,
                scheme.outline,
            ),
        };

        let status_chip: Element<'_, Message> = if active {
            container(
                row![
                    M3CircularSpinner {
                        phase_secs: self.phase_secs,
                        color: badge_fg,
                        size: 14.0,
                    }
                    .view(),
                    text(status_label)
                        .font(FONT_MEDIUM)
                        .size(13)
                        .color(badge_fg),
                ]
                .spacing(6)
                .align_y(Alignment::Center),
            )
            .padding(Padding::from([4, 10]))
            .style(move |_| container::Style {
                background: Some(Background::Color(badge_bg)),
                border: Border {
                    radius: 8.0.into(),
                    ..Default::default()
                },
                ..Default::default()
            })
            .into()
        } else {
            m3_badge(status_label, badge_bg, badge_fg).into()
        };

        // 快捷操作按鈕（全部加上 Tooltip）
        let mut actions = Row::new().spacing(2).align_y(Alignment::Center);

        if job.state == JobState::Completed {
            actions = actions
                .push(m3_tooltip(
                    m3_icon_button(icons::OPEN_IN_NEW, scheme, scheme.primary, 18.0, 34.0)
                        .on_press(Message::OpenJobMedia(job_id)),
                    "播放檔案（或雙擊卡片）",
                    tooltip::Position::Top,
                    scheme,
                ))
                .push(m3_tooltip(
                    m3_icon_button(
                        icons::FOLDER_OPEN,
                        scheme,
                        scheme.on_surface_variant,
                        18.0,
                        34.0,
                    )
                    .on_press(Message::RevealJobInExplorer(job_id)),
                    "在檔案總管中顯示",
                    tooltip::Position::Top,
                    scheme,
                ));
        }

        if job.can_retry() {
            actions = actions.push(m3_tooltip(
                m3_icon_button(
                    icons::REFRESH,
                    scheme,
                    scheme.on_surface_variant,
                    18.0,
                    34.0,
                )
                .on_press(Message::RetryJob(job_id)),
                "重新下載",
                tooltip::Position::Top,
                scheme,
            ));
        }

        actions = actions
            .push(m3_tooltip(
                m3_icon_button(icons::COPY, scheme, scheme.on_surface_variant, 17.0, 34.0)
                    .on_press(Message::CopyJobUrl(job_id)),
                "複製影片網址",
                tooltip::Position::Top,
                scheme,
            ))
            .push(m3_tooltip(
                m3_icon_button(
                    icons::DELETE,
                    scheme,
                    scheme.on_surface_variant,
                    18.0,
                    34.0,
                )
                .on_press(Message::RemoveJob(job_id)),
                "從佇列移除",
                tooltip::Position::Top,
                scheme,
            ));

        let title_str = truncate_chars(job.display_title(), 46);
        let mut top_row = Row::new()
            .spacing(8)
            .align_y(Alignment::Center)
            .push(
                text(title_str)
                    .font(FONT_MEDIUM)
                    .size(15.5)
                    .color(M3Scheme::with_alpha(scheme.on_surface, enter_t))
                    .width(Length::Fill),
            );

        let platform = job.platform();
        if platform != VideoPlatform::Other {
            let (p_bg, p_fg) = scheme.platform_badge_colors(platform);
            top_row = top_row.push(m3_badge(platform.label(), p_bg, p_fg));
        }

        if let Some(clip) = job.clip_badge() {
            top_row = top_row.push(m3_badge(
                format!("裁切 {clip}"),
                scheme.secondary_container,
                scheme.on_secondary_container,
            ));
        }

        top_row = top_row
            .push(m3_badge(
                job.format_badge(),
                scheme.surface_container_high,
                scheme.on_surface_variant,
            ))
            .push(status_chip)
            .push(actions);

        let mut card_content = Column::new().spacing(8).push(top_row);

        let show_progress_bar = active
            || job.state == JobState::Completed
            || job.displayed_progress > 0.005;
        if show_progress_bar {
            let bar = M3LinearProgress {
                progress: if job.state == JobState::Completed {
                    1.0
                } else {
                    job.displayed_progress
                },
                indeterminate: job.is_indeterminate(),
                phase_secs: self.phase_secs,
                active_color: bar_color,
                track_color: scheme.surface_container_highest,
                show_stop_dot: active && !job.is_indeterminate(),
            }
            .view();
            card_content = card_content.push(bar);
        }

        let (detail_text, detail_color) = match job.state {
            JobState::Failed => (
                if job.status_text.is_empty() {
                    "下載失敗".to_string()
                } else {
                    job.status_text.clone()
                },
                scheme.error,
            ),
            JobState::Completed => {
                let path_hint = job
                    .final_path
                    .as_ref()
                    .and_then(|p| p.file_name())
                    .and_then(|n| n.to_str())
                    .map(|n| format!("已儲存：{n}"))
                    .unwrap_or_else(|| {
                        format!("已儲存至 {}", job.output_directory.to_string_lossy())
                    });
                (path_hint, scheme.on_surface_variant)
            }
            JobState::Downloading | JobState::UpdatingTool => {
                let txt = if job.status_text.is_empty() {
                    job.url.clone()
                } else {
                    job.status_text.clone()
                };
                (txt, scheme.on_surface_variant)
            }
            _ => (
                if job.title.is_some() {
                    job.url.clone()
                } else {
                    format!("儲存至 {}", job.output_directory.to_string_lossy())
                },
                scheme.on_surface_variant,
            ),
        };

        let mut meta_row = Row::new()
            .spacing(8)
            .align_y(Alignment::Center)
            .push(
                text(truncate_chars(&detail_text, 82))
                    .size(13.5)
                    .color(detail_color)
                    .width(Length::Fill),
            );

        if job.state == JobState::Downloading && !job.is_indeterminate() {
            meta_row = meta_row.push(
                text(format!(
                    "{:.1}%",
                    (job.displayed_progress * 100.0).clamp(0.0, 100.0)
                ))
                .font(FONT_MEDIUM)
                .size(13.5)
                .color(scheme.primary),
            );
        }

        card_content = card_content.push(meta_row);

        let card = container(card_content)
            .padding(Padding::from([13, 16]))
            .width(Length::Fill)
            .style(move |_| m3_job_card_style(scheme, selected, active));

        let wrapped = container(card).padding(Padding {
            top: enter_offset,
            right: 0.0,
            bottom: 0.0,
            left: 0.0,
        });

        let mut area = mouse_area(wrapped).on_press(Message::SelectJob(job_id));
        if job.state == JobState::Completed {
            area = area.on_double_click(Message::OpenJobMedia(job_id));
        }
        area.into()
    }

    pub(super) fn view_bottom_bar(&self, scheme: M3Scheme) -> Element<'_, Message> {
        let active_count = self.active_jobs.len();
        let is_running = active_count > 0 || !self.pending_self_heal_jobs.is_empty();
        let has_runnable = self
            .jobs
            .iter()
            .any(|j| matches!(j.state, JobState::Pending | JobState::Stopped));

        let path_display = truncate_chars(&self.settings.save_directory.to_string_lossy(), 50);
        let folder_link = m3_tooltip(
            m3_text_button(
                row![
                    icons::icon(icons::FOLDER_OPEN, 18.0, scheme.on_surface_variant),
                    text(format!("儲存位置：{path_display}"))
                        .size(14)
                        .color(scheme.on_surface_variant),
                ]
                .spacing(7)
                .align_y(Alignment::Center),
                scheme,
                scheme.on_surface_variant,
            )
            .padding(Padding::from([7, 12]))
            .on_press(Message::OpenSaveFolder),
            "開啟下載資料夾",
            tooltip::Position::Top,
            scheme,
        );

        let primary_action: Element<'_, Message> = if is_running {
            let stop_label = if active_count > 1 {
                format!("停止全部 ({active_count})")
            } else {
                "停止下載".to_string()
            };
            m3_danger_tonal_button(
                row![
                    icons::icon(icons::STOP, 19.0, scheme.on_error_container),
                    text(stop_label).font(FONT_MEDIUM).size(15),
                ]
                .spacing(6)
                .align_y(Alignment::Center),
                scheme,
            )
            .padding(Padding::from([10, 22]))
            .on_press(Message::ToggleStartStop)
            .into()
        } else if has_runnable && matches!(self.bootstrap, BootstrapStatus::Ready) {
            m3_filled_button(
                row![
                    icons::icon(icons::PLAY, 19.0, scheme.on_primary),
                    text("開始下載").font(FONT_MEDIUM).size(15),
                ]
                .spacing(6)
                .align_y(Alignment::Center),
                scheme,
            )
            .padding(Padding::from([10, 22]))
            .on_press(Message::ToggleStartStop)
            .into()
        } else {
            m3_tonal_button(
                row![
                    icons::icon(
                        icons::PLAY,
                        19.0,
                        M3Scheme::with_alpha(scheme.on_surface, 0.38),
                    ),
                    text("開始下載").font(FONT_MEDIUM).size(15),
                ]
                .spacing(6)
                .align_y(Alignment::Center),
                scheme,
            )
            .padding(Padding::from([10, 22]))
            .into()
        };

        let mut left = Row::new()
            .spacing(12)
            .align_y(Alignment::Center)
            .push(folder_link);

        if !self.footer_status.is_empty() {
            left = left.push(
                text(&self.footer_status)
                    .font(FONT_MEDIUM)
                    .size(13.5)
                    .color(scheme.primary),
            );
        }

        container(
            row![left, Space::new().width(Length::Fill), primary_action]
                .align_y(Alignment::Center)
                .width(Length::Fill),
        )
        .padding(Padding::from([12, 22]))
        .width(Length::Fill)
        .style(move |_| container::Style {
            background: Some(Background::Color(scheme.surface_container_low)),
            ..Default::default()
        })
        .into()
    }
}
