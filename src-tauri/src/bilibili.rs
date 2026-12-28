use crate::models::AuthOptions;
use anyhow::{anyhow, Context, Result};
use regex::Regex;
use reqwest::{header, Client};
use serde_json::Value;
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
    time::Duration,
};

const USER_AGENT: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36";
const MIXIN_KEY_ENC_TAB: [usize; 64] = [
    46, 47, 18, 2, 53, 8, 23, 32, 15, 50, 10, 31, 58, 3, 45, 35, 27, 43, 5, 49, 33, 9, 42, 19, 29,
    28, 14, 39, 12, 38, 41, 13, 37, 48, 7, 16, 24, 55, 40, 61, 26, 17, 0, 1, 60, 51, 30, 4, 22, 25,
    54, 21, 56, 59, 6, 63, 57, 62, 11, 36, 20, 34, 44, 52,
];

pub async fn download_subtitles(
    webpage_url: &str,
    source_id: &str,
    media_path: &Path,
    auth: &AuthOptions,
    requested_languages: &[String],
) -> Result<Vec<PathBuf>> {
    let cookie = read_bilibili_cookie_header(auth.cookie_file.as_deref()).await?;
    let client = build_client(cookie.as_deref())?;
    let (bvid, cid) = resolve_video_identity(&client, webpage_url, source_id).await?;
    let subtitles = fetch_subtitle_entries(&client, &bvid, cid).await?;
    let mut files = Vec::new();

    for (index, entry) in subtitles.into_iter().enumerate() {
        let language = entry
            .get("lan")
            .and_then(Value::as_str)
            .unwrap_or("unknown");
        if !should_download_language(language, requested_languages, index) {
            continue;
        }
        let subtitle_url = entry
            .get("subtitle_url")
            .and_then(Value::as_str)
            .filter(|value| !value.trim().is_empty())
            .ok_or_else(|| anyhow!("Bilibili subtitle entry has no URL"))?;
        let subtitle_url = if subtitle_url.starts_with("//") {
            format!("https:{subtitle_url}")
        } else {
            subtitle_url.to_string()
        };
        let data = get_json(&client, &subtitle_url).await?;
        let srt = subtitle_json_to_srt(&data);
        if srt.is_empty() {
            continue;
        }
        let output = subtitle_output_path(media_path, language);
        tokio::fs::write(&output, srt)
            .await
            .with_context(|| format!("write subtitle {}", output.display()))?;
        files.push(output);
    }

    Ok(files)
}

fn build_client(cookie: Option<&str>) -> Result<Client> {
    let mut headers = header::HeaderMap::new();
    headers.insert(
        header::USER_AGENT,
        header::HeaderValue::from_static(USER_AGENT),
    );
    headers.insert(
        header::REFERER,
        header::HeaderValue::from_static("https://www.bilibili.com/"),
    );
    if let Some(cookie) = cookie.filter(|value| !value.is_empty()) {
        headers.insert(
            header::COOKIE,
            header::HeaderValue::from_str(cookie).context("invalid Bilibili cookie header")?,
        );
    }
    Client::builder()
        .default_headers(headers)
        .timeout(Duration::from_secs(20))
        .build()
        .context("create Bilibili HTTP client")
}

async fn read_bilibili_cookie_header(cookie_file: Option<&str>) -> Result<Option<String>> {
    let Some(cookie_file) = cookie_file.filter(|value| !value.trim().is_empty()) else {
        return Ok(None);
    };
    let text = tokio::fs::read_to_string(cookie_file)
        .await
        .with_context(|| format!("read cookie file {cookie_file}"))?;
    Ok(parse_bilibili_cookie_header(&text))
}

fn parse_bilibili_cookie_header(text: &str) -> Option<String> {
    let mut cookies = BTreeMap::new();
    for raw_line in text.lines() {
        let line = raw_line.strip_prefix("#HttpOnly_").unwrap_or(raw_line);
        if line.trim().is_empty() || line.starts_with('#') {
            continue;
        }
        let columns: Vec<&str> = line.split('\t').collect();
        if columns.len() < 7 || !columns[0].to_ascii_lowercase().ends_with("bilibili.com") {
            continue;
        }
        let name = columns[5].trim();
        let value = columns[6].trim();
        if !name.is_empty() {
            cookies.insert(name.to_string(), value.to_string());
        }
    }
    if cookies.is_empty() {
        return None;
    }
    Some(
        cookies
            .into_iter()
            .map(|(name, value)| format!("{name}={value}"))
            .collect::<Vec<_>>()
            .join("; "),
    )
}

async fn resolve_video_identity(
    client: &Client,
    webpage_url: &str,
    source_id: &str,
) -> Result<(String, u64)> {
    if let Some(bvid) = extract_bvid(source_id).or_else(|| extract_bvid(webpage_url)) {
        return fetch_page_identity(client, &format!("bvid={bvid}"), page_number(webpage_url))
            .await;
    }
    if let Some(aid) = capture_id(webpage_url, r"(?i)/video/av(\d+)") {
        return fetch_page_identity(client, &format!("aid={aid}"), page_number(webpage_url)).await;
    }
    fetch_bangumi_identity(client, webpage_url).await
}

async fn fetch_page_identity(client: &Client, query: &str, page: usize) -> Result<(String, u64)> {
    // The `view` endpoint answers HTTP 412 to visitors without cookies; the page list does not.
    let url = format!("https://api.bilibili.com/x/player/pagelist?{query}");
    let cid = page_cid(&get_api_json(client, &url).await?, page)?;
    if let Some(bvid) = query.strip_prefix("bvid=") {
        return Ok((bvid.to_string(), cid));
    }
    let url = format!("https://api.bilibili.com/x/player/v2?{query}&cid={cid}");
    let player = get_api_json(client, &url).await?;
    let bvid = player
        .pointer("/data/bvid")
        .and_then(Value::as_str)
        .filter(|value| !value.is_empty())
        .ok_or_else(|| anyhow!("Bilibili player response has no bvid"))?;
    Ok((bvid.to_string(), cid))
}

fn page_cid(response: &Value, page: usize) -> Result<u64> {
    let pages = response
        .get("data")
        .and_then(Value::as_array)
        .ok_or_else(|| anyhow!("Bilibili page list has no pages"))?;
    pages
        .get(page.saturating_sub(1))
        .or_else(|| pages.first())
        .and_then(|value| value.get("cid"))
        .and_then(Value::as_u64)
        .ok_or_else(|| anyhow!("Bilibili page list has no cid"))
}

async fn fetch_bangumi_identity(client: &Client, webpage_url: &str) -> Result<(String, u64)> {
    let episode_id = capture_id(webpage_url, r"(?i)/bangumi/play/ep(\d+)");
    let season_id = capture_id(webpage_url, r"(?i)/bangumi/play/ss(\d+)");
    let media_id = capture_id(webpage_url, r"(?i)/bangumi/media/md(\d+)");
    let query = if let Some(episode_id) = episode_id.as_deref() {
        format!("ep_id={episode_id}")
    } else if let Some(season_id) = season_id {
        format!("season_id={season_id}")
    } else if let Some(media_id) = media_id {
        let review = get_api_json(
            client,
            &format!("https://api.bilibili.com/pgc/review/user?media_id={media_id}"),
        )
        .await?;
        let season_id = review
            .pointer("/result/media/season_id")
            .and_then(Value::as_u64)
            .ok_or_else(|| anyhow!("Bilibili media response has no season id"))?;
        format!("season_id={season_id}")
    } else {
        return Err(anyhow!("cannot determine Bilibili video identity"));
    };
    let response = get_api_json(
        client,
        &format!("https://api.bilibili.com/pgc/view/web/season?{query}"),
    )
    .await?;
    let mut episodes = response
        .pointer("/result/episodes")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    if let Some(sections) = response
        .pointer("/result/section")
        .and_then(Value::as_array)
    {
        for section in sections {
            if let Some(section_episodes) = section.get("episodes").and_then(Value::as_array) {
                episodes.extend(section_episodes.iter().cloned());
            }
        }
    }
    let selected = episode_id
        .as_deref()
        .and_then(|target| {
            episodes.iter().find(|episode| {
                ["id", "ep_id"]
                    .iter()
                    .filter_map(|key| episode.get(*key))
                    .any(|value| {
                        value.as_u64().map(|id| id.to_string()) == Some(target.to_string())
                    })
            })
        })
        .or_else(|| episodes.first())
        .ok_or_else(|| anyhow!("Bilibili season response has no episodes"))?;
    let bvid = selected
        .get("bvid")
        .and_then(Value::as_str)
        .filter(|value| !value.is_empty())
        .ok_or_else(|| anyhow!("Bilibili episode has no bvid"))?;
    let cid = selected
        .get("cid")
        .and_then(Value::as_u64)
        .ok_or_else(|| anyhow!("Bilibili episode has no cid"))?;
    Ok((bvid.to_string(), cid))
}

async fn fetch_subtitle_entries(client: &Client, bvid: &str, cid: u64) -> Result<Vec<Value>> {
    let url = format!("https://api.bilibili.com/x/player/v2?bvid={bvid}&cid={cid}");
    let mut login_required = false;
    if let Ok(response) = get_api_json(client, &url).await {
        let entries = subtitle_entries(&response);
        if !entries.is_empty() {
            return Ok(entries);
        }
        login_required = subtitles_require_login(&response);
    }
    let signed_url = signed_player_url(client, bvid, cid).await?;
    let response = get_api_json(client, &signed_url).await?;
    let entries = subtitle_entries(&response);
    if entries.is_empty() && (login_required || subtitles_require_login(&response)) {
        return Err(anyhow!(
            "login required: Bilibili only lists these subtitles after signing in"
        ));
    }
    Ok(entries)
}

fn subtitles_require_login(response: &Value) -> bool {
    response
        .pointer("/data/need_login_subtitle")
        .and_then(Value::as_bool)
        .unwrap_or(false)
}

fn subtitle_entries(response: &Value) -> Vec<Value> {
    response
        .pointer("/data/subtitle/subtitles")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default()
}

async fn signed_player_url(client: &Client, bvid: &str, cid: u64) -> Result<String> {
    // Visitors get code -101 here, but the response still carries the keys.
    let nav = get_json(client, "https://api.bilibili.com/x/web-interface/nav").await?;
    let img_key = wbi_key(&nav, "/data/wbi_img/img_url")?;
    let sub_key = wbi_key(&nav, "/data/wbi_img/sub_url")?;
    let source_key = format!("{img_key}{sub_key}");
    let source_chars: Vec<char> = source_key.chars().collect();
    let mixin_key: String = MIXIN_KEY_ENC_TAB
        .iter()
        .filter_map(|index| source_chars.get(*index))
        .take(32)
        .collect();
    let mut params = BTreeMap::from([
        ("bvid".to_string(), bvid.to_string()),
        ("cid".to_string(), cid.to_string()),
        ("dm_img_list".to_string(), "[]".to_string()),
        (
            "dm_img_str".to_string(),
            "V2ViR0wgMS4wIChPcGVuR0wgRVMgMi4wIENocm9taXVtKQ".to_string(),
        ),
        (
            "dm_cover_img_str".to_string(),
            "QU5HTEUgKE5WSURJQSwgTlZJRElBIEdlRm9yY2UgUlRYIDQwNjAgTGFwdG9wIEdQVSAoMHgwMDAwMjhFMCkgRGlyZWN0M0QxMSB2c181XzAgcHNfNV8wLCBEM0QxMSlHb29nbGUgSW5jLiAoTlZJRElBKQ".to_string(),
        ),
        (
            "dm_img_inter".to_string(),
            r#"{"ds":[],"wh":[5231,6067,75],"of":[475,950,475]}"#.to_string(),
        ),
        ("wts".to_string(), chrono::Utc::now().timestamp().to_string()),
    ]);
    let query = encode_params(&params);
    let signature = format!("{:x}", md5::compute(format!("{query}{mixin_key}")));
    params.insert("w_rid".to_string(), signature);
    Ok(format!(
        "https://api.bilibili.com/x/player/wbi/v2?{}",
        encode_params(&params)
    ))
}

fn wbi_key(response: &Value, pointer: &str) -> Result<String> {
    response
        .pointer(pointer)
        .and_then(Value::as_str)
        .and_then(|url| url.rsplit('/').next())
        .and_then(|name| name.split('.').next())
        .map(str::to_string)
        .ok_or_else(|| anyhow!("Bilibili nav response has no WBI key"))
}

fn encode_params(params: &BTreeMap<String, String>) -> String {
    params
        .iter()
        .map(|(key, value)| {
            let filtered: String = value
                .chars()
                .filter(|character| !"!'()*".contains(*character))
                .collect();
            format!(
                "{}={}",
                urlencoding::encode(key),
                urlencoding::encode(&filtered)
            )
        })
        .collect::<Vec<_>>()
        .join("&")
}

async fn get_api_json(client: &Client, url: &str) -> Result<Value> {
    let value = get_json(client, url).await?;
    let code = value.get("code").and_then(Value::as_i64).unwrap_or(-1);
    if code != 0 {
        let message = value
            .get("message")
            .and_then(Value::as_str)
            .unwrap_or("unknown API error");
        return Err(anyhow!("Bilibili API error {code}: {message}"));
    }
    Ok(value)
}

async fn get_json(client: &Client, url: &str) -> Result<Value> {
    client
        .get(url)
        .send()
        .await
        .context("request Bilibili API")?
        .error_for_status()
        .context("Bilibili HTTP error")?
        .json()
        .await
        .context("parse Bilibili JSON")
}

fn extract_bvid(value: &str) -> Option<String> {
    Regex::new(r"(?i)(BV[0-9A-Za-z]+)")
        .ok()?
        .captures(value)
        .and_then(|captures| captures.get(1))
        .map(|value| value.as_str().to_string())
}

fn capture_id(value: &str, pattern: &str) -> Option<String> {
    Regex::new(pattern)
        .ok()?
        .captures(value)
        .and_then(|captures| captures.get(1))
        .map(|value| value.as_str().to_string())
}

fn page_number(url: &str) -> usize {
    Regex::new(r"(?:[?&])p=(\d+)")
        .ok()
        .and_then(|pattern| pattern.captures(url))
        .and_then(|captures| captures.get(1))
        .and_then(|value| value.as_str().parse().ok())
        .unwrap_or(1)
}

fn language_matches(language: &str, requested_languages: &[String]) -> bool {
    let available = normalize_language(language);
    let available_base = available.split('-').next().unwrap_or(&available);
    requested_languages.iter().any(|requested| {
        let requested = normalize_language(requested);
        let requested_base = requested.split('-').next().unwrap_or(&requested);
        available == requested || available_base == requested_base
    })
}

fn should_download_language(language: &str, requested_languages: &[String], index: usize) -> bool {
    if requested_languages.is_empty() {
        return index == 0;
    }
    language_matches(language, requested_languages)
}

fn normalize_language(language: &str) -> String {
    let normalized = language.trim().to_ascii_lowercase().replace('_', "-");
    normalized
        .strip_prefix("ai-")
        .unwrap_or(&normalized)
        .to_string()
}

fn subtitle_output_path(media_path: &Path, language: &str) -> PathBuf {
    let safe_language: String = language
        .chars()
        .filter(|character| character.is_ascii_alphanumeric() || matches!(character, '-' | '_'))
        .collect();
    let stem = media_path
        .file_stem()
        .and_then(|value| value.to_str())
        .unwrap_or("video");
    media_path.with_file_name(format!(
        "{stem}.{}.srt",
        if safe_language.is_empty() {
            "unknown"
        } else {
            &safe_language
        }
    ))
}

fn subtitle_json_to_srt(data: &Value) -> String {
    data.get("body")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .enumerate()
        .map(|(index, item)| {
            let start = item.get("from").and_then(Value::as_f64).unwrap_or(0.0);
            let end = item.get("to").and_then(Value::as_f64).unwrap_or(start);
            let content = item
                .get("content")
                .and_then(Value::as_str)
                .unwrap_or_default();
            format!(
                "{}\n{} --> {}\n{}",
                index + 1,
                srt_time(start),
                srt_time(end),
                content
            )
        })
        .collect::<Vec<_>>()
        .join("\n\n")
}

fn srt_time(seconds: f64) -> String {
    let milliseconds = (seconds.max(0.0) * 1000.0).round() as u64;
    let hours = milliseconds / 3_600_000;
    let minutes = (milliseconds % 3_600_000) / 60_000;
    let seconds = (milliseconds % 60_000) / 1000;
    let milliseconds = milliseconds % 1000;
    format!("{hours:02}:{minutes:02}:{seconds:02},{milliseconds:03}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_bilibili_language_variants() {
        assert!(language_matches("ai-en", &["en".into()]));
        assert!(language_matches("vi-VN", &["vi".into()]));
        assert!(!language_matches("zh-CN", &["en".into()]));
        assert!(should_download_language("zh-CN", &[], 0));
        assert!(!should_download_language("ai-en", &[], 1));
    }

    #[test]
    fn reads_the_requested_page_from_the_page_list() {
        let pages = serde_json::json!({"code":0,"data":[{"cid":11,"page":1},{"cid":22,"page":2}]});
        assert_eq!(page_cid(&pages, 2).unwrap(), 22);
        assert_eq!(page_cid(&pages, 9).unwrap(), 11);
        assert!(page_cid(&serde_json::json!({"code":0,"data":[]}), 1).is_err());
    }

    #[test]
    fn login_only_subtitles_ask_the_user_to_sign_in() {
        let player = serde_json::json!({"data":{"need_login_subtitle":true}});
        assert!(subtitles_require_login(&player));
        assert!(!subtitles_require_login(&serde_json::json!({"data":{}})));
        assert_eq!(
            crate::public_error::sanitize_job_log(
                "warn",
                "Bilibili subtitle download skipped: login required"
            ),
            crate::public_error::BROWSER_RELOGIN_REQUIRED
        );
    }

    /// Contacts Bilibili. Run with: cargo test bilibili -- --ignored
    #[tokio::test]
    #[ignore]
    async fn live_visitor_requests_are_accepted() {
        let client = build_client(None).unwrap();
        for url in [
            "https://www.bilibili.com/video/BV13x41117TL",
            "https://www.bilibili.com/video/av170001?p=2",
        ] {
            let (bvid, cid) = resolve_video_identity(&client, url, "").await.unwrap();
            assert!(bvid.starts_with("BV") && cid > 0);
            fetch_subtitle_entries(&client, &bvid, cid).await.unwrap();
        }
        let (bvid, cid) =
            resolve_video_identity(&client, "https://www.bilibili.com/video/BV12N4y1M7rh", "")
                .await
                .unwrap();
        let error = fetch_subtitle_entries(&client, &bvid, cid)
            .await
            .unwrap_err();
        assert!(error.to_string().contains("login required"), "{error}");
    }

    #[test]
    fn converts_subtitle_json_to_srt() {
        let value = serde_json::json!({"body":[{"from":1.25,"to":3.5,"content":"Hello"}]});
        assert_eq!(
            subtitle_json_to_srt(&value),
            "1\n00:00:01,250 --> 00:00:03,500\nHello"
        );
    }

    #[test]
    fn parses_bilibili_netscape_cookies() {
        let cookies = parse_bilibili_cookie_header(
            "# Netscape HTTP Cookie File\n#HttpOnly_.bilibili.com\tTRUE\t/\tTRUE\t-1\tSESSDATA\tsession-value\n.bilibili.com\tTRUE\t/\tFALSE\t0\tbili_jct\tcsrf-value\n.example.com\tTRUE\t/\tFALSE\t0\tignored\tvalue\n",
        )
        .unwrap();
        assert!(cookies.contains("SESSDATA=session-value"));
        assert!(cookies.contains("bili_jct=csrf-value"));
        assert!(!cookies.contains("ignored=value"));
    }

    #[test]
    fn extracts_bvid_and_page() {
        assert_eq!(
            extract_bvid("https://www.bilibili.com/video/BV1ptTg6nEAm?p=2").as_deref(),
            Some("BV1ptTg6nEAm")
        );
        assert_eq!(
            page_number("https://www.bilibili.com/video/BV1ptTg6nEAm?p=2"),
            2
        );
        assert_eq!(
            capture_id(
                "https://www.bilibili.com/bangumi/play/ep12345",
                r"(?i)/bangumi/play/ep(\d+)"
            )
            .as_deref(),
            Some("12345")
        );
    }
}
