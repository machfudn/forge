use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ShellIconKind {
    #[default]
    Terminal,
    PowerShell,
    Cmd,
    Bash,
    Zsh,
    Fish,
    Wsl,
    Nushell,
    Custom,
}

impl ShellIconKind {
    pub fn short_badge(self) -> &'static str {
        match self {
            Self::PowerShell => "PS",
            Self::Cmd => "CMD",
            Self::Bash => "SH",
            Self::Zsh => "ZSH",
            Self::Fish => "FSH",
            Self::Wsl => "WSL",
            Self::Nushell => "NU",
            Self::Custom => "CUS",
            Self::Terminal => ">_",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TerminalCursorStyle {
    #[default]
    Block,
    Bar,
    Underline,
}

impl TerminalCursorStyle {
    pub const ALL: [Self; 3] = [Self::Block, Self::Bar, Self::Underline];

    pub fn label(self) -> &'static str {
        match self {
            Self::Block => "Block",
            Self::Bar => "Bar",
            Self::Underline => "Underline",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ShellProfile {
    pub id: String,
    pub label: String,
    pub path: String,
    #[serde(default)]
    pub args: Vec<String>,
    #[serde(default)]
    pub env: BTreeMap<String, String>,
    #[serde(default)]
    pub icon_kind: ShellIconKind,
    #[serde(default)]
    pub font_family: Option<String>,
    #[serde(default)]
    pub is_default: bool,
    #[serde(default)]
    pub is_custom: bool,
}

impl ShellProfile {
    pub fn icon_for_path(path: &str) -> ShellIconKind {
        let lower = path.to_ascii_lowercase();
        if lower.contains("pwsh") || lower.contains("powershell") {
            ShellIconKind::PowerShell
        } else if lower.contains("cmd.exe") || lower.ends_with("/cmd") {
            ShellIconKind::Cmd
        } else if lower.contains("wsl") {
            ShellIconKind::Wsl
        } else if lower.contains("zsh") {
            ShellIconKind::Zsh
        } else if lower.contains("fish") {
            ShellIconKind::Fish
        } else if lower.ends_with("nu") || lower.ends_with("nu.exe") {
            ShellIconKind::Nushell
        } else if lower.contains("bash") || lower.ends_with("/sh") {
            ShellIconKind::Bash
        } else {
            ShellIconKind::Terminal
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct TerminalSettings {
    #[serde(default)]
    pub default_shell_id: Option<String>,
    #[serde(default)]
    pub custom_profiles: Vec<ShellProfile>,
    #[serde(default)]
    pub font_family: Option<String>,
    #[serde(default = "default_font_size")]
    pub font_size: f32,
    #[serde(default)]
    pub cursor_style: TerminalCursorStyle,
    #[serde(default = "default_scrollback_lines")]
    pub scrollback_lines: usize,
}

fn default_font_size() -> f32 {
    13.0
}

fn default_scrollback_lines() -> usize {
    5000
}

impl Default for TerminalSettings {
    fn default() -> Self {
        Self {
            default_shell_id: None,
            custom_profiles: Vec::new(),
            font_family: None,
            font_size: default_font_size(),
            cursor_style: TerminalCursorStyle::Block,
            scrollback_lines: default_scrollback_lines(),
        }
    }
}

impl TerminalSettings {
    pub fn normalized(mut self) -> Self {
        self.font_size = self.font_size.clamp(10.0, 22.0);
        self.scrollback_lines = self.scrollback_lines.clamp(1000, 50_000);
        if let Some(ref f) = self.font_family {
            if f.trim().is_empty() {
                self.font_family = None;
            }
        }
        self
    }
}

/// Strip `//` line comments and `/* ... */` block comments from JSONC while preserving strings.
fn strip_jsonc_comments(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let chars: Vec<char> = input.chars().collect();
    let mut i = 0;
    let mut in_string = false;
    let mut escape = false;
    while i < chars.len() {
        let ch = chars[i];
        if in_string {
            out.push(ch);
            if escape {
                escape = false;
            } else if ch == '\\' {
                escape = true;
            } else if ch == '"' {
                in_string = false;
            }
            i += 1;
            continue;
        }
        if ch == '"' {
            in_string = true;
            out.push(ch);
            i += 1;
            continue;
        }
        if ch == '/' && i + 1 < chars.len() && chars[i + 1] == '/' {
            i += 2;
            while i < chars.len() && chars[i] != '\n' {
                i += 1;
            }
            continue;
        }
        if ch == '/' && i + 1 < chars.len() && chars[i + 1] == '*' {
            i += 2;
            while i + 1 < chars.len() && !(chars[i] == '*' && chars[i + 1] == '/') {
                i += 1;
            }
            i = (i + 2).min(chars.len());
            continue;
        }
        out.push(ch);
        i += 1;
    }
    out
}

#[derive(Debug, Default, Clone)]
struct WindowsTerminalFonts {
    default_font: Option<String>,
    by_match_key: BTreeMap<String, String>,
}

fn parse_windows_terminal_fonts(raw: &str) -> WindowsTerminalFonts {
    let cleaned = strip_jsonc_comments(raw);
    let Ok(val) = serde_json::from_str::<serde_json::Value>(&cleaned) else {
        return WindowsTerminalFonts::default();
    };
    let mut result = WindowsTerminalFonts::default();
    let Some(profiles) = val.get("profiles") else {
        return result;
    };

    if let Some(face) = profiles
        .get("defaults")
        .and_then(|d| d.get("font"))
        .and_then(|f| f.get("face"))
        .and_then(|v| v.as_str())
    {
        let trimmed = face.trim();
        if !trimmed.is_empty() {
            result.default_font = Some(trimmed.to_string());
        }
    }

    if let Some(list) = profiles.get("list").and_then(|l| l.as_array()) {
        for entry in list {
            let face = entry
                .get("font")
                .and_then(|f| f.get("face"))
                .and_then(|v| v.as_str())
                .map(str::trim)
                .filter(|s| !s.is_empty());
            let Some(face_str) = face else {
                continue;
            };
            if let Some(name) = entry.get("name").and_then(|v| v.as_str()) {
                result
                    .by_match_key
                    .insert(name.trim().to_ascii_lowercase(), face_str.to_string());
            }
            if let Some(cmd) = entry.get("commandline").and_then(|v| v.as_str()) {
                result
                    .by_match_key
                    .insert(cmd.trim().to_ascii_lowercase(), face_str.to_string());
            }
            if let Some(src) = entry.get("source").and_then(|v| v.as_str()) {
                result
                    .by_match_key
                    .insert(src.trim().to_ascii_lowercase(), face_str.to_string());
            }
        }
    }

    result
}

#[cfg(target_os = "windows")]
fn detect_windows_terminal_fonts() -> WindowsTerminalFonts {
    let Some(local_app_data) = std::env::var_os("LOCALAPPDATA") else {
        return WindowsTerminalFonts::default();
    };
    let local = PathBuf::from(local_app_data);
    let mut candidates: Vec<PathBuf> = Vec::new();
    let packages = local.join("Packages");
    if let Ok(entries) = std::fs::read_dir(&packages) {
        for entry in entries.flatten() {
            let fname = entry.file_name().to_string_lossy().to_string();
            if fname.starts_with("Microsoft.WindowsTerminal") {
                candidates.push(entry.path().join("LocalState").join("settings.json"));
            }
        }
    }
    candidates.push(local.join("Microsoft").join("Windows Terminal").join("settings.json"));

    for path in candidates {
        if let Ok(raw) = std::fs::read_to_string(&path) {
            let parsed = parse_windows_terminal_fonts(&raw);
            if parsed.default_font.is_some() || !parsed.by_match_key.is_empty() {
                return parsed;
            }
        }
    }
    WindowsTerminalFonts::default()
}

fn match_windows_terminal_font(
    fonts: &WindowsTerminalFonts,
    profile: &ShellProfile,
) -> Option<String> {
    let label_l = profile.label.to_ascii_lowercase();
    let path_l = profile.path.to_ascii_lowercase();
    let id_l = profile.id.to_ascii_lowercase();

    if let Some(f) = fonts.by_match_key.get(&label_l) {
        return Some(f.clone());
    }
    for (key, face) in &fonts.by_match_key {
        if key.contains(&id_l)
            || (!label_l.is_empty() && key.contains(&label_l))
            || (id_l == "pwsh" && key.contains("pwsh"))
            || (id_l == "powershell" && key.contains("windowspowershell"))
            || (id_l == "cmd" && key.contains("cmd.exe"))
            || (id_l == "git-bash" && key.contains("git bash"))
            || (id_l.starts_with("wsl-") && key.contains(label_l.trim_start_matches("wsl: ")))
            || (!path_l.is_empty() && key.contains(&path_l))
        {
            return Some(face.clone());
        }
    }
    fonts.default_font.clone()
}

pub fn default_os_monospace_font() -> &'static str {
    if cfg!(target_os = "windows") {
        "Cascadia Mono"
    } else if cfg!(target_os = "macos") {
        "SF Mono"
    } else {
        "monospace"
    }
}

/// Resolves the effective terminal font family and whether it was auto-detected.
pub fn resolve_effective_font_family(
    settings: &TerminalSettings,
    profile: &ShellProfile,
) -> (String, bool) {
    if let Some(ref manual) = settings.font_family {
        let trimmed = manual.trim();
        if !trimmed.is_empty() {
            return (trimmed.to_string(), false);
        }
    }
    if let Some(ref pf) = profile.font_family {
        let trimmed = pf.trim();
        if !trimmed.is_empty() {
            return (trimmed.to_string(), true);
        }
    }
    (default_os_monospace_font().to_string(), true)
}

/// Legacy compatibility struct kept for any existing callers.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct AvailableShell {
    pub id: String,
    pub label: String,
    pub path: String,
    pub is_installed: bool,
    pub is_default: bool,
}

pub fn find_in_path(exe_name: &str) -> Option<PathBuf> {
    let path_var = std::env::var_os("PATH")?;
    for dir in std::env::split_paths(&path_var) {
        let candidate = dir.join(exe_name);
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    None
}

#[cfg(target_os = "windows")]
fn decode_wsl_output(bytes: &[u8]) -> String {
    // `wsl.exe -l -q` commonly outputs UTF-16LE with null bytes.
    if bytes.len() >= 2 && bytes.iter().skip(1).step_by(2).any(|&b| b == 0) {
        let u16s: Vec<u16> = bytes
            .chunks_exact(2)
            .map(|c| u16::from_le_bytes([c[0], c[1]]))
            .collect();
        String::from_utf16_lossy(&u16s)
            .trim_start_matches('\u{feff}')
            .to_string()
    } else {
        String::from_utf8_lossy(bytes)
            .trim_start_matches('\u{feff}')
            .to_string()
    }
}

#[cfg(target_os = "windows")]
fn detect_wsl_distros() -> Vec<ShellProfile> {
    let Some(wsl_path) = find_in_path("wsl.exe") else {
        return Vec::new();
    };
    let output = crate::system::command_no_window(&wsl_path)
        .args(["-l", "-q"])
        .output();
    let Ok(out) = output else {
        return Vec::new();
    };
    if !out.status.success() {
        return Vec::new();
    }
    let text = decode_wsl_output(&out.stdout);
    let mut distros = Vec::new();
    for line in text.lines() {
        let name = line.trim().trim_matches('\0');
        if name.is_empty() {
            continue;
        }
        let slug = name
            .to_ascii_lowercase()
            .chars()
            .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
            .collect::<String>();
        distros.push(ShellProfile {
            id: format!("wsl-{slug}"),
            label: format!("WSL: {name}"),
            path: wsl_path.to_string_lossy().to_string(),
            args: vec!["-d".to_string(), name.to_string()],
            env: BTreeMap::new(),
            icon_kind: ShellIconKind::Wsl,
            font_family: None,
            is_default: false,
            is_custom: false,
        });
    }
    distros
}

#[cfg(target_os = "windows")]
fn detect_git_bash() -> Option<PathBuf> {
    if let Ok(out) = crate::system::command_no_window("git")
        .args(["--exec-path"])
        .output()
    {
        if out.status.success() {
            let exec_path = String::from_utf8_lossy(&out.stdout).trim().to_string();
            if !exec_path.is_empty() {
                let p = Path::new(&exec_path);
                // Typically C:\Program Files\Git\mingw64\libexec\git-core -> ..\..\..\bin\bash.exe
                for ancestor in p.ancestors().skip(1).take(4) {
                    let cand = ancestor.join("bin").join("bash.exe");
                    if cand.is_file() {
                        return Some(cand);
                    }
                }
            }
        }
    }
    for cand in [
        r"C:\Program Files\Git\bin\bash.exe",
        r"C:\Program Files (x86)\Git\bin\bash.exe",
    ] {
        let p = PathBuf::from(cand);
        if p.is_file() {
            return Some(p);
        }
    }
    None
}

/// Discovers installed OS shell profiles automatically.
pub fn detect_system_shells() -> Vec<ShellProfile> {
    let mut profiles: Vec<ShellProfile> = Vec::new();

    #[cfg(target_os = "windows")]
    {
        let pwsh = find_in_path("pwsh.exe").or_else(|| {
            let p = PathBuf::from(r"C:\Program Files\PowerShell\7\pwsh.exe");
            p.is_file().then_some(p)
        });
        if let Some(p) = pwsh {
            profiles.push(ShellProfile {
                id: "pwsh".into(),
                label: "PowerShell 7".into(),
                path: p.to_string_lossy().to_string(),
                args: vec!["-NoLogo".into()],
                env: BTreeMap::new(),
                icon_kind: ShellIconKind::PowerShell,
                font_family: None,
                is_default: false,
                is_custom: false,
            });
        }

        let ps_path = find_in_path("powershell.exe")
            .unwrap_or_else(|| PathBuf::from(r"C:\Windows\System32\WindowsPowerShell\v1.0\powershell.exe"));
        profiles.push(ShellProfile {
            id: "powershell".into(),
            label: "Windows PowerShell".into(),
            path: ps_path.to_string_lossy().to_string(),
            args: vec!["-NoLogo".into()],
            env: BTreeMap::new(),
            icon_kind: ShellIconKind::PowerShell,
            font_family: None,
            is_default: false,
            is_custom: false,
        });

        let cmd_path = find_in_path("cmd.exe")
            .unwrap_or_else(|| PathBuf::from(r"C:\Windows\System32\cmd.exe"));
        profiles.push(ShellProfile {
            id: "cmd".into(),
            label: "Command Prompt".into(),
            path: cmd_path.to_string_lossy().to_string(),
            args: Vec::new(),
            env: BTreeMap::new(),
            icon_kind: ShellIconKind::Cmd,
            font_family: None,
            is_default: false,
            is_custom: false,
        });

        if let Some(git_bash) = detect_git_bash() {
            profiles.push(ShellProfile {
                id: "git-bash".into(),
                label: "Git Bash".into(),
                path: git_bash.to_string_lossy().to_string(),
                args: vec!["--login".into(), "-i".into()],
                env: BTreeMap::new(),
                icon_kind: ShellIconKind::Bash,
                font_family: None,
                is_default: false,
                is_custom: false,
            });
        }

        let nu_path = find_in_path("nu.exe").or_else(|| {
            std::env::var_os("LOCALAPPDATA").and_then(|local| {
                let p = PathBuf::from(local).join("Programs").join("nu").join("bin").join("nu.exe");
                p.is_file().then_some(p)
            })
        });
        if let Some(p) = nu_path {
            profiles.push(ShellProfile {
                id: "nu".into(),
                label: "Nushell".into(),
                path: p.to_string_lossy().to_string(),
                args: Vec::new(),
                env: BTreeMap::new(),
                icon_kind: ShellIconKind::Nushell,
                font_family: None,
                is_default: false,
                is_custom: false,
            });
        }

        profiles.extend(detect_wsl_distros());

        // Populate system terminal font faces from Windows Terminal settings.json.
        let wt_fonts = detect_windows_terminal_fonts();
        for p in &mut profiles {
            p.font_family = match_windows_terminal_font(&wt_fonts, p);
        }

        // Default preference on Windows: pwsh -> powershell -> cmd
        let default_id = if profiles.iter().any(|p| p.id == "pwsh") {
            "pwsh"
        } else if profiles.iter().any(|p| p.id == "powershell") {
            "powershell"
        } else {
            "cmd"
        };
        for p in &mut profiles {
            p.is_default = p.id == default_id;
        }
    }

    #[cfg(not(target_os = "windows"))]
    {
        let mut seen_paths = std::collections::HashSet::new();
        let env_shell = std::env::var("SHELL").ok();

        let mut push_shell = |path_str: &str| {
            let trimmed = path_str.trim();
            if trimmed.is_empty() || trimmed.starts_with('#') {
                return;
            }
            let p = Path::new(trimmed);
            if !p.is_file() {
                return;
            }
            if !seen_paths.insert(trimmed.to_string()) {
                return;
            }
            let name = p
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("shell")
                .to_string();
            let label = match name.as_str() {
                "zsh" => "Zsh".to_string(),
                "bash" => "Bash".to_string(),
                "fish" => "Fish".to_string(),
                "nu" => "Nushell".to_string(),
                "sh" => "POSIX sh".to_string(),
                other => other.to_string(),
            };
            let id = format!(
                "{}-{}",
                name.to_ascii_lowercase(),
                seen_paths.len()
            );
            profiles.push(ShellProfile {
                id,
                label,
                path: trimmed.to_string(),
                args: Vec::new(),
                env: BTreeMap::new(),
                icon_kind: ShellProfile::icon_for_path(trimmed),
                font_family: None,
                is_default: false,
                is_custom: false,
            });
        };

        if let Some(ref s) = env_shell {
            push_shell(s);
        }
        if let Ok(content) = std::fs::read_to_string("/etc/shells") {
            for line in content.lines() {
                push_shell(line);
            }
        }
        for fallback in ["/bin/zsh", "/bin/bash", "/usr/bin/fish", "/usr/bin/nu", "/bin/sh"] {
            push_shell(fallback);
        }

        // Normalize first zsh/bash/fish/sh IDs for predictable lookup
        let mut used_ids = std::collections::HashSet::new();
        for p in &mut profiles {
            let base = Path::new(&p.path)
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("shell")
                .to_ascii_lowercase();
            if used_ids.insert(base.clone()) {
                p.id = base;
            }
        }

        let default_path = env_shell
            .as_deref()
            .filter(|s| profiles.iter().any(|p| p.path == *s))
            .or_else(|| profiles.first().map(|p| p.path.as_str()));
        if let Some(dp) = default_path {
            let mut marked = false;
            for p in &mut profiles {
                if !marked && p.path == dp {
                    p.is_default = true;
                    marked = true;
                }
            }
        }
    }

    profiles
}

/// Merges detected system shells with user custom profiles and applies `default_shell_id`.
pub fn resolve_shell_profiles(settings: &TerminalSettings) -> Vec<ShellProfile> {
    let mut all = detect_system_shells();
    for custom in &settings.custom_profiles {
        if custom.id.trim().is_empty() || custom.path.trim().is_empty() {
            continue;
        }
        let mut p = custom.clone();
        p.is_custom = true;
        p.is_default = false;
        if p.icon_kind == ShellIconKind::Terminal {
            p.icon_kind = ShellProfile::icon_for_path(&p.path);
        }
        all.push(p);
    }

    if let Some(ref pref_id) = settings.default_shell_id {
        if all.iter().any(|p| &p.id == pref_id) {
            for p in &mut all {
                p.is_default = &p.id == pref_id;
            }
        }
    }
    if !all.is_empty() && !all.iter().any(|p| p.is_default) {
        all[0].is_default = true;
    }
    all
}

pub fn pick_profile(settings: &TerminalSettings, requested_id: Option<&str>) -> ShellProfile {
    let all = resolve_shell_profiles(settings);
    if let Some(id) = requested_id {
        if let Some(found) = all.iter().find(|p| p.id == id) {
            return found.clone();
        }
    }
    if let Some(def) = all.iter().find(|p| p.is_default) {
        return def.clone();
    }
    all.into_iter().next().unwrap_or(ShellProfile {
        id: "default".into(),
        label: if cfg!(windows) { "PowerShell".into() } else { "Shell".into() },
        path: if cfg!(windows) { "powershell.exe".into() } else { "/bin/sh".into() },
        args: Vec::new(),
        env: BTreeMap::new(),
        icon_kind: ShellIconKind::Terminal,
        font_family: None,
        is_default: true,
        is_custom: false,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_windows_terminal_jsonc_fonts() {
        let raw = r#"{
            // Default comment
            "profiles": {
                "defaults": {
                    "font": { "face": "Cascadia Code" }
                },
                "list": [
                    {
                        "name": "PowerShell 7",
                        "commandline": "pwsh.exe",
                        "font": { "face": "JetBrainsMono Nerd Font" }
                    },
                    {
                        "name": "Command Prompt",
                        "commandline": "cmd.exe"
                    }
                ]
            }
        }"#;
        let parsed = parse_windows_terminal_fonts(raw);
        assert_eq!(parsed.default_font.as_deref(), Some("Cascadia Code"));

        let pwsh = ShellProfile {
            id: "pwsh".into(),
            label: "PowerShell 7".into(),
            path: "pwsh.exe".into(),
            args: Vec::new(),
            env: BTreeMap::new(),
            icon_kind: ShellIconKind::PowerShell,
            font_family: None,
            is_default: true,
            is_custom: false,
        };
        let cmd = ShellProfile {
            id: "cmd".into(),
            label: "Command Prompt".into(),
            path: "cmd.exe".into(),
            args: Vec::new(),
            env: BTreeMap::new(),
            icon_kind: ShellIconKind::Cmd,
            font_family: None,
            is_default: false,
            is_custom: false,
        };
        assert_eq!(
            match_windows_terminal_font(&parsed, &pwsh).as_deref(),
            Some("JetBrainsMono Nerd Font")
        );
        assert_eq!(
            match_windows_terminal_font(&parsed, &cmd).as_deref(),
            Some("Cascadia Code")
        );
    }

    #[test]
    fn effective_font_prefers_manual_override_then_profile_then_os() {
        let mut settings = TerminalSettings::default();
        let mut profile = ShellProfile {
            id: "pwsh".into(),
            label: "PowerShell 7".into(),
            path: "pwsh.exe".into(),
            args: Vec::new(),
            env: BTreeMap::new(),
            icon_kind: ShellIconKind::PowerShell,
            font_family: Some("Fira Code".into()),
            is_default: true,
            is_custom: false,
        };
        assert_eq!(
            resolve_effective_font_family(&settings, &profile),
            ("Fira Code".to_string(), true)
        );
        settings.font_family = Some("Iosevka".into());
        assert_eq!(
            resolve_effective_font_family(&settings, &profile),
            ("Iosevka".to_string(), false)
        );
        settings.font_family = None;
        profile.font_family = None;
        assert_eq!(
            resolve_effective_font_family(&settings, &profile),
            (default_os_monospace_font().to_string(), true)
        );
    }
}
