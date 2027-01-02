use std::sync::Arc;

use iced::font::{Family, Weight};
use iced::theme::{self, Palette};
use iced::{Color, Font, Theme};

/// Google Material Design 3 官方繁體中文無襯線字體（思源黑體 Noto Sans TC，SIL OFL 1.1）。
/// 內嵌 Regular (400) 與 Medium (500) 以確保所有 Windows 環境絕不退回新細明體／細明體。
pub const NOTO_SANS_TC_REGULAR: &[u8] =
    include_bytes!("../../assets/fonts/NotoSansTC-Regular.otf");
pub const NOTO_SANS_TC_MEDIUM: &[u8] =
    include_bytes!("../../assets/fonts/NotoSansTC-Medium.otf");

pub const FONT_REGULAR: Font = Font::with_name("Noto Sans TC");
pub const FONT_MEDIUM: Font = Font {
    family: Family::Name("Noto Sans TC"),
    weight: Weight::Medium,
    ..Font::DEFAULT
};

/// Material Design 3 正統藍調 Baseline 色彩系統（HCT Tonal Surface 層級），支援淺色與深色平滑內插過渡。
#[derive(Debug, Clone, Copy)]
pub struct M3Scheme {
    pub is_dark: bool,

    // Surface Tonal 層級（M3 核心：以明度階梯取代傳統厚重陰影）
    pub surface: Color,
    pub surface_container_lowest: Color,
    pub surface_container_low: Color,
    pub surface_container: Color,
    pub surface_container_high: Color,
    pub surface_container_highest: Color,

    // Content & Outline
    pub on_surface: Color,
    pub on_surface_variant: Color,
    pub outline: Color,
    pub outline_variant: Color,

    // Primary（Google Material 3 Baseline Blue）
    pub primary: Color,
    pub on_primary: Color,
    pub primary_container: Color,
    pub on_primary_container: Color,

    // Secondary（Tonal Containers / Segmented / Filter Chips）
    pub secondary_container: Color,
    pub on_secondary_container: Color,

    // Tertiary（M3 Success / Completed 語意綠）
    pub tertiary: Color,
    pub on_tertiary: Color,
    pub tertiary_container: Color,
    pub on_tertiary_container: Color,

    // Error（M3 Error / Stop 語意紅）
    pub error: Color,
    pub on_error: Color,
    pub error_container: Color,
    pub on_error_container: Color,

    // Bilibili 與擴充平台徽章（M3 Tonal Containers，高對比且不破壞藍調主視覺）
    pub bili_container: Color,
    pub on_bili_container: Color,
    pub twitch_container: Color,
    pub on_twitch_container: Color,
    pub ig_container: Color,
    pub on_ig_container: Color,
    pub tiktok_container: Color,
    pub on_tiktok_container: Color,
    pub nico_container: Color,
    pub on_nico_container: Color,

    // Inverse（M3 Snackbar）& Scrim
    pub inverse_surface: Color,
    pub inverse_on_surface: Color,
    pub scrim: Color,
}

const fn rgb(hex: u32) -> Color {
    Color {
        r: ((hex >> 16) & 0xFF) as f32 / 255.0,
        g: ((hex >> 8) & 0xFF) as f32 / 255.0,
        b: (hex & 0xFF) as f32 / 255.0,
        a: 1.0,
    }
}

const fn rgba(hex: u32, a: f32) -> Color {
    Color {
        r: ((hex >> 16) & 0xFF) as f32 / 255.0,
        g: ((hex >> 8) & 0xFF) as f32 / 255.0,
        b: (hex & 0xFF) as f32 / 255.0,
        a,
    }
}

impl M3Scheme {
    /// Material Design 3 藍調 Baseline 淺色配置
    pub const LIGHT: Self = Self {
        is_dark: false,
        surface: rgb(0xF8F9FC),
        surface_container_lowest: rgb(0xFFFFFF),
        surface_container_low: rgb(0xF2F4F9),
        surface_container: rgb(0xECEFF6),
        surface_container_high: rgb(0xE6EAF2),
        surface_container_highest: rgb(0xE0E4ED),

        on_surface: rgb(0x191C20),
        on_surface_variant: rgb(0x44474E),
        outline: rgb(0x74777F),
        outline_variant: rgb(0xC4C6D0),

        primary: rgb(0x0B57D0),
        on_primary: rgb(0xFFFFFF),
        primary_container: rgb(0xD3E3FD),
        on_primary_container: rgb(0x041E49),

        secondary_container: rgb(0xC2E7FF),
        on_secondary_container: rgb(0x001D35),

        tertiary: rgb(0x146C2E),
        on_tertiary: rgb(0xFFFFFF),
        tertiary_container: rgb(0xC4EED0),
        on_tertiary_container: rgb(0x072711),

        error: rgb(0xB3261E),
        on_error: rgb(0xFFFFFF),
        error_container: rgb(0xF9DEDC),
        on_error_container: rgb(0x410E0B),

        bili_container: rgb(0xFFD9E2),
        on_bili_container: rgb(0x3E001D),
        twitch_container: rgb(0xEDE2FF),
        on_twitch_container: rgb(0x31006B),
        ig_container: rgb(0xFFDBCF),
        on_ig_container: rgb(0x451200),
        tiktok_container: rgb(0xCCF2EE),
        on_tiktok_container: rgb(0x003330),
        nico_container: rgb(0xFFEAC2),
        on_nico_container: rgb(0x3B2600),

        inverse_surface: rgb(0x2E3135),
        inverse_on_surface: rgb(0xF0F1F5),
        scrim: rgba(0x000000, 0.34),
    };

    /// Material Design 3 藍調 Baseline 深色配置
    pub const DARK: Self = Self {
        is_dark: true,
        surface: rgb(0x111318),
        surface_container_lowest: rgb(0x0C0E13),
        surface_container_low: rgb(0x191C20),
        surface_container: rgb(0x1E2025),
        surface_container_high: rgb(0x282A30),
        surface_container_highest: rgb(0x33353B),

        on_surface: rgb(0xE2E2E9),
        on_surface_variant: rgb(0xC4C6D0),
        outline: rgb(0x8E9099),
        outline_variant: rgb(0x44474E),

        primary: rgb(0xA8C7FA),
        on_primary: rgb(0x062E6F),
        primary_container: rgb(0x0842A0),
        on_primary_container: rgb(0xD3E3FD),

        secondary_container: rgb(0x004A77),
        on_secondary_container: rgb(0xC2E7FF),

        tertiary: rgb(0x6DD58C),
        on_tertiary: rgb(0x0A3818),
        tertiary_container: rgb(0x0F5223),
        on_tertiary_container: rgb(0xC4EED0),

        error: rgb(0xF2B8B5),
        on_error: rgb(0x601410),
        error_container: rgb(0x8C1D18),
        on_error_container: rgb(0xF9DEDC),

        bili_container: rgb(0x632B3E),
        on_bili_container: rgb(0xFFD9E2),
        twitch_container: rgb(0x49316E),
        on_twitch_container: rgb(0xEDE2FF),
        ig_container: rgb(0x663022),
        on_ig_container: rgb(0xFFDBCF),
        tiktok_container: rgb(0x1B4D48),
        on_tiktok_container: rgb(0xCCF2EE),
        nico_container: rgb(0x573F14),
        on_nico_container: rgb(0xFFEAC2),

        inverse_surface: rgb(0xE2E2E9),
        inverse_on_surface: rgb(0x2E3135),
        scrim: rgba(0x000000, 0.52),
    };

    /// 依 `dark_t` (`0.0` 淺色 → `1.0` 深色) 平滑內插整套 M3 色碼，用於主題切換 60fps 過場動畫。
    pub fn interpolated(dark_t: f32) -> Self {
        let t = dark_t.clamp(0.0, 1.0);
        if t <= 0.0001 {
            return Self::LIGHT;
        }
        if t >= 0.9999 {
            return Self::DARK;
        }
        let l = Self::LIGHT;
        let d = Self::DARK;
        Self {
            is_dark: t >= 0.5,
            surface: lerp_color(l.surface, d.surface, t),
            surface_container_lowest: lerp_color(
                l.surface_container_lowest,
                d.surface_container_lowest,
                t,
            ),
            surface_container_low: lerp_color(l.surface_container_low, d.surface_container_low, t),
            surface_container: lerp_color(l.surface_container, d.surface_container, t),
            surface_container_high: lerp_color(
                l.surface_container_high,
                d.surface_container_high,
                t,
            ),
            surface_container_highest: lerp_color(
                l.surface_container_highest,
                d.surface_container_highest,
                t,
            ),
            on_surface: lerp_color(l.on_surface, d.on_surface, t),
            on_surface_variant: lerp_color(l.on_surface_variant, d.on_surface_variant, t),
            outline: lerp_color(l.outline, d.outline, t),
            outline_variant: lerp_color(l.outline_variant, d.outline_variant, t),
            primary: lerp_color(l.primary, d.primary, t),
            on_primary: lerp_color(l.on_primary, d.on_primary, t),
            primary_container: lerp_color(l.primary_container, d.primary_container, t),
            on_primary_container: lerp_color(l.on_primary_container, d.on_primary_container, t),
            secondary_container: lerp_color(l.secondary_container, d.secondary_container, t),
            on_secondary_container: lerp_color(
                l.on_secondary_container,
                d.on_secondary_container,
                t,
            ),
            tertiary: lerp_color(l.tertiary, d.tertiary, t),
            on_tertiary: lerp_color(l.on_tertiary, d.on_tertiary, t),
            tertiary_container: lerp_color(l.tertiary_container, d.tertiary_container, t),
            on_tertiary_container: lerp_color(l.on_tertiary_container, d.on_tertiary_container, t),
            error: lerp_color(l.error, d.error, t),
            on_error: lerp_color(l.on_error, d.on_error, t),
            error_container: lerp_color(l.error_container, d.error_container, t),
            on_error_container: lerp_color(l.on_error_container, d.on_error_container, t),
            bili_container: lerp_color(l.bili_container, d.bili_container, t),
            on_bili_container: lerp_color(l.on_bili_container, d.on_bili_container, t),
            twitch_container: lerp_color(l.twitch_container, d.twitch_container, t),
            on_twitch_container: lerp_color(l.on_twitch_container, d.on_twitch_container, t),
            ig_container: lerp_color(l.ig_container, d.ig_container, t),
            on_ig_container: lerp_color(l.on_ig_container, d.on_ig_container, t),
            tiktok_container: lerp_color(l.tiktok_container, d.tiktok_container, t),
            on_tiktok_container: lerp_color(l.on_tiktok_container, d.on_tiktok_container, t),
            nico_container: lerp_color(l.nico_container, d.nico_container, t),
            on_nico_container: lerp_color(l.on_nico_container, d.on_nico_container, t),
            inverse_surface: lerp_color(l.inverse_surface, d.inverse_surface, t),
            inverse_on_surface: lerp_color(l.inverse_on_surface, d.inverse_on_surface, t),
            scrim: lerp_color(l.scrim, d.scrim, t),
        }
    }

    /// 取得各影音平台徽章對應的 M3 Tonal `(背景色, 前景色)`。
    pub fn platform_badge_colors(
        &self,
        platform: crate::core::url_extractor::VideoPlatform,
    ) -> (Color, Color) {
        use crate::core::url_extractor::VideoPlatform;
        match platform {
            VideoPlatform::YouTube => (self.surface_container_highest, self.on_surface_variant),
            VideoPlatform::Bilibili => (self.bili_container, self.on_bili_container),
            VideoPlatform::X => (self.surface_container_highest, self.on_surface),
            VideoPlatform::Twitch => (self.twitch_container, self.on_twitch_container),
            VideoPlatform::Instagram => (self.ig_container, self.on_ig_container),
            VideoPlatform::TikTok => (self.tiktok_container, self.on_tiktok_container),
            VideoPlatform::Niconico => (self.nico_container, self.on_nico_container),
            VideoPlatform::Other => (self.surface_container_high, self.on_surface_variant),
        }
    }

    /// M3 標準 State Layer 疊加（Hover = 0.08、Pressed/Focused = 0.12）
    pub fn state_layer(base: Color, content: Color, opacity: f32) -> Color {
        lerp_color(base, content, opacity.clamp(0.0, 1.0))
    }

    pub fn with_alpha(color: Color, alpha: f32) -> Color {
        Color {
            a: alpha.clamp(0.0, 1.0),
            ..color
        }
    }

    pub fn to_iced_theme(self) -> Theme {
        let name = if self.is_dark {
            "Material 3 Dark"
        } else {
            "Material 3 Light"
        };
        Theme::Custom(Arc::new(theme::Custom::new(
            name.to_string(),
            Palette {
                background: self.surface,
                text: self.on_surface,
                primary: self.primary,
                success: self.tertiary,
                warning: self.primary,
                danger: self.error,
            },
        )))
    }
}

pub fn lerp_color(a: Color, b: Color, t: f32) -> Color {
    let t = t.clamp(0.0, 1.0);
    Color {
        r: a.r + (b.r - a.r) * t,
        g: a.g + (b.g - a.g) * t,
        b: a.b + (b.b - a.b) * t,
        a: a.a + (b.a - a.a) * t,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn interpolated_endpoints_match_light_and_dark() {
        let light = M3Scheme::interpolated(0.0);
        assert!(!light.is_dark);
        assert_eq!(light.surface, M3Scheme::LIGHT.surface);

        let dark = M3Scheme::interpolated(1.0);
        assert!(dark.is_dark);
        assert_eq!(dark.surface, M3Scheme::DARK.surface);

        let mid = M3Scheme::interpolated(0.5);
        assert!(mid.surface.r > dark.surface.r && mid.surface.r < light.surface.r);
    }

    #[test]
    fn state_layer_blends_deterministically() {
        let blended = M3Scheme::state_layer(Color::WHITE, Color::BLACK, 0.1);
        assert!((blended.r - 0.9).abs() < 0.001);
    }

    #[test]
    fn embedded_noto_sans_tc_fonts_have_valid_otf_headers() {
        assert!(NOTO_SANS_TC_REGULAR.starts_with(b"OTTO"));
        assert!(NOTO_SANS_TC_MEDIUM.starts_with(b"OTTO"));
        assert!(NOTO_SANS_TC_REGULAR.len() > 1_000_000);
        assert!(NOTO_SANS_TC_MEDIUM.len() > 1_000_000);
    }
}
