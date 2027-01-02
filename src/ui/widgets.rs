use std::time::Duration;

use iced::widget::canvas::{self, Canvas, Frame, Geometry, Path, Stroke};
use iced::widget::{
    Button, Container, Row, button, container, pick_list, row, scrollable, text, text_input,
    tooltip,
};
use iced::{
    Alignment, Background, Border, Color, Element, Length, Padding, Point, Rectangle, Shadow, Size,
    Theme, Vector, mouse,
};

use crate::ui::icons;
use crate::ui::m3_theme::{FONT_MEDIUM, FONT_REGULAR, M3Scheme, lerp_color};
use crate::ui::motion::emphasized;

/// Material Design 3 規格的線性進度條（支援確定進度 + 4px 尾端停駐點，以及雙段流暢不確定動畫）。
pub struct M3LinearProgress {
    pub progress: f32,
    pub indeterminate: bool,
    pub phase_secs: f32,
    pub active_color: Color,
    pub track_color: Color,
    pub show_stop_dot: bool,
}

impl M3LinearProgress {
    pub fn view<'a, Message: 'a>(self) -> Element<'a, Message> {
        Canvas::new(self)
            .width(Length::Fill)
            .height(Length::Fixed(8.0))
            .into()
    }
}

impl<Message> canvas::Program<Message> for M3LinearProgress {
    type State = ();

    fn draw(
        &self,
        _state: &Self::State,
        renderer: &iced::Renderer,
        _theme: &Theme,
        bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<Geometry> {
        let mut frame = Frame::new(renderer, bounds.size());
        let w = bounds.width;
        let h = bounds.height;
        if w <= 2.0 || h <= 2.0 {
            return vec![frame.into_geometry()];
        }

        let bar_h = 4.0_f32;
        let y = (h - bar_h) * 0.5;
        let radius = bar_h * 0.5;

        if self.indeterminate {
            // 完整底軌
            fill_pill(&mut frame, 0.0, y, w, bar_h, radius, self.track_color);

            // Material 3 雙段交錯循環動畫（1.8 秒週期）
            let cycle = (self.phase_secs / 1.8).fract();

            // 第一段（快速掠過）
            let s1_head = emphasized((cycle / 0.65).clamp(0.0, 1.0));
            let s1_tail = emphasized(((cycle - 0.20) / 0.65).clamp(0.0, 1.0));
            if s1_head > s1_tail + 0.005 {
                let x = s1_tail * w;
                let seg_w = ((s1_head - s1_tail) * w).max(bar_h);
                fill_pill(
                    &mut frame,
                    x,
                    y,
                    seg_w.min(w - x),
                    bar_h,
                    radius,
                    self.active_color,
                );
            }

            // 第二段（尾隨補進）
            let s2_head = emphasized(((cycle - 0.52) / 0.48).clamp(0.0, 1.0));
            let s2_tail = emphasized(((cycle - 0.70) / 0.30).clamp(0.0, 1.0));
            if s2_head > s2_tail + 0.005 {
                let x = s2_tail * w;
                let seg_w = ((s2_head - s2_tail) * w).max(bar_h);
                fill_pill(
                    &mut frame,
                    x,
                    y,
                    seg_w.min(w - x),
                    bar_h,
                    radius,
                    self.active_color,
                );
            }
        } else {
            let p = self.progress.clamp(0.0, 1.0);
            let gap = 4.0_f32;
            let active_w = (w * p).clamp(0.0, w);

            if active_w >= 1.5 {
                fill_pill(
                    &mut frame,
                    0.0,
                    y,
                    active_w.max(bar_h).min(w),
                    bar_h,
                    radius,
                    self.active_color,
                );
            }

            let track_x = if active_w >= 1.5 {
                (active_w + gap).min(w)
            } else {
                0.0
            };
            let track_w = (w - track_x).max(0.0);
            if track_w >= bar_h {
                fill_pill(&mut frame, track_x, y, track_w, bar_h, radius, self.track_color);
            }

            // M3 2024+ 規範：尾端 4px Stop Indicator 圓點
            if self.show_stop_dot && p < 0.985 && w >= 12.0 {
                let dot_center = Point::new(w - radius, y + radius);
                frame.fill(&Path::circle(dot_center, radius), self.active_color);
            }
        }

        vec![frame.into_geometry()]
    }
}

/// Material Design 3 圓形不確定進度旋轉器（用於工具更新與進行中微動畫）。
pub struct M3CircularSpinner {
    pub phase_secs: f32,
    pub color: Color,
    pub size: f32,
}

impl M3CircularSpinner {
    pub fn view<'a, Message: 'a>(self) -> Element<'a, Message> {
        let size = self.size;
        Canvas::new(self)
            .width(Length::Fixed(size))
            .height(Length::Fixed(size))
            .into()
    }
}

impl<Message> canvas::Program<Message> for M3CircularSpinner {
    type State = ();

    fn draw(
        &self,
        _state: &Self::State,
        renderer: &iced::Renderer,
        _theme: &Theme,
        bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<Geometry> {
        use std::f32::consts::TAU;

        let mut frame = Frame::new(renderer, bounds.size());
        let center = Point::new(bounds.width * 0.5, bounds.height * 0.5);
        let radius = (bounds.width.min(bounds.height) * 0.5 - 2.2).max(2.0);

        let rot = (self.phase_secs * 2.4) % TAU;
        let breath = ((self.phase_secs * 1.9).sin() * 0.5 + 0.5).clamp(0.0, 1.0);
        let sweep = 0.55 + breath * 3.4;

        let path = Path::new(|b| {
            let steps = 28;
            for i in 0..=steps {
                let a = rot + sweep * (i as f32 / steps as f32);
                let pt = Point::new(center.x + radius * a.cos(), center.y + radius * a.sin());
                if i == 0 {
                    b.move_to(pt);
                } else {
                    b.line_to(pt);
                }
            }
        });

        frame.stroke(
            &path,
            Stroke::default()
                .with_color(self.color)
                .with_width(2.2)
                .with_line_cap(canvas::LineCap::Round),
        );

        vec![frame.into_geometry()]
    }
}

/// Material Design 3 實體質感動畫開關（52×32 pill、圓球位移＋彈性縮放 16px↔24px＋內嵌勾選向量圖示）。
pub struct M3AnimatedSwitch<Message: Clone> {
    pub progress: f32,
    pub scheme: M3Scheme,
    pub on_toggle: Message,
}

impl<Message: Clone + 'static> M3AnimatedSwitch<Message> {
    pub fn view<'a>(self) -> Element<'a, Message> {
        Canvas::new(self)
            .width(Length::Fixed(52.0))
            .height(Length::Fixed(32.0))
            .into()
    }
}

impl<Message: Clone> canvas::Program<Message> for M3AnimatedSwitch<Message> {
    type State = bool; // hovered

    fn update(
        &self,
        hovered: &mut Self::State,
        event: &canvas::Event,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> Option<canvas::Action<Message>> {
        let is_over = cursor.is_over(bounds);
        if *hovered != is_over {
            *hovered = is_over;
        }
        if let canvas::Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) = event
            && is_over
        {
            return Some(canvas::Action::publish(self.on_toggle.clone()).and_capture());
        }
        None
    }

    fn mouse_interaction(
        &self,
        _state: &Self::State,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> mouse::Interaction {
        if cursor.is_over(bounds) {
            mouse::Interaction::Pointer
        } else {
            mouse::Interaction::default()
        }
    }

    fn draw(
        &self,
        _state: &Self::State,
        renderer: &iced::Renderer,
        _theme: &Theme,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> Vec<Geometry> {
        let mut frame = Frame::new(renderer, bounds.size());
        let t = self.progress.clamp(0.0, 1.0);
        let hovered = cursor.is_over(bounds);

        let w = 52.0_f32;
        let h = 32.0_f32;
        let r = h * 0.5;

        // 軌道底色平滑內插
        let track_base = lerp_color(self.scheme.surface_container_highest, self.scheme.primary, t);
        let track_color = if hovered {
            M3Scheme::state_layer(
                track_base,
                if t > 0.5 {
                    self.scheme.on_primary
                } else {
                    self.scheme.on_surface
                },
                0.08,
            )
        } else {
            track_base
        };
        fill_pill(&mut frame, 0.0, 0.0, w, h, r, track_color);

        // 未勾選時描繪 2px M3 外框，隨勾選進度淡出
        if t < 0.98 {
            let border_color = M3Scheme::with_alpha(self.scheme.outline, 1.0 - t);
            stroke_pill(&mut frame, 1.0, 1.0, w - 2.0, h - 2.0, r - 1.0, 2.0, border_color);
        }

        // 圓球中心位置與直徑彈性縮放（16px -> 24px）
        let thumb_cx = 16.0 + (36.0 - 16.0) * t;
        let thumb_cy = 16.0;
        let thumb_radius = (8.0 + 4.0 * t) + if hovered { 0.8 } else { 0.0 };
        let thumb_color = lerp_color(self.scheme.outline, self.scheme.on_primary, t);

        if hovered {
            let halo = M3Scheme::with_alpha(
                if t > 0.5 {
                    self.scheme.primary
                } else {
                    self.scheme.on_surface
                },
                0.10,
            );
            frame.fill(&Path::circle(Point::new(thumb_cx, thumb_cy), 15.0), halo);
        }

        frame.fill(
            &Path::circle(Point::new(thumb_cx, thumb_cy), thumb_radius),
            thumb_color,
        );

        // 勾選後在圓球內平滑浮現銳利勾號
        if t > 0.35 {
            let check_alpha = ((t - 0.35) / 0.65).clamp(0.0, 1.0);
            let scale = 0.65 + 0.35 * check_alpha;
            let check_color = M3Scheme::with_alpha(self.scheme.primary, check_alpha);
            let check_path = Path::new(|b| {
                b.move_to(Point::new(thumb_cx - 4.2 * scale, thumb_cy + 0.2 * scale));
                b.line_to(Point::new(thumb_cx - 1.2 * scale, thumb_cy + 3.2 * scale));
                b.line_to(Point::new(thumb_cx + 4.6 * scale, thumb_cy - 3.0 * scale));
            });
            frame.stroke(
                &check_path,
                Stroke::default()
                    .with_color(check_color)
                    .with_width(2.0)
                    .with_line_cap(canvas::LineCap::Round)
                    .with_line_join(canvas::LineJoin::Round),
            );
        }

        vec![frame.into_geometry()]
    }
}

fn fill_pill(frame: &mut Frame, x: f32, y: f32, w: f32, h: f32, radius: f32, color: Color) {
    let r = radius.min(w * 0.5).min(h * 0.5);
    let path = Path::rounded_rectangle(Point::new(x, y), Size::new(w, h), r.into());
    frame.fill(&path, color);
}

#[allow(clippy::too_many_arguments)]
fn stroke_pill(
    frame: &mut Frame,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    radius: f32,
    width: f32,
    color: Color,
) {
    let r = radius.min(w * 0.5).min(h * 0.5);
    let path = Path::rounded_rectangle(Point::new(x, y), Size::new(w, h), r.into());
    frame.stroke(&path, Stroke::default().with_color(color).with_width(width));
}

// ── Material Design 3 按鈕樣式家族 ──────────────────────────────────────────

pub fn m3_filled_button<'a, Message: 'a>(
    content: impl Into<Element<'a, Message>>,
    scheme: M3Scheme,
) -> Button<'a, Message> {
    button(content)
        .padding(Padding::from([9, 20]))
        .style(move |_theme, status| {
            let (bg, fg) = match status {
                button::Status::Active => (scheme.primary, scheme.on_primary),
                button::Status::Hovered => (
                    M3Scheme::state_layer(scheme.primary, scheme.on_primary, 0.08),
                    scheme.on_primary,
                ),
                button::Status::Pressed => (
                    M3Scheme::state_layer(scheme.primary, scheme.on_primary, 0.14),
                    scheme.on_primary,
                ),
                button::Status::Disabled => (
                    M3Scheme::with_alpha(scheme.on_surface, 0.12),
                    M3Scheme::with_alpha(scheme.on_surface, 0.38),
                ),
            };
            button::Style {
                background: Some(Background::Color(bg)),
                text_color: fg,
                border: Border {
                    radius: 20.0.into(),
                    width: 0.0,
                    color: Color::TRANSPARENT,
                },
                shadow: if matches!(status, button::Status::Hovered) {
                    Shadow {
                        color: M3Scheme::with_alpha(Color::BLACK, if scheme.is_dark { 0.30 } else { 0.14 }),
                        offset: Vector::new(0.0, 2.0),
                        blur_radius: 6.0,
                    }
                } else {
                    Shadow::default()
                },
                snap: true,
            }
        })
}

pub fn m3_tonal_button<'a, Message: 'a>(
    content: impl Into<Element<'a, Message>>,
    scheme: M3Scheme,
) -> Button<'a, Message> {
    button(content)
        .padding(Padding::from([9, 18]))
        .style(move |_theme, status| {
            let (bg, fg) = match status {
                button::Status::Active => (scheme.secondary_container, scheme.on_secondary_container),
                button::Status::Hovered => (
                    M3Scheme::state_layer(
                        scheme.secondary_container,
                        scheme.on_secondary_container,
                        0.08,
                    ),
                    scheme.on_secondary_container,
                ),
                button::Status::Pressed => (
                    M3Scheme::state_layer(
                        scheme.secondary_container,
                        scheme.on_secondary_container,
                        0.14,
                    ),
                    scheme.on_secondary_container,
                ),
                button::Status::Disabled => (
                    M3Scheme::with_alpha(scheme.on_surface, 0.10),
                    M3Scheme::with_alpha(scheme.on_surface, 0.38),
                ),
            };
            button::Style {
                background: Some(Background::Color(bg)),
                text_color: fg,
                border: Border {
                    radius: 20.0.into(),
                    width: 0.0,
                    color: Color::TRANSPARENT,
                },
                shadow: Shadow::default(),
                snap: true,
            }
        })
}

pub fn m3_danger_tonal_button<'a, Message: 'a>(
    content: impl Into<Element<'a, Message>>,
    scheme: M3Scheme,
) -> Button<'a, Message> {
    button(content)
        .padding(Padding::from([9, 18]))
        .style(move |_theme, status| {
            let (bg, fg) = match status {
                button::Status::Active => (scheme.error_container, scheme.on_error_container),
                button::Status::Hovered => (
                    M3Scheme::state_layer(scheme.error_container, scheme.on_error_container, 0.08),
                    scheme.on_error_container,
                ),
                button::Status::Pressed => (
                    M3Scheme::state_layer(scheme.error_container, scheme.on_error_container, 0.14),
                    scheme.on_error_container,
                ),
                button::Status::Disabled => (
                    M3Scheme::with_alpha(scheme.on_surface, 0.10),
                    M3Scheme::with_alpha(scheme.on_surface, 0.38),
                ),
            };
            button::Style {
                background: Some(Background::Color(bg)),
                text_color: fg,
                border: Border {
                    radius: 20.0.into(),
                    width: 0.0,
                    color: Color::TRANSPARENT,
                },
                shadow: Shadow::default(),
                snap: true,
            }
        })
}

pub fn m3_outlined_button<'a, Message: 'a>(
    content: impl Into<Element<'a, Message>>,
    scheme: M3Scheme,
) -> Button<'a, Message> {
    button(content)
        .padding(Padding::from([8, 16]))
        .style(move |_theme, status| {
            let (bg, fg, border_color) = match status {
                button::Status::Active => (Color::TRANSPARENT, scheme.primary, scheme.outline),
                button::Status::Hovered => (
                    M3Scheme::with_alpha(scheme.primary, 0.08),
                    scheme.primary,
                    scheme.outline,
                ),
                button::Status::Pressed => (
                    M3Scheme::with_alpha(scheme.primary, 0.14),
                    scheme.primary,
                    scheme.primary,
                ),
                button::Status::Disabled => (
                    Color::TRANSPARENT,
                    M3Scheme::with_alpha(scheme.on_surface, 0.38),
                    M3Scheme::with_alpha(scheme.on_surface, 0.12),
                ),
            };
            button::Style {
                background: Some(Background::Color(bg)),
                text_color: fg,
                border: Border {
                    radius: 20.0.into(),
                    width: 1.0,
                    color: border_color,
                },
                shadow: Shadow::default(),
                snap: true,
            }
        })
}

pub fn m3_text_button<'a, Message: 'a>(
    content: impl Into<Element<'a, Message>>,
    scheme: M3Scheme,
    fg_color: Color,
) -> Button<'a, Message> {
    button(content)
        .padding(Padding::from([8, 14]))
        .style(move |_theme, status| {
            let (bg, fg) = match status {
                button::Status::Active => (Color::TRANSPARENT, fg_color),
                button::Status::Hovered => (M3Scheme::with_alpha(fg_color, 0.08), fg_color),
                button::Status::Pressed => (M3Scheme::with_alpha(fg_color, 0.14), fg_color),
                button::Status::Disabled => (
                    Color::TRANSPARENT,
                    M3Scheme::with_alpha(scheme.on_surface, 0.38),
                ),
            };
            button::Style {
                background: Some(Background::Color(bg)),
                text_color: fg,
                border: Border {
                    radius: 20.0.into(),
                    width: 0.0,
                    color: Color::TRANSPARENT,
                },
                shadow: Shadow::default(),
                snap: true,
            }
        })
}

pub fn m3_icon_button<'a, Message: 'a>(
    svg_data: &'static str,
    scheme: M3Scheme,
    tint: Color,
    icon_size: f32,
    btn_size: f32,
) -> Button<'a, Message> {
    button(
        container(icons::icon(svg_data, icon_size, tint))
            .width(Length::Fill)
            .height(Length::Fill)
            .center_x(Length::Fill)
            .center_y(Length::Fill),
    )
    .width(Length::Fixed(btn_size))
    .height(Length::Fixed(btn_size))
    .padding(0)
    .style(move |_theme, status| {
        let bg = match status {
            button::Status::Active => Color::TRANSPARENT,
            button::Status::Hovered => M3Scheme::with_alpha(tint, 0.10),
            button::Status::Pressed => M3Scheme::with_alpha(tint, 0.16),
            button::Status::Disabled => Color::TRANSPARENT,
        };
        button::Style {
            background: Some(Background::Color(bg)),
            text_color: if matches!(status, button::Status::Disabled) {
                M3Scheme::with_alpha(scheme.on_surface, 0.38)
            } else {
                tint
            },
            border: Border {
                radius: (btn_size * 0.5).into(),
                width: 0.0,
                color: Color::TRANSPARENT,
            },
            shadow: Shadow::default(),
            snap: true,
        }
    })
}

// ── Material Design 3 Segmented Button ──────────────────────────────────────

pub fn m3_segmented_button<'a, Message: Clone + 'a>(
    items: &[(&'a str, bool, Message)],
    scheme: M3Scheme,
) -> Element<'a, Message> {
    let total = items.len();
    let mut r = Row::new().spacing(0).align_y(Alignment::Center);

    for (idx, (label, selected, msg)) in items.iter().enumerate() {
        let is_first = idx == 0;
        let is_last = idx + 1 == total;
        let selected = *selected;

        let content: Element<'a, Message> = if selected {
            row![
                icons::icon(icons::CHECK, 16.0, scheme.on_secondary_container),
                text(*label).font(FONT_MEDIUM).size(14.5)
            ]
            .spacing(6)
            .align_y(Alignment::Center)
            .into()
        } else {
            text(*label).font(FONT_MEDIUM).size(14.5).into()
        };

        let radius = iced::border::Radius {
            top_left: if is_first { 20.0 } else { 0.0 },
            bottom_left: if is_first { 20.0 } else { 0.0 },
            top_right: if is_last { 20.0 } else { 0.0 },
            bottom_right: if is_last { 20.0 } else { 0.0 },
        };

        let seg = button(content)
            .padding(Padding::from([8, 16]))
            .on_press(msg.clone())
            .style(move |_theme, status| {
                let base_bg = if selected {
                    scheme.secondary_container
                } else {
                    Color::TRANSPARENT
                };
                let fg = if selected {
                    scheme.on_secondary_container
                } else {
                    scheme.on_surface
                };
                let bg = match status {
                    button::Status::Active => base_bg,
                    button::Status::Hovered => M3Scheme::state_layer(base_bg, fg, 0.08),
                    button::Status::Pressed => M3Scheme::state_layer(base_bg, fg, 0.14),
                    button::Status::Disabled => base_bg,
                };
                button::Style {
                    background: Some(Background::Color(bg)),
                    text_color: fg,
                    border: Border {
                        radius,
                        width: 1.0,
                        color: scheme.outline,
                    },
                    shadow: Shadow::default(),
                    snap: true,
                }
            });

        r = r.push(seg);
    }

    r.into()
}

// ── Material Design 3 Filter Chip ───────────────────────────────────────────

pub fn m3_filter_chip<'a, Message: Clone + 'a>(
    label: &'a str,
    selected: bool,
    enabled: bool,
    scheme: M3Scheme,
    on_press: Message,
) -> Element<'a, Message> {
    let fg_active = if !enabled {
        M3Scheme::with_alpha(scheme.on_surface, 0.38)
    } else if selected {
        scheme.on_secondary_container
    } else {
        scheme.on_surface_variant
    };

    let content: Element<'a, Message> = if selected && enabled {
        row![
            icons::icon(icons::CHECK, 16.0, fg_active),
            text(label).font(FONT_MEDIUM).size(14)
        ]
        .spacing(6)
        .align_y(Alignment::Center)
        .into()
    } else {
        text(label).font(FONT_MEDIUM).size(14).into()
    };

    let mut btn = button(content)
        .padding(Padding::from([8, 14]))
        .style(move |_theme, status| {
            let (bg, fg, border_w, border_c) = if !enabled {
                (
                    Color::TRANSPARENT,
                    M3Scheme::with_alpha(scheme.on_surface, 0.38),
                    1.0,
                    M3Scheme::with_alpha(scheme.on_surface, 0.12),
                )
            } else if selected {
                let base = scheme.secondary_container;
                let bg = match status {
                    button::Status::Hovered => {
                        M3Scheme::state_layer(base, scheme.on_secondary_container, 0.08)
                    }
                    button::Status::Pressed => {
                        M3Scheme::state_layer(base, scheme.on_secondary_container, 0.14)
                    }
                    _ => base,
                };
                (bg, scheme.on_secondary_container, 1.0, Color::TRANSPARENT)
            } else {
                let bg = match status {
                    button::Status::Hovered => M3Scheme::with_alpha(scheme.on_surface, 0.07),
                    button::Status::Pressed => M3Scheme::with_alpha(scheme.on_surface, 0.12),
                    _ => Color::TRANSPARENT,
                };
                (bg, scheme.on_surface_variant, 1.0, scheme.outline_variant)
            };

            button::Style {
                background: Some(Background::Color(bg)),
                text_color: fg,
                border: Border {
                    radius: 8.0.into(),
                    width: border_w,
                    color: border_c,
                },
                shadow: Shadow::default(),
                snap: true,
            }
        });

    if enabled {
        btn = btn.on_press(on_press);
    }

    btn.into()
}

// ── Material Design 3 語意標籤 / 狀態膠囊 ───────────────────────────────────

pub fn m3_badge<'a, Message: 'a>(
    label: impl text::IntoFragment<'a>,
    bg: Color,
    fg: Color,
) -> Container<'a, Message> {
    container(text(label).font(FONT_MEDIUM).size(13).color(fg))
        .padding(Padding::from([4, 10]))
        .style(move |_theme| container::Style {
            background: Some(Background::Color(bg)),
            border: Border {
                radius: 8.0.into(),
                width: 0.0,
                color: Color::TRANSPARENT,
            },
            ..Default::default()
        })
}

// ── Material Design 3 卡片、輸入框、下拉選單與捲動條樣式 ─────────────────────

pub fn m3_card_style(scheme: M3Scheme) -> container::Style {
    container::Style {
        background: Some(Background::Color(scheme.surface_container_low)),
        border: Border {
            radius: 16.0.into(),
            width: 1.0,
            color: M3Scheme::with_alpha(scheme.outline_variant, 0.55),
        },
        ..Default::default()
    }
}

pub fn m3_job_card_style(scheme: M3Scheme, selected: bool, active: bool) -> container::Style {
    let bg = if selected {
        M3Scheme::state_layer(scheme.surface_container_lowest, scheme.primary, 0.06)
    } else {
        scheme.surface_container_lowest
    };
    let (border_width, border_color) = if selected {
        (1.5, M3Scheme::with_alpha(scheme.primary, 0.75))
    } else if active {
        (1.0, M3Scheme::with_alpha(scheme.primary, 0.45))
    } else {
        (1.0, M3Scheme::with_alpha(scheme.outline_variant, 0.55))
    };

    container::Style {
        background: Some(Background::Color(bg)),
        border: Border {
            radius: 14.0.into(),
            width: border_width,
            color: border_color,
        },
        ..Default::default()
    }
}

pub fn m3_sheet_style(scheme: M3Scheme) -> container::Style {
    container::Style {
        background: Some(Background::Color(scheme.surface_container_high)),
        border: Border {
            radius: 24.0.into(),
            width: 1.0,
            color: M3Scheme::with_alpha(scheme.outline_variant, 0.55),
        },
        shadow: Shadow {
            color: M3Scheme::with_alpha(Color::BLACK, if scheme.is_dark { 0.45 } else { 0.18 }),
            offset: Vector::new(0.0, 8.0),
            blur_radius: 28.0,
        },
        ..Default::default()
    }
}

pub fn m3_text_input_style(
    scheme: M3Scheme,
    status: text_input::Status,
    is_error: bool,
) -> text_input::Style {
    let (border_width, border_color) = if is_error {
        (2.0, scheme.error)
    } else {
        match status {
            text_input::Status::Focused { .. } => (2.0, scheme.primary),
            text_input::Status::Hovered => (1.0, scheme.on_surface),
            text_input::Status::Active => (1.0, scheme.outline),
            text_input::Status::Disabled => (1.0, M3Scheme::with_alpha(scheme.on_surface, 0.12)),
        }
    };

    text_input::Style {
        background: Background::Color(scheme.surface_container_lowest),
        border: Border {
            radius: 12.0.into(),
            width: border_width,
            color: border_color,
        },
        icon: scheme.on_surface_variant,
        placeholder: M3Scheme::with_alpha(scheme.on_surface_variant, 0.72),
        value: scheme.on_surface,
        selection: scheme.primary_container,
    }
}

pub fn m3_pick_list_style(scheme: M3Scheme, status: pick_list::Status) -> pick_list::Style {
    let (bg, border_color) = match status {
        pick_list::Status::Active => (scheme.surface_container_lowest, scheme.outline_variant),
        pick_list::Status::Hovered => (
            M3Scheme::state_layer(scheme.surface_container_lowest, scheme.on_surface, 0.05),
            scheme.outline,
        ),
        pick_list::Status::Opened { .. } => (scheme.surface_container_lowest, scheme.primary),
    };

    pick_list::Style {
        text_color: scheme.on_surface,
        placeholder_color: scheme.on_surface_variant,
        handle_color: scheme.on_surface_variant,
        background: Background::Color(bg),
        border: Border {
            radius: 8.0.into(),
            width: 1.0,
            color: border_color,
        },
    }
}

pub fn m3_menu_style(scheme: M3Scheme) -> iced::overlay::menu::Style {
    iced::overlay::menu::Style {
        background: Background::Color(scheme.surface_container),
        border: Border {
            radius: 12.0.into(),
            width: 1.0,
            color: M3Scheme::with_alpha(scheme.outline_variant, 0.65),
        },
        text_color: scheme.on_surface,
        selected_text_color: scheme.on_secondary_container,
        selected_background: Background::Color(scheme.secondary_container),
        shadow: Shadow {
            color: M3Scheme::with_alpha(Color::BLACK, if scheme.is_dark { 0.40 } else { 0.14 }),
            offset: Vector::new(0.0, 4.0),
            blur_radius: 14.0,
        },
    }
}

pub fn m3_scrollable_style(scheme: M3Scheme, status: scrollable::Status) -> scrollable::Style {
    let is_hovered = matches!(
        status,
        scrollable::Status::Hovered {
            is_vertical_scrollbar_hovered: true,
            ..
        } | scrollable::Status::Dragged {
            is_vertical_scrollbar_dragged: true,
            ..
        }
    );
    let scroller_alpha = if is_hovered { 0.58 } else { 0.28 };
    let rail = scrollable::Rail {
        background: None,
        border: Border::default(),
        scroller: scrollable::Scroller {
            background: Background::Color(M3Scheme::with_alpha(scheme.outline, scroller_alpha)),
            border: Border {
                radius: 4.0.into(),
                width: 0.0,
                color: Color::TRANSPARENT,
            },
        },
    };
    scrollable::Style {
        container: container::Style::default(),
        vertical_rail: rail,
        horizontal_rail: rail,
        gap: None,
        auto_scroll: scrollable::AutoScroll {
            background: Background::Color(scheme.surface_container),
            border: Border {
                radius: 8.0.into(),
                width: 1.0,
                color: scheme.outline_variant,
            },
            shadow: Shadow::default(),
            icon: scheme.on_surface_variant,
        },
    }
}

/// Material Design 3 Snackbar（Inverse Surface 浮動輕通知，搭配淡入與平移動畫）。
pub fn m3_snackbar<'a, Message: 'a>(
    message: &'a str,
    scheme: M3Scheme,
    alpha: f32,
) -> Container<'a, Message> {
    let a = alpha.clamp(0.0, 1.0);
    container(
        text(message)
            .font(FONT_MEDIUM)
            .size(14.5)
            .color(M3Scheme::with_alpha(scheme.inverse_on_surface, a)),
    )
    .padding(Padding::from([12, 20]))
    .style(move |_theme| container::Style {
        background: Some(Background::Color(M3Scheme::with_alpha(
            scheme.inverse_surface,
            a,
        ))),
        border: Border {
            radius: 10.0.into(),
            width: 0.0,
            color: Color::TRANSPARENT,
        },
        shadow: Shadow {
            color: M3Scheme::with_alpha(Color::BLACK, 0.24 * a),
            offset: Vector::new(0.0, 4.0),
            blur_radius: 14.0,
        },
        ..Default::default()
    })
}

/// Material Design 3 工具提示（Inverse Surface 浮動標籤，350ms 延遲顯示）。
pub fn m3_tooltip<'a, Message: 'a>(
    content: impl Into<Element<'a, Message>>,
    tip: impl Into<String>,
    position: tooltip::Position,
    scheme: M3Scheme,
) -> Element<'a, Message> {
    let tip_text = tip.into();
    tooltip(
        content,
        container(
            text(tip_text)
                .font(FONT_REGULAR)
                .size(13)
                .color(scheme.inverse_on_surface),
        )
        .padding(Padding::from([5, 10]))
        .style(move |_theme| container::Style {
            background: Some(Background::Color(scheme.inverse_surface)),
            border: Border {
                radius: 6.0.into(),
                width: 0.0,
                color: Color::TRANSPARENT,
            },
            shadow: Shadow {
                color: M3Scheme::with_alpha(Color::BLACK, 0.22),
                offset: Vector::new(0.0, 2.0),
                blur_radius: 6.0,
            },
            ..Default::default()
        }),
        position,
    )
    .delay(Duration::from_millis(350))
    .gap(6.0)
    .padding(0.0)
    .into()
}
