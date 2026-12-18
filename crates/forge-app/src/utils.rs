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
    pub autofetch_seconds: u64,
    pub external_editor: String,
    pub panel_order_reversed: bool,
    pub workspace_commit_above_files: bool,
    pub workspace_divider_pct: f32,
    pub workspace_vertical_pct: f32,
    pub history_detail_pct: f32,
    pub history_files_w: f32,
    pub update_channel: String,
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
            autofetch_seconds: 300,
            external_editor: "system".to_string(),
            panel_order_reversed: false,
            workspace_commit_above_files: false,
            workspace_divider_pct: 0.34,
            workspace_vertical_pct: 0.56,
            history_detail_pct: 0.38,
            history_files_w: 240.0,
            update_channel: "stable".to_string(),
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
    edit.text = value.to_string();
    let len = edit.text.len();
    edit.anchor = len;
    edit.focus = len;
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

/// Converts SSH git URL (`git@github.com:user/repo.git`) to HTTPS (`https://github.com/user/repo.git`).
pub fn convert_ssh_to_https_url(url: &str) -> String {
    let trimmed = url.trim();
    if let Some(rest) = trimmed.strip_prefix("git@") {
        if let Some((host, path)) = rest.split_once(':') {
            return format!("https://{host}/{}", path.trim_start_matches('/'));
        }
    }
    if let Some(rest) = trimmed.strip_prefix("ssh://git@") {
        if let Some((host, path)) = rest.split_once('/') {
            return format!("https://{host}/{path}");
        }
    }
    trimmed.to_string()
}
