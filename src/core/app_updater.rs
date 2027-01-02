use std::time::Duration;

use reqwest::{Client, redirect::Policy};

use crate::core::user_agent;

pub const APP_REPO: &str = "as36204002/YouTube-Video-Downloader";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppUpdateInfo {
    pub latest_tag: String,
    pub release_url: String,
}

/// 透過 GitHub Release 轉址檢查應用程式本體是否有新版本（免消耗 API Rate Limit）。
pub async fn check_latest_release(current_version: &str) -> Result<Option<AppUpdateInfo>, String> {
    let client = Client::builder()
        .user_agent(user_agent())
        .redirect(Policy::none())
        .timeout(Duration::from_secs(10))
        .build()
        .map_err(|e| format!("建立檢查更新連線失敗：{e}"))?;

    let latest_url = format!("https://github.com/{APP_REPO}/releases/latest");
    let resp = client
        .head(&latest_url)
        .send()
        .await
        .map_err(|e| format!("連線至 GitHub 檢查版本失敗：{e}"))?;

    let Some(loc) = resp.headers().get(reqwest::header::LOCATION) else {
        return Ok(None);
    };
    let Ok(loc_str) = loc.to_str() else {
        return Ok(None);
    };

    let marker = "/releases/tag/";
    let Some(idx) = loc_str.to_ascii_lowercase().find(marker) else {
        return Ok(None);
    };

    let tag = loc_str[idx + marker.len()..].trim_matches('/');
    if tag.is_empty() || !is_newer_version(tag, current_version) {
        return Ok(None);
    }

    Ok(Some(AppUpdateInfo {
        latest_tag: tag.to_string(),
        release_url: format!("https://github.com/{APP_REPO}/releases/tag/{tag}"),
    }))
}

pub fn parse_semver(raw: &str) -> Option<(u64, u64, u64)> {
    let trimmed = raw.trim();
    let stripped = trimmed
        .strip_prefix('v')
        .or_else(|| trimmed.strip_prefix('V'))
        .unwrap_or(trimmed);
    let core = stripped.split(['-', '+']).next()?;
    let mut parts = core.split('.');
    let major = parts.next()?.parse::<u64>().ok()?;
    let minor = parts.next()?.parse::<u64>().ok()?;
    let patch = parts.next()?.parse::<u64>().ok()?;
    if parts.next().is_some() {
        return None;
    }
    Some((major, minor, patch))
}

pub fn is_newer_version(latest: &str, current: &str) -> bool {
    let Some(l) = parse_semver(latest) else {
        return false;
    };
    let Some(c) = parse_semver(current) else {
        return false;
    };
    l > c
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_semver_and_compares_versions() {
        assert_eq!(Some((2, 2, 0)), parse_semver("v2.2.0"));
        assert_eq!(Some((2, 10, 3)), parse_semver("2.10.3"));
        assert_eq!(Some((1, 2, 1)), parse_semver("V1.2.1-beta.1"));
        assert_eq!(None, parse_semver("latest"));
        assert_eq!(None, parse_semver("2.2"));
        assert_eq!(None, parse_semver("2.2.0.1"));

        assert!(is_newer_version("v2.2.0", "2.1.0"));
        assert!(is_newer_version("v2.10.0", "v2.2.0"));
        assert!(is_newer_version("v3.0.0", "2.9.9"));
        assert!(!is_newer_version("v2.2.0", "2.2.0"));
        assert!(!is_newer_version("v2.1.0", "2.2.0"));
        assert!(!is_newer_version("nightly", "2.2.0"));
    }
}
