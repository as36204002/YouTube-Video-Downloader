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

fn youtube_regex() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r"(?i)^https?://(www\.|m\.|music\.)?(youtube\.com|youtu\.be)/")
            .expect("valid youtube regex")
    })
}

/// 從任意貼上或拖放文字中擷取去重後的 HTTP/HTTPS 網址清單，並移除尾端常見中英文標點。
pub fn extract_urls(text: &str) -> Vec<String> {
    if text.trim().is_empty() {
        return Vec::new();
    }

    let mut seen = HashSet::new();
    let mut result = Vec::new();

    for m in url_regex().find_iter(text) {
        let cleaned = m.as_str().trim_end_matches(TRAILING_PUNCTUATION);
        if is_valid_http_url(cleaned) && seen.insert(cleaned.to_string()) {
            result.push(cleaned.to_string());
        }
    }

    result
}

pub fn is_youtube_url(text: &str) -> bool {
    let trimmed = text.trim();
    !trimmed.is_empty() && youtube_regex().is_match(trimmed)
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
    fn is_youtube_url_detects_correctly() {
        assert!(is_youtube_url("https://www.youtube.com/watch?v=abc"));
        assert!(is_youtube_url("https://youtu.be/abc"));
        assert!(is_youtube_url("https://music.youtube.com/watch?v=abc"));
        assert!(is_youtube_url("https://m.youtube.com/shorts/abc"));
        assert!(!is_youtube_url("https://example.com/video"));
        assert!(!is_youtube_url("not a url"));
        assert!(!is_youtube_url(""));
    }
}
