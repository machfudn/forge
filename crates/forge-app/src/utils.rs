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

/// Formats an ISO/RFC3339 or unix-like git date string into a compact relative label.
pub fn format_relative_time(raw: &str, is_id: bool) -> String {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    // Try parsing YYYY-MM-DD HH:MM:SS or RFC3339 date prefix
    let now_secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);

    if let Some(ts) = parse_iso_timestamp_approx(trimmed) {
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

fn parse_iso_timestamp_approx(s: &str) -> Option<i64> {
    // Expected prefix: YYYY-MM-DD[T ]HH:MM:SS
    if s.len() < 10 {
        return None;
    }
    let y: i64 = s.get(0..4)?.parse().ok()?;
    let m: i64 = s.get(5..7)?.parse().ok()?;
    let d: i64 = s.get(8..10)?.parse().ok()?;
    let (hh, mm, ss) = if s.len() >= 19 {
        (
            s.get(11..13).and_then(|v| v.parse::<i64>().ok()).unwrap_or(0),
            s.get(14..16).and_then(|v| v.parse::<i64>().ok()).unwrap_or(0),
            s.get(17..19).and_then(|v| v.parse::<i64>().ok()).unwrap_or(0),
        )
    } else {
        (0, 0, 0)
    };
    let days = days_from_civil(y, m, d);
    Some(days * 86400 + hh * 3600 + mm * 60 + ss)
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
