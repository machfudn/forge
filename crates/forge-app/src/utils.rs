use forge_theme::{Skin, ThemeMode};
use forge_i18n::Locale;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct AppPrefs {
    pub skin: Skin,
    pub theme_mode: ThemeMode,
    pub locale: Locale,
    pub recent_repos: Vec<String>,
    pub repo_aliases: std::collections::HashMap<String, String>,
    pub pinned_branches: Vec<String>,
    pub recent_branches: Vec<String>,
    pub confirm_discard: bool,
    pub confirm_force_push: bool,
    pub desktop_notifications: bool,
    pub auto_refresh_local: bool,
    pub autofetch_seconds: u64,
    pub external_editor: String,
    pub panel_order_reversed: bool,
    pub workspace_commit_above_files: bool,
    pub workspace_divider_pct: f32,
    pub workspace_vertical_pct: f32,
    pub history_detail_pct: f32,
    pub history_files_w: f32,
    pub history_files_h: f32,
    pub history_files_stacked: bool,
    pub terminal_height: f32,
    pub terminal: forge_core::terminal::TerminalSettings,
    pub history_column_order: Vec<String>,
    pub history_show_author: bool,
    pub history_show_date: bool,
    pub history_show_sha: bool,
    pub history_show_changes: bool,
    pub history_date_relative: bool,
    pub history_row_density: String,
    pub show_file_panel: bool,
    pub show_commit_panel: bool,
    pub show_diff_panel: bool,
    pub last_seen_version: String,
    pub update_channel: String,
    pub target_package_mode: String,
    pub oauth_client_ids: std::collections::HashMap<String, String>,
}

impl Default for AppPrefs {
    fn default() -> Self {
        Self {
            skin: Skin::Neobrutalism,
            theme_mode: ThemeMode::Light,
            locale: Locale::En,
            recent_repos: Vec::new(),
            repo_aliases: std::collections::HashMap::new(),
            pinned_branches: Vec::new(),
            recent_branches: Vec::new(),
            confirm_discard: true,
            confirm_force_push: true,
            desktop_notifications: true,
            auto_refresh_local: true,
            autofetch_seconds: 300,
            external_editor: "system".to_string(),
            panel_order_reversed: false,
            workspace_commit_above_files: false,
            workspace_divider_pct: 0.34,
            workspace_vertical_pct: 0.56,
            history_detail_pct: 0.50,
            history_files_w: 240.0,
            history_files_h: 136.0,
            history_files_stacked: false,
            terminal_height: 240.0,
            terminal: forge_core::terminal::TerminalSettings::default(),
            history_column_order: vec![
                "graph".into(),
                "commit".into(),
                "changes".into(),
                "author".into(),
                "date".into(),
                "sha".into(),
            ],
            history_show_author: true,
            history_show_date: true,
            history_show_sha: true,
            history_show_changes: true,
            history_date_relative: true,
            history_row_density: "comfortable".to_string(),
            show_file_panel: true,
            show_commit_panel: true,
            show_diff_panel: true,
            last_seen_version: String::new(),
            update_channel: "stable".to_string(),
            target_package_mode: "auto".to_string(),
            oauth_client_ids: std::collections::HashMap::new(),
        }
    }
}

pub fn app_data_dir() -> PathBuf {
    #[cfg(target_os = "windows")]
    {
        if let Some(appdata) = std::env::var_os("APPDATA") {
            return PathBuf::from(appdata).join("forge-desktop");
        }
    }
    #[cfg(target_os = "macos")]
    {
        if let Some(home) = std::env::var_os("HOME") {
            let app_support = PathBuf::from(&home)
                .join("Library")
                .join("Application Support")
                .join("forge-desktop");
            let legacy = PathBuf::from(&home).join(".config").join("forge-desktop");
            if !app_support.exists() && legacy.exists() {
                return legacy;
            }
            return app_support;
        }
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        if let Some(xdg) = std::env::var_os("XDG_CONFIG_HOME").filter(|v| !v.is_empty()) {
            return PathBuf::from(xdg).join("forge-desktop");
        }
    }
    if let Some(home) = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE")) {
        return PathBuf::from(home).join(".config").join("forge-desktop");
    }
    std::env::temp_dir().join("forge-desktop")
}

pub fn load_prefs() -> AppPrefs {
    let path = app_data_dir().join("prefs.json");
    std::fs::read_to_string(path)
        .ok()
        .and_then(|s| serde_json::from_str::<AppPrefs>(&s).ok())
        .unwrap_or_default()
}

pub fn save_prefs(prefs: &AppPrefs) {
    let dir = app_data_dir();
    if std::fs::create_dir_all(&dir).is_ok() {
        if let Ok(json) = serde_json::to_string_pretty(prefs) {
            let _ = std::fs::write(dir.join("prefs.json"), json);
        }
    }
}

/// Programmatically updates a `rune::TextEdit` buffer and moves caret to end.
pub fn set_text_edit(edit: &mut rune::TextEdit, value: &str) {
    edit.replace_text(value);
    let len = edit.text.len();
    edit.set_caret(len);
}

/// Splits `crates/forge-core/src/ai.rs` into `("crates/forge-core/src/", "ai.rs")`.
pub fn split_dir_and_file(path: &str) -> (&str, &str) {
    if let Some(pos) = path.rfind(['/', '\\']) {
        (&path[..=pos], &path[pos + 1..])
    } else {
        ("", path)
    }
}

/// Classifies generated/lockfile/minified paths for Diff header badges.
pub fn diff_file_badge_key(path: &str) -> Option<&'static str> {
    let lower = path.to_ascii_lowercase();
    if lower.ends_with("cargo.lock")
        || lower.ends_with("package-lock.json")
        || lower.ends_with("pnpm-lock.yaml")
        || lower.ends_with("yarn.lock")
        || lower.ends_with("bun.lockb")
    {
        Some("diff.badgeLockfile")
    } else if lower.ends_with(".map") {
        Some("diff.badgeSourceMap")
    } else if lower.ends_with(".min.js") || lower.ends_with(".min.css") {
        Some("diff.badgeMinified")
    } else {
        None
    }
}

/// Returns the current Unix timestamp truncated to whole minutes (used as a memoization bucket).
pub fn current_unix_minute() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| (d.as_secs() / 60) as i64)
        .unwrap_or(0)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct ParsedDateTime {
    year: i64,
    month: i64,
    day: i64,
    hour: i64,
    minute: i64,
    second: i64,
    has_time: bool,
    offset_secs: Option<i64>,
}

fn parse_two_digits(s: &str, start: usize) -> Option<i64> {
    let slice = s.get(start..start + 2)?;
    if !slice.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    slice.parse::<i64>().ok()
}

fn parse_iso_parts(s: &str) -> Option<ParsedDateTime> {
    let s = s.trim();
    if s.len() < 10 {
        return None;
    }
    let bytes = s.as_bytes();
    if bytes[4] != b'-' || bytes[7] != b'-' {
        return None;
    }
    let year: i64 = s.get(0..4)?.parse().ok()?;
    let month = parse_two_digits(s, 5)?;
    let day = parse_two_digits(s, 8)?;
    if !(1..=12).contains(&month) || !(1..=31).contains(&day) {
        return None;
    }

    let mut hour = 0;
    let mut minute = 0;
    let mut second = 0;
    let mut has_time = false;
    let mut offset_secs = None;

    if s.len() >= 16 && (bytes[10] == b'T' || bytes[10] == b't' || bytes[10] == b' ') {
        if bytes[13] == b':' {
            if let (Some(hh), Some(mm)) = (parse_two_digits(s, 11), parse_two_digits(s, 14)) {
                if hh <= 23 && mm <= 59 {
                    hour = hh;
                    minute = mm;
                    has_time = true;

                    let mut idx = 16;
                    if s.len() >= 19 && bytes[16] == b':' {
                        if let Some(ss) = parse_two_digits(s, 17) {
                            if ss <= 60 {
                                second = ss;
                                idx = 19;
                            }
                        }
                    }

                    // Skip optional fractional seconds (e.g. `.123456`).
                    if idx < s.len() && bytes[idx] == b'.' {
                        idx += 1;
                        while idx < s.len() && bytes[idx].is_ascii_digit() {
                            idx += 1;
                        }
                    }

                    let rest = s.get(idx..).unwrap_or("").trim();
                    if rest.eq_ignore_ascii_case("Z") {
                        offset_secs = Some(0);
                    } else if rest.starts_with('+') || rest.starts_with('-') {
                        let sign = if rest.starts_with('-') { -1 } else { 1 };
                        let tz = &rest[1..];
                        let parsed_tz = if tz.len() >= 5 && tz.as_bytes()[2] == b':' {
                            match (parse_two_digits(tz, 0), parse_two_digits(tz, 3)) {
                                (Some(th), Some(tm)) if th <= 23 && tm <= 59 => {
                                    Some(sign * (th * 3600 + tm * 60))
                                }
                                _ => None,
                            }
                        } else if tz.len() >= 4 {
                            match (parse_two_digits(tz, 0), parse_two_digits(tz, 2)) {
                                (Some(th), Some(tm)) if th <= 23 && tm <= 59 => {
                                    Some(sign * (th * 3600 + tm * 60))
                                }
                                _ => None,
                            }
                        } else {
                            None
                        };
                        offset_secs = parsed_tz;
                    }
                }
            }
        }
    }

    Some(ParsedDateTime {
        year,
        month,
        day,
        hour,
        minute,
        second,
        has_time,
        offset_secs,
    })
}

/// Formats an ISO/RFC3339 or git date string into a compact relative label.
pub fn format_relative_time(raw: &str, is_id: bool) -> String {
    let now_secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    format_relative_time_at(raw, now_secs, is_id)
}

/// Deterministic relative formatter using an explicit `now_secs` (UTC epoch seconds).
pub fn format_relative_time_at(raw: &str, now_secs: i64, is_id: bool) -> String {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return String::new();
    }

    if let Some(ts) = parse_iso_timestamp_to_utc(trimmed) {
        let diff = (now_secs - ts).max(0);
        if diff < 60 {
            return if is_id { "baru saja".into() } else { "just now".into() };
        }
        let mins = diff / 60;
        if mins < 60 {
            return if is_id {
                format!("{mins} menit lalu")
            } else {
                format!("{mins}m ago")
            };
        }
        let hours = mins / 60;
        if hours < 24 {
            return if is_id {
                format!("{hours} jam lalu")
            } else {
                format!("{hours}h ago")
            };
        }
        let days = hours / 24;
        if days == 1 {
            return if is_id { "kemarin".into() } else { "yesterday".into() };
        }
        if days < 30 {
            return if is_id {
                format!("{days} hari lalu")
            } else {
                format!("{days}d ago")
            };
        }
        let months = days / 30;
        if months < 12 {
            return if is_id {
                format!("{months} bulan lalu")
            } else {
                format!("{months}mo ago")
            };
        }
        let years = days / 365;
        return if is_id {
            format!("{years} tahun lalu")
        } else {
            format!("{years}y ago")
        };
    }

    trimmed.chars().take(16).collect()
}

/// Formats an ISO/RFC3339 or git date string into a locale-aware local datetime label.
///
/// - Indonesian (`is_id = true`): `DD-MM-YYYY HH:MM` (or `DD-MM-YYYY` when time is absent)
/// - English (`is_id = false`): `MM/DD/YYYY HH:MM` (or `MM/DD/YYYY` when time is absent)
pub fn format_local_datetime(raw: &str, is_id: bool) -> String {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    if let Some(p) = parse_iso_parts(trimmed) {
        return if p.has_time {
            if is_id {
                format!(
                    "{:02}-{:02}-{:04} {:02}:{:02}",
                    p.day, p.month, p.year, p.hour, p.minute
                )
            } else {
                format!(
                    "{:02}/{:02}/{:04} {:02}:{:02}",
                    p.month, p.day, p.year, p.hour, p.minute
                )
            }
        } else if is_id {
            format!("{:02}-{:02}-{:04}", p.day, p.month, p.year)
        } else {
            format!("{:02}/{:02}/{:04}", p.month, p.day, p.year)
        };
    }
    trimmed.chars().take(16).collect()
}

/// Formats a commit timestamp according to the selected mode (relative vs local) and locale.
pub fn format_commit_date(raw: &str, relative: bool, is_id: bool) -> String {
    if relative {
        format_relative_time(raw, is_id)
    } else {
        format_local_datetime(raw, is_id)
    }
}

fn parse_iso_timestamp_to_utc(s: &str) -> Option<i64> {
    let p = parse_iso_parts(s)?;
    let days = days_from_civil(p.year, p.month, p.day);
    let local_secs = days * 86400 + p.hour * 3600 + p.minute * 60 + p.second;
    let offset = p.offset_secs.unwrap_or(0);
    Some(local_secs - offset)
}

fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = y - if m <= 2 { 1 } else { 0 };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let doy = (153 * (m + if m > 2 { -3 } else { 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146097 + doe - 719468
}

pub fn is_http_remote_url(url: &str) -> bool {
    let lower = url.trim().to_ascii_lowercase();
    lower.starts_with("https://") || lower.starts_with("http://")
}

pub fn is_ssh_remote_url(url: &str) -> bool {
    let u = url.trim();
    if u.starts_with("git@") || u.starts_with("ssh://") {
        return true;
    }
    if is_http_remote_url(u) {
        return false;
    }
    if let Some((host, path)) = u.split_once(':') {
        if host.len() > 1
            && !host.contains('/')
            && !host.contains('\\')
            && host.contains('.')
            && !path.starts_with('\\')
        {
            return true;
        }
    }
    false
}

/// Converts SSH git URL (`git@github.com:user/repo.git` or `ssh://git@ssh.github.com:443/user/repo.git`)
/// to HTTPS (`https://github.com/user/repo.git`).
pub fn convert_ssh_to_https_url(url: &str) -> String {
    let trimmed = url.trim();
    if trimmed.is_empty() || is_http_remote_url(trimmed) {
        return trimmed.to_string();
    }
    if let Some(rest) = trimmed.strip_prefix("ssh://") {
        let without_user = rest.split_once('@').map(|(_, r)| r).unwrap_or(rest);
        if let Some((host_port, path)) = without_user.split_once('/') {
            let host = host_port.split(':').next().unwrap_or(host_port);
            let normalized_host = if host.eq_ignore_ascii_case("ssh.github.com") {
                "github.com"
            } else {
                host
            };
            return format!("https://{normalized_host}/{}", path.trim_start_matches('/'));
        }
    }
    if let Some((lhs, path)) = trimmed.split_once(':') {
        if !lhs.contains('/') && !lhs.contains('\\') {
            let host = lhs.split_once('@').map(|(_, h)| h).unwrap_or(lhs);
            let normalized_host = if host.eq_ignore_ascii_case("ssh.github.com") {
                "github.com"
            } else {
                host
            };
            return format!("https://{normalized_host}/{}", path.trim_start_matches('/'));
        }
    }
    trimmed.to_string()
}

/// Converts HTTPS git URL (`https://github.com/user/repo.git`) to SSH (`git@github.com:user/repo.git`).
pub fn convert_https_to_ssh_url(url: &str) -> Option<String> {
    let trimmed = url.trim();
    if trimmed.is_empty() {
        return None;
    }
    if is_ssh_remote_url(trimmed) {
        return Some(trimmed.to_string());
    }
    let rest = trimmed
        .strip_prefix("https://")
        .or_else(|| trimmed.strip_prefix("http://"))?;
    let without_user = rest.split_once('@').map(|(_, r)| r).unwrap_or(rest);
    let (host_port, path) = without_user.split_once('/')?;
    let host = host_port.split(':').next().unwrap_or(host_port).trim();
    let clean_path = path.trim_start_matches('/');
    if host.is_empty() || clean_path.is_empty() {
        return None;
    }
    Some(format!("git@{host}:{clean_path}"))
}

pub fn decode_base64(input: &str) -> Option<Vec<u8>> {
    fn val(b: u8) -> Option<u8> {
        match b {
            b'A'..=b'Z' => Some(b - b'A'),
            b'a'..=b'z' => Some(b - b'a' + 26),
            b'0'..=b'9' => Some(b - b'0' + 52),
            b'+' => Some(62),
            b'/' => Some(63),
            _ => None,
        }
    }
    let bytes: Vec<u8> = input
        .bytes()
        .filter(|b| !b.is_ascii_whitespace())
        .collect();
    if bytes.is_empty() {
        return Some(Vec::new());
    }
    let mut out = Vec::with_capacity((bytes.len() / 4) * 3);
    for chunk in bytes.chunks(4) {
        if chunk.len() < 2 {
            return None;
        }
        let a = val(chunk[0])?;
        let b = val(chunk[1])?;
        out.push((a << 2) | (b >> 4));
        if chunk.len() > 2 && chunk[2] != b'=' {
            let c = val(chunk[2])?;
            out.push((b << 4) | (c >> 2));
            if chunk.len() > 3 && chunk[3] != b'=' {
                let d = val(chunk[3])?;
                out.push((c << 6) | d);
            }
        }
    }
    Some(out)
}

/// Decodes raw image bytes (PNG/JPEG/WebP/ICO) into GPU-ready `rune::Pixels`.
pub fn decode_raster_bytes_pixels(raw: &[u8], max_dim: u32) -> Option<rune::Pixels> {
    let (w, h, rgba) = rune::image::raster_rgba_contain(
        raw,
        max_dim,
        max_dim,
        rune::image::ImageLimits::default(),
    )
    .ok()?;
    Some(rune::Pixels::from_rgba(w, h, rgba))
}

/// Downloads avatar image bytes over HTTPS/HTTP via curl on a background thread.
pub fn fetch_avatar_bytes_http(url: &str) -> Option<Vec<u8>> {
    let trimmed = url.trim();
    if !(trimmed.starts_with("https://") || trimmed.starts_with("http://")) {
        return None;
    }
    let out = forge_core::system::command_no_window("curl")
        .args([
            "-fsSL",
            "--connect-timeout",
            "5",
            "--max-time",
            "8",
            "-A",
            "forge-desktop",
            trimmed,
        ])
        .output()
        .ok()?;
    if !out.status.success() || out.stdout.is_empty() || out.stdout.len() > 4 * 1024 * 1024 {
        return None;
    }
    Some(out.stdout)
}

/// Decoded image ready for GPU rendering alongside its dimensions and raw byte size.
#[derive(Clone)]
pub struct DecodedImage {
    pub pixels: rune::Pixels,
    pub width: u32,
    pub height: u32,
    pub size_bytes: usize,
}

/// Decodes raw image bytes (`png`, `jpg`, `jpeg`, `gif`, `webp`, `svg`, `ico`, `bmp`) into `DecodedImage`.
pub fn decode_image_bytes(raw: &[u8], ext: &str) -> Option<DecodedImage> {
    if raw.is_empty() {
        return None;
    }
    let size_bytes = raw.len();
    let ext_lower = ext.trim().trim_start_matches('.').to_ascii_lowercase();
    let (w, h, rgba) = if ext_lower == "svg" {
        let opts = rune::image::SvgRasterOptions::new(512);
        rune::image::svg_rgba_with_options(raw, &opts).ok()?
    } else {
        rune::image::raster_rgba_contain(
            raw,
            1024,
            1024,
            rune::image::ImageLimits::default(),
        )
        .ok()?
    };
    Some(DecodedImage {
        pixels: rune::Pixels::from_rgba(w, h, rgba),
        width: w,
        height: h,
        size_bytes,
    })
}

/// Formats a byte count into a compact human-readable label (e.g. `842 B`, `14.2 KB`, `1.45 MB`).
pub fn format_bytes(bytes: usize) -> String {
    if bytes < 1024 {
        format!("{bytes} B")
    } else if bytes < 1024 * 1024 {
        format!("{:.1} KB", bytes as f64 / 1024.0)
    } else {
        format!("{:.2} MB", bytes as f64 / (1024.0 * 1024.0))
    }
}

/// Formats a signed byte size delta (e.g. `+3.1 KB`, `-120 B`, `0 B`).
pub fn format_bytes_delta(old_bytes: usize, new_bytes: usize) -> String {
    let delta = new_bytes as isize - old_bytes as isize;
    if delta == 0 {
        "0 B".into()
    } else if delta > 0 {
        format!("+{}", format_bytes(delta as usize))
    } else {
        format!("-{}", format_bytes((-delta) as usize))
    }
}

/// Decodes a `data:image/...;base64,...` URL into GPU-ready `rune::Pixels`.
#[allow(dead_code)]
pub fn decode_data_url_pixels(data_url: &str) -> Option<rune::Pixels> {
    let comma = data_url.find(',')?;
    let meta = &data_url[..comma];
    let payload = &data_url[comma + 1..];
    if !meta.contains(";base64") {
        return None;
    }
    let raw = decode_base64(payload)?;
    let ext = if meta.contains("svg") { "svg" } else { "png" };
    decode_image_bytes(&raw, ext).map(|d| d.pixels)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn relative_time_respects_timezone_offsets_and_seconds() {
        // 2026-12-30T08:25:00+07:00 == 2026-12-30T01:25:00Z
        let commit_wib = "2026-12-30T08:25:00+07:00";
        let now_30s_later = parse_iso_timestamp_to_utc("2026-12-30T01:25:30Z").unwrap();
        assert_eq!(format_relative_time_at(commit_wib, now_30s_later, true), "baru saja");
        assert_eq!(format_relative_time_at(commit_wib, now_30s_later, false), "just now");

        let now_5m_later = parse_iso_timestamp_to_utc("2026-12-30T01:30:00Z").unwrap();
        assert_eq!(format_relative_time_at(commit_wib, now_5m_later, true), "5 menit lalu");
        assert_eq!(format_relative_time_at(commit_wib, now_5m_later, false), "5m ago");

        // Negative timezone offset: 2026-12-29T20:25:00-05:00 == 2026-12-30T01:25:00Z
        let commit_est = "2026-12-29T20:25:00-05:00";
        assert_eq!(format_relative_time_at(commit_est, now_5m_later, true), "5 menit lalu");

        // Compact offset without colon (+0700)
        let commit_compact = "2026-12-30T08:25:00+0700";
        assert_eq!(format_relative_time_at(commit_compact, now_5m_later, false), "5m ago");

        // Slightly in the future (clock skew) clamps to just now / baru saja
        let now_before = parse_iso_timestamp_to_utc("2026-12-30T01:20:00Z").unwrap();
        assert_eq!(format_relative_time_at(commit_wib, now_before, true), "baru saja");
        assert_eq!(format_relative_time_at(commit_wib, now_before, false), "just now");
    }

    #[test]
    fn relative_time_parses_16_char_hour_and_minute() {
        // Previously truncated HH:MM to 00:00 when len < 19
        let commit_16 = "2026-12-30 08:25";
        let now_2m_later = parse_iso_timestamp_to_utc("2026-12-30T08:27:00Z").unwrap();
        assert_eq!(format_relative_time_at(commit_16, now_2m_later, true), "2 menit lalu");
        assert_eq!(format_relative_time_at(commit_16, now_2m_later, false), "2m ago");
    }

    #[test]
    fn local_datetime_formats_by_locale() {
        let iso = "2026-12-29T11:42:29+07:00";
        assert_eq!(format_local_datetime(iso, true), "29-12-2026 11:42");
        assert_eq!(format_local_datetime(iso, false), "12/29/2026 11:42");

        let date_only = "2026-12-29";
        assert_eq!(format_local_datetime(date_only, true), "29-12-2026");
        assert_eq!(format_local_datetime(date_only, false), "12/29/2026");
    }
}
