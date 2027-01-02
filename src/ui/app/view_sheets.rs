use iced::widget::{
    Column, Row, Space, column, container, mouse_area, row, scrollable, stack, text, text_input,
    tooltip,
};
use iced::{Alignment, Background, Border, Element, Length, Padding};

use crate::core::APP_VERSION;
use crate::core::settings::{QualityPresets, ThemePreference};
use crate::ui::icons;
use crate::ui::m3_theme::{FONT_MEDIUM, FONT_REGULAR, M3Scheme};
use crate::ui::motion::emphasized_decelerate;
use crate::ui::widgets::{
    M3AnimatedSwitch, M3CircularSpinner, M3LinearProgress, m3_badge, m3_filled_button,
    m3_filter_chip, m3_icon_button, m3_outlined_button, m3_scrollable_style, m3_segmented_button,
    m3_sheet_style, m3_text_button, m3_text_input_style, m3_tonal_button, m3_tooltip,
};

use super::{ActiveSheet, App, BootstrapStatus, Message, truncate_chars};

impl App {
    pub(super) fn view_sheet_overlay(&self, scheme: M3Scheme) -> Element<'_, Message> {
        let t = emphasized_decelerate(self.sheet_anim.value);
        let scrim_color = M3Scheme::with_alpha(scheme.scrim, scheme.scrim.a * t);
        let offset_y = (1.0 - t) * 20.0;

        let sheet_card: Element<'_, Message> = match self.rendered_sheet {
            ActiveSheet::Settings => self.view_settings_sheet(scheme),
            ActiveSheet::Logs => self.view_logs_sheet(scheme),
            ActiveSheet::None => Space::new().into(),
        };

        let backdrop = mouse_area(
            container(Space::new().width(Length::Fill).height(Length::Fill)).style(move |_| {
                container::Style {
                    background: Some(Background::Color(scrim_color)),
                    ..Default::default()
                }
            }),
        )
        .on_press(Message::CloseSheet);

        let positioned = container(
            column![
                Space::new().height(Length::Fixed(offset_y)),
                mouse_area(sheet_card),
            ]
            .align_x(Alignment::Center),
        )
        .width(Length::Fill)
        .height(Length::Fill)
        .center_x(Length::Fill)
        .center_y(Length::Fill)
        .padding(24);

        stack![backdrop, positioned]
            .width(Length::Fill)
            .height(Length::Fill)
            .into()
    }

    fn view_settings_sheet(&self, scheme: M3Scheme) -> Element<'_, Message> {
        let header = row![
            text("設定")
                .font(FONT_MEDIUM)
                .size(20)
                .color(scheme.on_surface),
            Space::new().width(Length::Fill),
            m3_tooltip(
                m3_icon_button(icons::CLOSE, scheme, scheme.on_surface_variant, 22.0, 36.0)
                    .on_press(Message::CloseSheet),
                "關閉（Esc）",
                tooltip::Position::Left,
                scheme,
            ),
        ]
        .align_y(Alignment::Center);

        // 1. 外觀主題
        let theme_row = column![
            text("外觀主題")
                .font(FONT_MEDIUM)
                .size(14.5)
                .color(scheme.on_surface_variant),
            m3_segmented_button(
                &[
                    (
                        "跟隨系統",
                        self.settings.theme == ThemePreference::System,
                        Message::SetTheme(ThemePreference::System),
                    ),
                    (
                        "淺色",
                        self.settings.theme == ThemePreference::Light,
                        Message::SetTheme(ThemePreference::Light),
                    ),
                    (
                        "深色",
                        self.settings.theme == ThemePreference::Dark,
                        Message::SetTheme(ThemePreference::Dark),
                    ),
                ],
                scheme,
            ),
        ]
        .spacing(8);

        // 2. 同時下載任務數
        let cur_conc = self.settings.max_concurrent_downloads;
        let concurrency_row = column![
            text("同時下載任務數")
                .font(FONT_MEDIUM)
                .size(14.5)
                .color(scheme.on_surface_variant),
            row![
                m3_segmented_button(
                    &[
                        ("1 個", cur_conc == 1, Message::SetConcurrency(1)),
                        ("2 個", cur_conc == 2, Message::SetConcurrency(2)),
                        ("3 個", cur_conc == 3, Message::SetConcurrency(3)),
                    ],
                    scheme,
                ),
                text("並行下載可加速多首 MP3 或短片佇列")
                    .size(13)
                    .color(scheme.on_surface_variant),
            ]
            .spacing(12)
            .align_y(Alignment::Center),
        ]
        .spacing(8);

        // 3. 驗證與 Cookies（含 cookies.txt 檔案匯入）
        let mut cookie_chips = Row::new().spacing(6).align_y(Alignment::Center);
        for &src in QualityPresets::COOKIE_SOURCES {
            let is_sel = self.settings.cookies_source.eq_ignore_ascii_case(src);
            cookie_chips = cookie_chips.push(m3_filter_chip(
                QualityPresets::cookie_source_label(src),
                is_sel,
                true,
                scheme,
                Message::SetCookiesSource(src.to_string()),
            ));
        }

        let mut cookies_section = column![
            text("驗證與 Cookies（Bilibili 1080p+／防 412 或 YouTube 會員／年齡限制）")
                .font(FONT_MEDIUM)
                .size(14.5)
                .color(scheme.on_surface_variant),
            cookie_chips,
        ]
        .spacing(8);

        if self
            .settings
            .cookies_source
            .eq_ignore_ascii_case(QualityPresets::COOKIES_FILE)
        {
            let file_label = if self.settings.cookies_file_path.trim().is_empty() {
                "尚未選擇 cookies.txt 檔案（推薦解決 Chrome / Edge DPAPI 解密失敗）".to_string()
            } else {
                truncate_chars(&self.settings.cookies_file_path, 42)
            };
            let mut picker_row = row![
                icons::icon(icons::DESCRIPTION, 17.0, scheme.primary),
                text(file_label)
                    .size(13.5)
                    .color(scheme.on_surface_variant)
                    .width(Length::Fill),
                m3_tonal_button(text("選擇檔案").font(FONT_MEDIUM).size(13.5), scheme)
                    .padding(Padding::from([6, 14]))
                    .on_press(Message::PickCookiesFile),
            ]
            .spacing(8)
            .align_y(Alignment::Center);

            if !self.settings.cookies_file_path.trim().is_empty() {
                picker_row = picker_row.push(m3_tooltip(
                    m3_icon_button(icons::CLOSE, scheme, scheme.on_surface_variant, 18.0, 32.0)
                        .on_press(Message::ClearCookiesFile),
                    "清除檔案路徑",
                    tooltip::Position::Left,
                    scheme,
                ));
            }
            cookies_section = cookies_section.push(
                container(picker_row)
                    .padding(Padding::from([8, 12]))
                    .width(Length::Fill)
                    .style(move |_| container::Style {
                        background: Some(Background::Color(scheme.surface_container_low)),
                        border: Border {
                            radius: 10.0.into(),
                            width: 1.0,
                            color: M3Scheme::with_alpha(scheme.outline_variant, 0.5),
                        },
                        ..Default::default()
                    }),
            );
        } else {
            cookies_section = cookies_section.push(
                text("提示：瀏覽器讀取失敗時請完全關閉瀏覽器，或改用 cookies.txt 檔案匯入")
                    .size(13)
                    .color(scheme.on_surface_variant),
            );
        }

        // 4. 字幕設定（僅限 MP4）
        let mut subs_section = Column::new().spacing(10).push(
            row![
                column![
                    text("MP4 嵌入字幕")
                        .font(FONT_MEDIUM)
                        .size(15)
                        .color(scheme.on_surface),
                    text("自動下載並嵌入繁簡中／英文字幕（自動略過 B 站 XML 彈幕，僅限 MP4）")
                        .size(13)
                        .color(scheme.on_surface_variant),
                ]
                .spacing(2)
                .width(Length::Fill),
                M3AnimatedSwitch {
                    progress: self.subs_switch_anim.value,
                    scheme,
                    on_toggle: Message::ToggleEmbedSubtitles,
                }
                .view(),
            ]
            .spacing(14)
            .align_y(Alignment::Center),
        );

        if self.settings.embed_subtitles {
            let sub_opts = container(
                column![
                    row![
                        column![
                            text("包含自動生成字幕")
                                .font(FONT_MEDIUM)
                                .size(14)
                                .color(scheme.on_surface),
                            text("無人工字幕時一併抓取 YouTube 自動字幕 (--write-auto-subs)")
                                .size(13)
                                .color(scheme.on_surface_variant),
                        ]
                        .spacing(2)
                        .width(Length::Fill),
                        M3AnimatedSwitch {
                            progress: self.auto_subs_switch_anim.value,
                            scheme,
                            on_toggle: Message::ToggleIncludeAutoSubtitles,
                        }
                        .view(),
                    ]
                    .spacing(12)
                    .align_y(Alignment::Center),
                    row![
                        column![
                            text("同時保留外掛 .srt 字幕檔")
                                .font(FONT_MEDIUM)
                                .size(14)
                                .color(scheme.on_surface),
                            text("關閉時嵌入完成後會自動清除暫存字幕檔")
                                .size(13)
                                .color(scheme.on_surface_variant),
                        ]
                        .spacing(2)
                        .width(Length::Fill),
                        M3AnimatedSwitch {
                            progress: self.keep_subs_switch_anim.value,
                            scheme,
                            on_toggle: Message::ToggleKeepExternalSubtitles,
                        }
                        .view(),
                    ]
                    .spacing(12)
                    .align_y(Alignment::Center),
                ]
                .spacing(10),
            )
            .padding(Padding::from([10, 14]))
            .width(Length::Fill)
            .style(move |_| container::Style {
                background: Some(Background::Color(scheme.surface_container_low)),
                border: Border {
                    radius: 10.0.into(),
                    ..Default::default()
                },
                ..Default::default()
            });
            subs_section = subs_section.push(sub_opts);
        }

        // 5. 網路與下載限速
        let mut rate_chips = Row::new().spacing(6).align_y(Alignment::Center);
        for &preset in QualityPresets::RATE_LIMIT_PRESETS {
            let is_sel = self.settings.rate_limit.eq_ignore_ascii_case(preset);
            rate_chips = rate_chips.push(m3_filter_chip(
                preset,
                is_sel,
                true,
                scheme,
                Message::SetRateLimit(preset.to_string()),
            ));
        }

        let proxy_invalid = !self.settings.proxy.trim().is_empty()
            && QualityPresets::sanitize_proxy(&self.settings.proxy).is_empty();
        let proxy_input = text_input(
            "例如 http://127.0.0.1:7890 或 socks5://127.0.0.1:1080（留空不使用）",
            &self.settings.proxy,
        )
        .on_input(Message::ProxyChanged)
        .padding(Padding::from([8, 12]))
        .size(13.5)
        .style(move |_theme, status| m3_text_input_style(scheme, status, proxy_invalid));

        let network_section = column![
            text("下載限速")
                .font(FONT_MEDIUM)
                .size(14.5)
                .color(scheme.on_surface_variant),
            rate_chips,
            text("代理伺服器 (--proxy)")
                .font(FONT_MEDIUM)
                .size(14.5)
                .color(scheme.on_surface_variant),
            proxy_input,
        ]
        .spacing(8);

        // 6. 更新與核心維護
        let auto_update_row = row![
            column![
                text("啟動時自動更新 yt-dlp")
                    .font(FONT_MEDIUM)
                    .size(15)
                    .color(scheme.on_surface),
                text("每 2 天於背景檢查並更新下載核心，確保相容各平台最新變更")
                    .size(13)
                    .color(scheme.on_surface_variant),
            ]
            .spacing(2)
            .width(Length::Fill),
            M3AnimatedSwitch {
                progress: self.auto_update_switch_anim.value,
                scheme,
                on_toggle: Message::ToggleAutoUpdate,
            }
            .view(),
        ]
        .spacing(14)
        .align_y(Alignment::Center);

        let update_btn: Element<'_, Message> = if self.is_updating_tool {
            m3_tonal_button(
                row![
                    M3CircularSpinner {
                        phase_secs: self.phase_secs,
                        color: scheme.on_secondary_container,
                        size: 16.0,
                    }
                    .view(),
                    text("更新中…").font(FONT_MEDIUM).size(13.5),
                ]
                .spacing(7)
                .align_y(Alignment::Center),
                scheme,
            )
            .padding(Padding::from([7, 14]))
            .into()
        } else {
            m3_tonal_button(
                row![
                    icons::icon(icons::REFRESH, 17.0, scheme.on_secondary_container),
                    text("立即更新").font(FONT_MEDIUM).size(13.5),
                ]
                .spacing(7)
                .align_y(Alignment::Center),
                scheme,
            )
            .padding(Padding::from([7, 14]))
            .on_press(Message::TriggerManualUpdate)
            .into()
        };

        let maintenance_row = row![
            column![
                text("核心元件維護")
                    .font(FONT_MEDIUM)
                    .size(15)
                    .color(scheme.on_surface),
                text("手動執行 yt-dlp -U 檢查並安裝最新下載引擎")
                    .size(13)
                    .color(scheme.on_surface_variant),
            ]
            .spacing(2)
            .width(Length::Fill),
            update_btn,
        ]
        .spacing(14)
        .align_y(Alignment::Center);

        let app_update_btn: Element<'_, Message> = if let Some(info) = &self.available_app_update {
            m3_filled_button(
                text(format!("下載 {}", info.latest_tag))
                    .font(FONT_MEDIUM)
                    .size(13.5),
                scheme,
            )
            .padding(Padding::from([7, 14]))
            .on_press(Message::OpenAppUpdateUrl)
            .into()
        } else if self.is_checking_app_update {
            m3_outlined_button(text("檢查中…").font(FONT_MEDIUM).size(13.5), scheme)
                .padding(Padding::from([7, 14]))
                .into()
        } else {
            m3_outlined_button(text("檢查更新").font(FONT_MEDIUM).size(13.5), scheme)
                .padding(Padding::from([7, 14]))
                .on_press(Message::CheckAppUpdate)
                .into()
        };

        let app_version_subtitle = match &self.available_app_update {
            Some(info) => format!("目前 v{APP_VERSION} · 可升級至 {}", info.latest_tag),
            None => format!("目前版本 v{APP_VERSION}（GitHub Releases）"),
        };

        let app_version_row = row![
            column![
                text("應用程式版本")
                    .font(FONT_MEDIUM)
                    .size(15)
                    .color(scheme.on_surface),
                text(app_version_subtitle)
                    .size(13)
                    .color(scheme.on_surface_variant),
            ]
            .spacing(2)
            .width(Length::Fill),
            app_update_btn,
        ]
        .spacing(14)
        .align_y(Alignment::Center);

        let body_scroll = scrollable(
            column![
                theme_row,
                concurrency_row,
                self.view_divider(scheme),
                cookies_section,
                self.view_divider(scheme),
                subs_section,
                self.view_divider(scheme),
                network_section,
                self.view_divider(scheme),
                auto_update_row,
                maintenance_row,
                app_version_row,
            ]
            .spacing(14)
            .padding(Padding {
                top: 2.0,
                right: 10.0,
                bottom: 4.0,
                left: 0.0,
            }),
        )
        .height(Length::Fixed(440.0))
        .width(Length::Fill)
        .style(move |_theme, status| m3_scrollable_style(scheme, status));

        let footer = row![
            text(format!("影音下載器 v{APP_VERSION}"))
                .size(13)
                .color(scheme.on_surface_variant),
            Space::new().width(Length::Fill),
            text("Rust · Material Design 3 · Noto Sans TC")
                .size(13)
                .color(scheme.on_surface_variant),
        ];

        container(
            column![
                header,
                self.view_divider(scheme),
                body_scroll,
                self.view_divider(scheme),
                footer,
            ]
            .spacing(12),
        )
        .padding(Padding::from([20, 24]))
        .width(Length::Fixed(600.0))
        .style(move |_| m3_sheet_style(scheme))
        .into()
    }

    fn view_logs_sheet(&self, scheme: M3Scheme) -> Element<'_, Message> {
        let query = self.log_search_query.trim();
        let display_text = if self.cached_log_text.is_empty() {
            "目前尚無執行記錄。".to_string()
        } else if query.is_empty() {
            self.cached_log_text.clone()
        } else {
            let lower_q = query.to_ascii_lowercase();
            let filtered: Vec<&str> = self
                .cached_log_text
                .lines()
                .filter(|line| line.to_ascii_lowercase().contains(&lower_q))
                .collect();
            if filtered.is_empty() {
                format!("找不到符合「{query}」的記錄行。")
            } else {
                filtered.join("\n")
            }
        };

        let search_field = text_input("篩選關鍵字…", &self.log_search_query)
            .on_input(Message::LogSearchChanged)
            .padding(Padding::from([6, 10]))
            .size(13.5)
            .width(Length::Fixed(180.0))
            .style(move |_theme, status| m3_text_input_style(scheme, status, false));

        let auto_scroll_chip = m3_tooltip(
            m3_filter_chip(
                "自動捲底",
                self.log_auto_scroll,
                true,
                scheme,
                Message::ToggleLogAutoScroll,
            ),
            "新增記錄時自動捲動至底部",
            tooltip::Position::Bottom,
            scheme,
        );

        let header = row![
            text("執行記錄")
                .font(FONT_MEDIUM)
                .size(20)
                .color(scheme.on_surface),
            m3_badge(
                format!("{} 行", self.cached_log_lines),
                scheme.surface_container_highest,
                scheme.on_surface_variant,
            ),
            Space::new().width(Length::Fill),
            icons::icon(icons::SEARCH, 18.0, scheme.on_surface_variant),
            search_field,
            auto_scroll_chip,
            m3_tooltip(
                m3_outlined_button(
                    row![
                        icons::icon(icons::COPY, 16.0, scheme.primary),
                        text("複製").font(FONT_MEDIUM).size(13.5),
                    ]
                    .spacing(5)
                    .align_y(Alignment::Center),
                    scheme,
                )
                .padding(Padding::from([6, 12]))
                .on_press(Message::CopyAllLogs),
                "複製全部執行記錄",
                tooltip::Position::Bottom,
                scheme,
            ),
            m3_text_button(
                text("清除").font(FONT_MEDIUM).size(13.5),
                scheme,
                scheme.on_surface_variant,
            )
            .padding(Padding::from([6, 10]))
            .on_press(Message::ClearLogs),
            m3_tooltip(
                m3_icon_button(icons::CLOSE, scheme, scheme.on_surface_variant, 22.0, 36.0)
                    .on_press(Message::CloseSheet),
                "關閉（Esc）",
                tooltip::Position::Left,
                scheme,
            ),
        ]
        .spacing(8)
        .align_y(Alignment::Center);

        let log_area = container(
            scrollable(
                container(
                    text(display_text)
                        .font(FONT_REGULAR)
                        .size(13.5)
                        .color(scheme.on_surface),
                )
                .padding(14)
                .width(Length::Fill),
            )
            .id(self.logs_scroll_id.clone())
            .height(Length::Fill)
            .width(Length::Fill)
            .style(move |_theme, status| m3_scrollable_style(scheme, status)),
        )
        .height(Length::Fixed(410.0))
        .width(Length::Fill)
        .style(move |_| container::Style {
            background: Some(Background::Color(scheme.surface_container_lowest)),
            border: Border {
                radius: 12.0.into(),
                width: 1.0,
                color: M3Scheme::with_alpha(scheme.outline_variant, 0.6),
            },
            ..Default::default()
        });

        container(column![header, log_area].spacing(14))
            .padding(24)
            .width(Length::Fixed(790.0))
            .style(move |_| m3_sheet_style(scheme))
            .into()
    }

    pub(super) fn view_bootstrap_overlay(&self, scheme: M3Scheme) -> Element<'_, Message> {
        let dialog: Element<'_, Message> = match &self.bootstrap {
            BootstrapStatus::WriteError(msg) => container(
                column![
                    text("無法寫入程式資料夾")
                        .font(FONT_MEDIUM)
                        .size(20)
                        .color(scheme.error),
                    text(msg).size(14.5).color(scheme.on_surface),
                ]
                .spacing(12),
            )
            .padding(24)
            .width(Length::Fixed(500.0))
            .style(move |_| m3_sheet_style(scheme))
            .into(),

            BootstrapStatus::Running {
                title,
                detail,
                indeterminate,
            } => {
                let pct_text = if *indeterminate {
                    String::new()
                } else {
                    format!(
                        "{:.0}%",
                        (self.bootstrap_progress_anim.value * 100.0).clamp(0.0, 100.0)
                    )
                };
                container(
                    column![
                        row![
                            M3CircularSpinner {
                                phase_secs: self.phase_secs,
                                color: scheme.primary,
                                size: 22.0,
                            }
                            .view(),
                            text(title)
                                .font(FONT_MEDIUM)
                                .size(19)
                                .color(scheme.on_surface),
                            Space::new().width(Length::Fill),
                            text(pct_text)
                                .font(FONT_MEDIUM)
                                .size(14.5)
                                .color(scheme.primary),
                        ]
                        .spacing(10)
                        .align_y(Alignment::Center),
                        text("首次啟動會自動從官方 GitHub 下載 yt-dlp、ffmpeg、ffprobe 與 deno 並驗證 SHA-256 雜湊。")
                            .size(14)
                            .color(scheme.on_surface_variant),
                        M3LinearProgress {
                            progress: self.bootstrap_progress_anim.value,
                            indeterminate: *indeterminate,
                            phase_secs: self.phase_secs,
                            active_color: scheme.primary,
                            track_color: scheme.surface_container_highest,
                            show_stop_dot: !*indeterminate,
                        }
                        .view(),
                        text(detail).size(14).color(scheme.on_surface_variant),
                    ]
                    .spacing(14),
                )
                .padding(24)
                .width(Length::Fixed(500.0))
                .style(move |_| m3_sheet_style(scheme))
                .into()
            }

            BootstrapStatus::Failed(err) => container(
                column![
                    text("核心元件準備失敗")
                        .font(FONT_MEDIUM)
                        .size(20)
                        .color(scheme.error),
                    text(err).size(14.5).color(scheme.on_surface),
                    row![
                        Space::new().width(Length::Fill),
                        m3_outlined_button(text("查看記錄").font(FONT_MEDIUM).size(14.5), scheme)
                            .on_press(Message::OpenSheet(ActiveSheet::Logs)),
                        m3_filled_button(text("重試下載").font(FONT_MEDIUM).size(14.5), scheme)
                            .on_press(Message::RetryBootstrap),
                    ]
                    .spacing(10),
                ]
                .spacing(14),
            )
            .padding(24)
            .width(Length::Fixed(500.0))
            .style(move |_| m3_sheet_style(scheme))
            .into(),

            BootstrapStatus::Ready => Space::new().into(),
        };

        container(dialog)
            .width(Length::Fill)
            .height(Length::Fill)
            .center_x(Length::Fill)
            .center_y(Length::Fill)
            .style(move |_| container::Style {
                background: Some(Background::Color(scheme.scrim)),
                ..Default::default()
            })
            .into()
    }

    pub(super) fn view_divider(&self, scheme: M3Scheme) -> Element<'_, Message> {
        container(Space::new().width(Length::Fill).height(Length::Fixed(1.0)))
            .width(Length::Fill)
            .style(move |_| container::Style {
                background: Some(Background::Color(M3Scheme::with_alpha(
                    scheme.outline_variant,
                    0.55,
                ))),
                ..Default::default()
            })
            .into()
    }
}
