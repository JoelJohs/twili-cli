use serde::{Deserialize, Serialize};
use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, SystemTime};

const NEGATIVE_CACHE_TTL_SECS: u64 = 7 * 24 * 3600;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct LyricLine {
    pub time_ms: u64,
    pub text: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct LyricsResult {
    pub synced: bool,
    pub lines: Vec<LyricLine>,
    pub plain: String,
    #[serde(default)]
    pub not_found: bool,
}

impl LyricsResult {
    pub fn empty_not_found() -> Self {
        Self {
            synced: false,
            lines: Vec::new(),
            plain: String::new(),
            not_found: true,
        }
    }
}

#[derive(Debug, Deserialize)]
struct LrclibEntry {
    #[serde(rename = "syncedLyrics")]
    synced_lyrics: Option<String>,
    #[serde(rename = "plainLyrics")]
    plain_lyrics: Option<String>,
}

/// Strip noisy suffixes like `(Official Video)`, `[Remastered]`, `(feat. ...)` and normalize whitespace.
pub fn normalize_query(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut depth_paren = 0usize;
    let mut depth_bracket = 0usize;

    for ch in input.chars() {
        match ch {
            '(' => depth_paren += 1,
            ')' => depth_paren = depth_paren.saturating_sub(1),
            '[' => depth_bracket += 1,
            ']' => depth_bracket = depth_bracket.saturating_sub(1),
            _ if depth_paren == 0 && depth_bracket == 0 => out.push(ch),
            _ => {}
        }
    }

    let cleaned = out
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");

    if cleaned.is_empty() {
        input.trim().to_string()
    } else {
        cleaned
    }
}

fn cache_key(artist: &str, title: &str) -> String {
    let norm_artist = normalize_query(artist).to_lowercase();
    let norm_title = normalize_query(title).to_lowercase();
    let combined = format!("{norm_artist}\0{norm_title}");

    // FNV-1a 64-bit deterministic hash
    let mut hash: u64 = 0xcbf29ce484222325;
    for b in combined.as_bytes() {
        hash ^= u64::from(*b);
        hash = hash.wrapping_mul(0x100000001b3);
    }

    let slug: String = format!("{norm_artist}_{norm_title}")
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
        .take(48)
        .collect();

    format!("{slug}_{hash:016x}.json")
}

pub fn default_cache_dir() -> PathBuf {
    if let Ok(xdg) = env::var("XDG_CACHE_HOME") {
        if !xdg.trim().is_empty() {
            return PathBuf::from(xdg).join("twili").join("lyrics");
        }
    }
    let home = env::var("HOME").unwrap_or_else(|_| "/tmp".to_string());
    PathBuf::from(home).join(".cache").join("twili").join("lyrics")
}

/// Parse `[mm:ss.xx]` or `[mm:ss.xxx]` LRC lines into sorted `LyricLine`s.
pub fn parse_lrc(raw: &str) -> Vec<LyricLine> {
    let mut lines = Vec::new();

    for raw_line in raw.lines() {
        let mut rest = raw_line.trim();
        let mut timestamps = Vec::new();

        while rest.starts_with('[') {
            if let Some(end) = rest.find(']') {
                let tag = &rest[1..end];
                if let Some(ms) = parse_lrc_timestamp(tag) {
                    timestamps.push(ms);
                    rest = rest[end + 1..].trim_start();
                    continue;
                }
            }
            break;
        }

        if timestamps.is_empty() {
            continue;
        }

        let text = rest.trim().to_string();
        for time_ms in timestamps {
            lines.push(LyricLine {
                time_ms,
                text: text.clone(),
            });
        }
    }

    lines.sort_by_key(|l| l.time_ms);
    lines
}

fn parse_lrc_timestamp(tag: &str) -> Option<u64> {
    let (min_str, sec_part) = tag.split_once(':')?;
    let mins: u64 = min_str.trim().parse().ok()?;
    let (sec_str, frac_str) = match sec_part.split_once('.') {
        Some((s, f)) => (s, f),
        None => (sec_part, "0"),
    };
    let secs: u64 = sec_str.trim().parse().ok()?;
    let frac_trimmed: String = frac_str.trim().chars().take(3).collect();
    let frac_val: u64 = if frac_trimmed.is_empty() {
        0
    } else {
        frac_trimmed.parse().ok()?
    };
    let frac_ms = match frac_trimmed.len() {
        0 => 0,
        1 => frac_val * 100,
        2 => frac_val * 10,
        _ => frac_val,
    };

    Some(mins * 60_000 + secs * 1_000 + frac_ms)
}

fn url_encode(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for b in s.as_bytes() {
        match *b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(*b as char);
            }
            b' ' => out.push_str("%20"),
            _ => out.push_str(&format!("%{:02X}", b)),
        }
    }
    out
}

fn curl_get_json(url: &str) -> Option<String> {
    let output = Command::new("curl")
        .args(["-sS", "--fail", "--max-time", "4", "-A", "Twili/1.0", url])
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    String::from_utf8(output.stdout).ok()
}

fn entry_to_result(entry: LrclibEntry) -> Option<LyricsResult> {
    let plain = entry.plain_lyrics.unwrap_or_default().trim().to_string();
    if let Some(synced_raw) = entry.synced_lyrics {
        let parsed = parse_lrc(&synced_raw);
        if !parsed.is_empty() {
            return Some(LyricsResult {
                synced: true,
                lines: parsed,
                plain,
                not_found: false,
            });
        }
    }
    if !plain.is_empty() {
        return Some(LyricsResult {
            synced: false,
            lines: Vec::new(),
            plain,
            not_found: false,
        });
    }
    None
}

fn fetch_remote_lrclib(
    artist: &str,
    title: &str,
    album: Option<&str>,
    duration: Option<u64>,
) -> Option<LyricsResult> {
    let norm_artist = normalize_query(artist);
    let norm_title = normalize_query(title);

    let mut get_url = format!(
        "https://lrclib.net/api/get?track_name={}&artist_name={}",
        url_encode(&norm_title),
        url_encode(&norm_artist)
    );
    if let Some(alb) = album.filter(|a| !a.trim().is_empty()) {
        get_url.push_str("&album_name=");
        get_url.push_str(&url_encode(alb.trim()));
    }
    if let Some(dur) = duration.filter(|&d| d > 0) {
        get_url.push_str(&format!("&duration={dur}"));
    }

    if let Some(body) = curl_get_json(&get_url) {
        if let Ok(entry) = serde_json::from_str::<LrclibEntry>(&body) {
            if let Some(res) = entry_to_result(entry) {
                return Some(res);
            }
            return Some(LyricsResult::empty_not_found());
        }
    }

    let search_url = format!(
        "https://lrclib.net/api/search?track_name={}&artist_name={}",
        url_encode(&norm_title),
        url_encode(&norm_artist)
    );
    if let Some(body) = curl_get_json(&search_url) {
        if let Ok(entries) = serde_json::from_str::<Vec<LrclibEntry>>(&body) {
            for entry in entries {
                if let Some(res) = entry_to_result(entry) {
                    return Some(res);
                }
            }
            return Some(LyricsResult::empty_not_found());
        }
    }

    None
}

fn is_negative_cache_fresh(path: &Path) -> bool {
    let Ok(meta) = fs::metadata(path) else {
        return false;
    };
    let Ok(modified) = meta.modified() else {
        return false;
    };
    SystemTime::now()
        .duration_since(modified)
        .map(|d| d < Duration::from_secs(NEGATIVE_CACHE_TTL_SECS))
        .unwrap_or(false)
}

/// Offline-first lyrics lookup using `$XDG_CACHE_HOME/twili/lyrics/` (or `cache_dir`).
pub fn fetch_lyrics_with_cache_dir(
    cache_dir: &Path,
    artist: &str,
    title: &str,
    album: Option<&str>,
    duration: Option<u64>,
) -> LyricsResult {
    if artist.trim().is_empty() || title.trim().is_empty() {
        return LyricsResult::empty_not_found();
    }

    let cache_path = cache_dir.join(cache_key(artist, title));
    if let Ok(raw) = fs::read_to_string(&cache_path) {
        if let Ok(cached) = serde_json::from_str::<LyricsResult>(&raw) {
            if !cached.not_found || is_negative_cache_fresh(&cache_path) {
                return cached;
            }
        }
    }

    match fetch_remote_lrclib(artist, title, album, duration) {
        Some(res) => {
            if let Ok(json) = serde_json::to_string(&res) {
                let _ = crate::theme::atomic_write_bytes(&cache_path, json.as_bytes(), 0o644);
            }
            res
        }
        None => LyricsResult::empty_not_found(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn test_parse_lrc_timestamps_and_sorting() {
        let lrc = "\
[ar:Daft Punk]
[ti:Instant Crush]
[00:15.50]Second line
[00:05.123]First line
[01:02.05][02:10.00]Chorus line
";
        let parsed = parse_lrc(lrc);
        assert_eq!(parsed.len(), 4);
        assert_eq!(parsed[0].time_ms, 5_123);
        assert_eq!(parsed[0].text, "First line");
        assert_eq!(parsed[1].time_ms, 15_500);
        assert_eq!(parsed[1].text, "Second line");
        assert_eq!(parsed[2].time_ms, 62_050);
        assert_eq!(parsed[2].text, "Chorus line");
        assert_eq!(parsed[3].time_ms, 130_000);
        assert_eq!(parsed[3].text, "Chorus line");
    }

    #[test]
    fn test_parse_lrc_timestamp_is_byte_safe() {
        // Must not panic when the fraction contains a multibyte char.
        assert_eq!(parse_lrc_timestamp("00:05.5é"), None);
        assert_eq!(parse_lrc_timestamp("00:05.12é"), None);
        assert_eq!(parse_lrc_timestamp("00:05.500"), Some(5_500));
    }

    #[test]
    fn test_normalize_title_strips_suffixes() {
        assert_eq!(
            normalize_query("Instant Crush (Official Video) [Remastered]"),
            "Instant Crush"
        );
        assert_eq!(normalize_query("  Daft   Punk (feat. Julian) "), "Daft Punk");
    }

    #[test]
    fn test_load_from_offline_cache_without_network() {
        let dir = tempdir().expect("tempdir");
        let expected = LyricsResult {
            synced: true,
            lines: vec![LyricLine {
                time_ms: 12_340,
                text: "Cached lyric line".to_string(),
            }],
            plain: "Cached lyric line".to_string(),
            not_found: false,
        };
        let path = dir.path().join(cache_key("Offline Artist", "Offline Song (Official Audio)"));
        fs::write(&path, serde_json::to_string(&expected).unwrap()).unwrap();

        let got = fetch_lyrics_with_cache_dir(
            dir.path(),
            "Offline Artist",
            "Offline Song",
            None,
            None,
        );
        assert_eq!(got, expected);
    }
}
