use std::collections::HashSet;
use std::sync::OnceLock;

use regex::Regex;

const TRAILING_PUNCTUATION: &[char] = &[
    '.', ',', ')', ']', ';', ':', '!', '?', '。', '，', '、', '；', '：', '！', '？', '）', '】',
    '》', '」', '』',
];

fn url_regex() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r#"https?://[^\s<>"'，。、；：！？（）【】《》「」『』]+"#)
            .expect("valid url regex")
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VideoPlatform {
    YouTube,
    Bilibili,
    Other,
}

impl VideoPlatform {
    pub fn label(self) -> &'static str {
        match self {
            Self::YouTube => "YouTube",
            Self::Bilibili => "Bilibili",
            Self::Other => "其他",
        }
    }
}

fn youtube_regex() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r"(?i)^https?://(?:www\.|m\.|music\.)?(?:youtube(?:-nocookie)?\.com|youtu\.be)/")
            .expect("valid youtube regex")
    })
}

fn bilibili_regex() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r"(?i)^https?://(?:[a-z0-9-]+\.)*(?:bilibili\.com|bilibili\.tv|b23\.tv|bili2233\.cn)/")
            .expect("valid bilibili regex")
    })
}

fn bv_id_regex() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"[Bb][Vv]1[1-9A-HJ-NP-Za-km-z]{9}").expect("valid bv id regex"))
}

fn bilibili_locale_path_regex() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(
            r"(?i)^(https?://(?:www\.|m\.)?bilibili\.com)/(?:zh-(?:hant|hans|tw|cn|hk)|en|ja|ko|th|vi|id|ms)/(video|bangumi|festival)/",
        )
        .expect("valid bilibili locale path regex")
    })
}

fn normalize_extracted_url(url: &str) -> String {
    // Bilibili 海外自動跳轉的語系路徑（如 /zh-Hant/video/BV...）會導致 yt-dlp BiliBiliIE 無法匹配；
    // 僅正規化 bilibili.com（保留 bilibili.tv 原生語系路徑）。
    bilibili_locale_path_regex()
        .replace(url, "$1/$2/")
        .into_owned()
}

/// 從任意貼上或拖放文字中擷取去重後的 HTTP/HTTPS 網址清單，並移除尾端常見中英文標點；
/// 亦支援將獨立出現的 Bilibili BV 號（例如 `BV1GJ411x7h7`）自動展開為完整影片網址。
pub fn extract_urls(text: &str) -> Vec<String> {
    if text.trim().is_empty() {
        return Vec::new();
    }

    let mut matches: Vec<(usize, String)> = Vec::new();
    let mut url_spans: Vec<(usize, usize)> = Vec::new();

    for m in url_regex().find_iter(text) {
        url_spans.push((m.start(), m.end()));
        let cleaned = m.as_str().trim_end_matches(TRAILING_PUNCTUATION);
        if is_valid_http_url(cleaned) {
            matches.push((m.start(), normalize_extracted_url(cleaned)));
        }
    }

    for m in bv_id_regex().find_iter(text) {
        let start = m.start();
        let end = m.end();

        // 若 BV 號已位於已擷取的網址內，不可重複展開
        if url_spans
            .iter()
            .any(|&(u_start, u_end)| start >= u_start && end <= u_end)
        {
            continue;
        }

        // 確認前後非 ASCII 英數字或底線，避免誤判任意英數雜湊字串
        let prev_is_word = text[..start]
            .chars()
            .next_back()
            .is_some_and(|c| c.is_ascii_alphanumeric() || c == '_');
        let next_is_word = text[end..]
            .chars()
            .next()
            .is_some_and(|c| c.is_ascii_alphanumeric() || c == '_');
        if prev_is_word || next_is_word {
            continue;
        }

        let normalized_bv = format!("BV{}", &m.as_str()[2..]);
        matches.push((start, format!("https://www.bilibili.com/video/{normalized_bv}")));
    }

    matches.sort_by_key(|(pos, _)| *pos);

    let mut seen = HashSet::new();
    let mut result = Vec::new();
    for (_, url) in matches {
        if seen.insert(url.clone()) {
            result.push(url);
        }
    }

    result
}

pub fn is_youtube_url(text: &str) -> bool {
    let trimmed = text.trim();
    !trimmed.is_empty() && youtube_regex().is_match(trimmed)
}

pub fn is_bilibili_url(text: &str) -> bool {
    let trimmed = text.trim();
    !trimmed.is_empty() && bilibili_regex().is_match(trimmed)
}

pub fn detect_platform(url: &str) -> VideoPlatform {
    if is_youtube_url(url) {
        VideoPlatform::YouTube
    } else if is_bilibili_url(url) {
        VideoPlatform::Bilibili
    } else {
        VideoPlatform::Other
    }
}

pub fn is_supported_video_url(text: &str) -> bool {
    matches!(
        detect_platform(text),
        VideoPlatform::YouTube | VideoPlatform::Bilibili
    )
}

fn is_valid_http_url(candidate: &str) -> bool {
    let rest = if let Some(r) = candidate.strip_prefix("https://") {
        r
    } else if let Some(r) = candidate.strip_prefix("http://") {
        r
    } else {
        return false;
    };

    let host = rest.split(['/', '?', '#']).next().unwrap_or("");
    !host.is_empty() && !host.starts_with('.')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extract_urls_deduplicates_and_strips_chinese_and_ascii_punctuation() {
        let input = "推薦你看這個（https://youtu.be/abc12345678），還有 https://www.youtube.com/watch?v=xyz98765432。以及重複 https://youtu.be/abc12345678！";
        let urls = extract_urls(input);
        assert_eq!(
            vec![
                "https://youtu.be/abc12345678",
                "https://www.youtube.com/watch?v=xyz98765432"
            ],
            urls
        );
    }

    #[test]
    fn extract_urls_handles_bilibili_share_text_and_bare_bv_ids() {
        let input = "【精彩片段】https://b23.tv/abc1234！另外推薦 BV1GJ411x7h7 與完整連結 https://www.bilibili.com/video/BV1xx411c7mD?p=2，以及小寫 bv1GJ411x7h7。";
        let urls = extract_urls(input);
        assert_eq!(
            vec![
                "https://b23.tv/abc1234",
                "https://www.bilibili.com/video/BV1GJ411x7h7",
                "https://www.bilibili.com/video/BV1xx411c7mD?p=2",
            ],
            urls
        );
    }

    #[test]
    fn extract_urls_ignores_bv_inside_longer_ascii_tokens_and_existing_urls() {
        let input = "prefixBV1GJ411x7h7 BV1GJ411x7h7suffix https://b23.tv/BV1xx411c7mD";
        let urls = extract_urls(input);
        assert_eq!(vec!["https://b23.tv/BV1xx411c7mD"], urls);
    }

    #[test]
    fn extract_urls_normalizes_localized_bilibili_com_urls_only() {
        let input = "https://www.bilibili.com/zh-Hant/video/BV1zu411f7Yp/?p=2 \
                     https://www.bilibili.com/zh-Hans/bangumi/play/ep12345 \
                     https://www.bilibili.com/en/video/BV1PHpX6EEEF/ \
                     https://www.bilibili.tv/en/video/12345";
        let urls = extract_urls(input);
        assert_eq!(
            vec![
                "https://www.bilibili.com/video/BV1zu411f7Yp/?p=2",
                "https://www.bilibili.com/bangumi/play/ep12345",
                "https://www.bilibili.com/video/BV1PHpX6EEEF/",
                "https://www.bilibili.tv/en/video/12345",
            ],
            urls
        );
    }

    #[test]
    fn is_youtube_url_detects_correctly() {
        assert!(is_youtube_url("https://www.youtube.com/watch?v=abc"));
        assert!(is_youtube_url("https://youtu.be/abc"));
        assert!(is_youtube_url("https://music.youtube.com/watch?v=abc"));
        assert!(is_youtube_url("https://m.youtube.com/shorts/abc"));
        assert!(!is_youtube_url("https://www.bilibili.com/video/BV1GJ411x7h7"));
        assert!(!is_youtube_url("https://example.com/video"));
        assert!(!is_youtube_url("not a url"));
        assert!(!is_youtube_url(""));
    }

    #[test]
    fn is_bilibili_url_and_detect_platform_work_for_all_domains() {
        assert!(is_bilibili_url(
            "https://www.bilibili.com/video/BV1GJ411x7h7"
        ));
        assert!(is_bilibili_url(
            "https://www.bilibili.com/video/BV1GJ411x7h7?p=3"
        ));
        assert!(is_bilibili_url(
            "https://www.bilibili.com/bangumi/play/ep123456"
        ));
        assert!(is_bilibili_url("https://m.bilibili.com/video/BV1GJ411x7h7"));
        assert!(is_bilibili_url("https://space.bilibili.com/123456/video"));
        assert!(is_bilibili_url("https://b23.tv/AbCdEfG"));
        assert!(is_bilibili_url("https://bili2233.cn/AbCdEfG"));
        assert!(is_bilibili_url("https://www.bilibili.tv/en/video/12345"));

        assert!(!is_bilibili_url("https://notbilibili.com/video/123"));
        assert!(!is_bilibili_url("https://youtu.be/abc"));
        assert!(!is_bilibili_url(""));

        assert_eq!(
            VideoPlatform::YouTube,
            detect_platform("https://youtu.be/dQw4w9WgXcQ")
        );
        assert_eq!(
            VideoPlatform::Bilibili,
            detect_platform("https://b23.tv/abc1234")
        );
        assert_eq!(
            VideoPlatform::Other,
            detect_platform("https://notbilibili.com/video/123")
        );
        assert!(is_supported_video_url("https://b23.tv/abc1234"));
        assert!(is_supported_video_url("https://youtu.be/abc"));
        assert!(!is_supported_video_url("https://example.com/video"));
    }
}
