use crate::components::icons::{icon, Icon};
use crate::components::{badge_pill, forge_text_input, input_box, with_shadow};
use crate::platform::primary_modifier_label;
use crate::state::{
    c, ActiveView, ForgeAppState, ModalKind, PaletteFilterTab, SettingsTab, ToolsModalTab,
};
use crate::utils::set_text_edit;
use forge_theme::{ForgeTokens, Skin};
use rune::tok::type_;
use rune::{col, el, row, text, Cursor, El, Key, KeyEvent, ScrollSpec, Tx};

#[derive(Clone)]
enum PaletteAction {
    Static(&'static str),
    SwitchSkin(Skin),
    Branch(String),
    File(String),
    StageFile(String),
    UnstageFile(String),
    Repo(String),
    Commit(String),
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum PaletteCategory {
    View,
    Git,
    Tools,
    Repo,
    Branch,
    File,
    Commit,
    Theme,
    Ai,
    Settings,
}

impl PaletteCategory {
    fn label(self) -> &'static str {
        match self {
            Self::View => "View",
            Self::Git => "Git",
            Self::Tools => "Tools",
            Self::Repo => "Repo",
            Self::Branch => "Branch",
            Self::File => "File",
            Self::Commit => "Commit",
            Self::Theme => "Theme",
            Self::Ai => "AI",
            Self::Settings => "Settings",
        }
    }

    fn matches_filter(self, filter: PaletteFilterTab) -> bool {
        match filter {
            PaletteFilterTab::All => true,
            PaletteFilterTab::Commands => {
                matches!(self, Self::Git | Self::Tools | Self::View | Self::Settings)
            }
            PaletteFilterTab::Files => self == Self::File,
            PaletteFilterTab::Branches => self == Self::Branch,
            PaletteFilterTab::Commits => self == Self::Commit,
            PaletteFilterTab::Repos => self == Self::Repo,
            PaletteFilterTab::Themes => self == Self::Theme,
            PaletteFilterTab::Ai => self == Self::Ai,
        }
    }
}

use std::cell::RefCell;

#[derive(Clone)]
struct PaletteEntry {
    key: String,
    category: PaletteCategory,
    label: String,
    description: Option<String>,
    keywords: Vec<String>,
    shortcut: String,
    action: PaletteAction,
}

#[derive(PartialEq, Eq)]
struct PaletteCacheKey {
    repo_path: String,
    current_branch: String,
    files_revision: u64,
    commits_revision: u64,
    branches_len: usize,
    recent_repos_len: usize,
    has_selected_file: bool,
    locale: u8,
    skin: u8,
    theme_mode: u8,
}

thread_local! {
    static PALETTE_CACHE: RefCell<Option<(PaletteCacheKey, Vec<PaletteEntry>)>> = const { RefCell::new(None) };
}

fn cached_palette_entries(s: &ForgeAppState) -> Vec<PaletteEntry> {
    let key = PaletteCacheKey {
        repo_path: s.repo_path.clone(),
        current_branch: s.current_branch.clone(),
        files_revision: s.files_revision,
        commits_revision: s.commits_revision,
        branches_len: s.branches.len(),
        recent_repos_len: s.prefs.recent_repos.len(),
        has_selected_file: s.selected_file.is_some(),
        locale: s.locale as u8,
        skin: s.skin as u8,
        theme_mode: s.theme_mode as u8,
    };
    PALETTE_CACHE.with(|cell| {
        if let Some((ref cached_key, ref cached_entries)) = *cell.borrow() {
            if *cached_key == key {
                return cached_entries.clone();
            }
        }
        let fresh = build_all_palette_entries(s);
        *cell.borrow_mut() = Some((key, fresh.clone()));
        fresh
    })
}

fn strip_palette_prefix(raw: &str) -> Option<String> {
    let trimmed = raw.trim_start();
    let first = trimmed.chars().next()?;
    if matches!(first, '>' | '#' | '@' | ':' | '~' | '$') {
        Some(trimmed[first.len_utf8()..].trim_start().to_string())
    } else {
        None
    }
}

fn cycle_palette_filter(current: PaletteFilterTab, reverse: bool) -> PaletteFilterTab {
    const ORDER: [PaletteFilterTab; 8] = [
        PaletteFilterTab::All,
        PaletteFilterTab::Commands,
        PaletteFilterTab::Files,
        PaletteFilterTab::Branches,
        PaletteFilterTab::Commits,
        PaletteFilterTab::Repos,
        PaletteFilterTab::Themes,
        PaletteFilterTab::Ai,
    ];
    let cur = ORDER.iter().position(|t| *t == current).unwrap_or(0);
    let next = if reverse {
        (cur + ORDER.len() - 1) % ORDER.len()
    } else {
        (cur + 1) % ORDER.len()
    };
    ORDER[next]
}

fn parse_palette_query(raw: &str, selected_filter: PaletteFilterTab) -> (PaletteFilterTab, String) {
    let trimmed = raw.trim();
    if let Some(rest) = trimmed.strip_prefix('>') {
        return (PaletteFilterTab::Commands, rest.trim().to_ascii_lowercase());
    }
    if let Some(rest) = trimmed.strip_prefix('#') {
        return (PaletteFilterTab::Files, rest.trim().to_ascii_lowercase());
    }
    if let Some(rest) = trimmed.strip_prefix('@') {
        return (PaletteFilterTab::Branches, rest.trim().to_ascii_lowercase());
    }
    if let Some(rest) = trimmed.strip_prefix(':') {
        return (PaletteFilterTab::Commits, rest.trim().to_ascii_lowercase());
    }
    if let Some(rest) = trimmed.strip_prefix('~') {
        return (PaletteFilterTab::Repos, rest.trim().to_ascii_lowercase());
    }
    if let Some(rest) = trimmed.strip_prefix('$') {
        return (PaletteFilterTab::Themes, rest.trim().to_ascii_lowercase());
    }
    (selected_filter, trimmed.to_ascii_lowercase())
}

fn build_all_palette_entries(s: &ForgeAppState) -> Vec<PaletteEntry> {
    let mod_lbl = primary_modifier_label();
    let has_repo = s.repo_status.is_some();
    let has_commits = s.repo_status.as_ref().is_some_and(|st| st.has_commits);
    let mut all = Vec::new();

    // Navigation & Repository Commands
    let mut push_static = |id: &'static str,
                           category: PaletteCategory,
                           label: String,
                           desc: Option<String>,
                           shortcut: String,
                           keywords: &[&str]| {
        all.push(PaletteEntry {
            key: id.to_string(),
            category,
            label,
            description: desc,
            keywords: keywords.iter().map(|k| (*k).to_string()).collect(),
            shortcut,
            action: PaletteAction::Static(id),
        });
    };

    if has_repo {
        push_static(
            "view_changes",
            PaletteCategory::View,
            s.i18n.t(s.locale, "app.tabChanges").to_string(),
            None,
            String::new(),
            &["changes", "diff", "commit", "stage"],
        );
        push_static(
            "view_history",
            PaletteCategory::View,
            s.i18n.t(s.locale, "app.tabHistory").to_string(),
            None,
            String::new(),
            &["history", "log", "commits", "graph"],
        );
        push_static(
            "refresh",
            PaletteCategory::Git,
            s.i18n.t(s.locale, "common.refresh").to_string(),
            None,
            "F5".to_string(),
            &["reload", "refresh", "status"],
        );
        push_static(
            "fetch",
            PaletteCategory::Git,
            s.i18n.t(s.locale, "app.fetch").to_string(),
            None,
            format!("{mod_lbl}+Shift+F"),
            &["fetch", "origin", "remote", "sync"],
        );
        push_static(
            "pull",
            PaletteCategory::Git,
            s.i18n.t(s.locale, "app.pull").to_string(),
            None,
            String::new(),
            &["pull", "sync", "download"],
        );
        push_static(
            "push",
            PaletteCategory::Git,
            s.i18n.t(s.locale, "app.push").to_string(),
            None,
            format!("{mod_lbl}+Shift+U"),
            &["push", "sync", "upload"],
        );
        push_static(
            "stage_all",
            PaletteCategory::Git,
            s.i18n.t(s.locale, "palette.stageAll").to_string(),
            None,
            String::new(),
            &["stage", "add", "all"],
        );
        push_static(
            "unstage_all",
            PaletteCategory::Git,
            s.i18n.t(s.locale, "palette.unstageAll").to_string(),
            None,
            String::new(),
            &["unstage", "reset", "all"],
        );
        push_static(
            "branch",
            PaletteCategory::Git,
            s.i18n.t(s.locale, "branchModal.title").to_string(),
            None,
            String::new(),
            &["branch", "switch", "checkout", "create"],
        );
        push_static(
            "remotes",
            PaletteCategory::Git,
            s.i18n.t(s.locale, "app.menu.manageRemotes").to_string(),
            None,
            String::new(),
            &["remote", "origin", "ssh", "https"],
        );
        if has_commits {
            push_static(
                "compare",
                PaletteCategory::Git,
                s.i18n.t(s.locale, "compareModal.title").to_string(),
                None,
                String::new(),
                &["compare", "diff", "branch"],
            );
            push_static(
                "create_tag",
                PaletteCategory::Git,
                s.i18n.t(s.locale, "app.menu.createTagHead").to_string(),
                None,
                String::new(),
                &["tag", "release", "version"],
            );
            push_static(
                "rebase",
                PaletteCategory::Git,
                s.i18n.t(s.locale, "app.historySidebar.interactiveRebase").to_string(),
                None,
                String::new(),
                &["rebase", "interactive", "squash"],
            );
            push_static(
                "bisect",
                PaletteCategory::Git,
                s.i18n.t(s.locale, "bisect.title").to_string(),
                None,
                String::new(),
                &["bisect", "bug", "search"],
            );
            push_static(
                "worktree",
                PaletteCategory::Tools,
                s.i18n.t(s.locale, "tools.worktreeTitle").to_string(),
                None,
                String::new(),
                &["worktree", "workspace"],
            );
        }
        push_static(
            "stash",
            PaletteCategory::Git,
            s.i18n.t(s.locale, "wsModal.titleStash").to_string(),
            None,
            String::new(),
            &["stash", "save", "pop"],
        );
        push_static(
            "conflict",
            PaletteCategory::Git,
            s.i18n.t(s.locale, "conflict.title").to_string(),
            None,
            String::new(),
            &["conflict", "merge", "resolve"],
        );
        push_static(
            "tools",
            PaletteCategory::Tools,
            s.i18n.t(s.locale, "tools.title").to_string(),
            None,
            String::new(),
            &["reflog", "submodule", "worktree", "tools", "maintenance"],
        );
        push_static(
            "terminal",
            PaletteCategory::Tools,
            s.i18n.t(s.locale, "terminal.toggleCommand").to_string(),
            None,
            format!("{mod_lbl}+`"),
            &["terminal", "shell", "cli", "bash", "powershell"],
        );
    }

    push_static(
        "open_repo",
        PaletteCategory::Repo,
        s.i18n.t(s.locale, "app.menu.openRepo").to_string(),
        None,
        format!("{mod_lbl}+O"),
        &["open", "repository", "folder"],
    );
    push_static(
        "clone_repo",
        PaletteCategory::Repo,
        s.i18n.t(s.locale, "app.menu.cloneUrl").to_string(),
        None,
        String::new(),
        &["clone", "url", "repository"],
    );
    push_static(
        "init_repo",
        PaletteCategory::Repo,
        s.i18n.t(s.locale, "app.menu.initRepo").to_string(),
        None,
        String::new(),
        &["init", "new", "sha256", "sha1"],
    );

    // AI Commands
    push_static(
        "ai",
        PaletteCategory::Ai,
        s.i18n.t(s.locale, "palette.askAi").to_string(),
        None,
        String::new(),
        &["ai", "assistant", "ask"],
    );
    if has_repo {
        push_static(
            "ai_commit",
            PaletteCategory::Ai,
            s.i18n.t(s.locale, "palette.aiGenerateCommit").to_string(),
            None,
            String::new(),
            &["ai", "commit", "message", "generate"],
        );
        push_static(
            "ai_review",
            PaletteCategory::Ai,
            s.i18n.t(s.locale, "palette.aiReview").to_string(),
            None,
            String::new(),
            &["ai", "review", "changes"],
        );
        if s.selected_file.is_some() {
            push_static(
                "ai_explain_diff",
                PaletteCategory::Ai,
                s.i18n.t(s.locale, "palette.aiExplainDiff").to_string(),
                None,
                String::new(),
                &["ai", "explain", "diff"],
            );
        }
    }

    // Settings / Diagnostics / Accounts
    push_static(
        "accounts",
        PaletteCategory::Settings,
        s.i18n.t(s.locale, "wsModal.titleAuthManager").to_string(),
        None,
        String::new(),
        &["account", "github", "gitlab", "auth", "token"],
    );
    push_static(
        "settings",
        PaletteCategory::Settings,
        s.i18n.t(s.locale, "app.menu.settings").to_string(),
        None,
        format!("{mod_lbl}+,"),
        &["settings", "preferences", "config"],
    );
    push_static(
        "diagnostics",
        PaletteCategory::Settings,
        s.i18n.t(s.locale, "wsModal.titleDiag").to_string(),
        None,
        String::new(),
        &["diagnostics", "version", "os", "git"],
    );
    push_static(
        "logs",
        PaletteCategory::Settings,
        s.i18n.t(s.locale, "wsModal.titleLogs").to_string(),
        None,
        String::new(),
        &["logs", "errors", "debug"],
    );
    push_static(
        "locale",
        PaletteCategory::Settings,
        format!("{} (EN/ID)", s.i18n.t(s.locale, "wsModal.settings.languageLabel")),
        None,
        String::new(),
        &["language", "locale", "english", "indonesia"],
    );

    // Themes
    push_static(
        "theme_mode",
        PaletteCategory::Theme,
        s.i18n.t(s.locale, "wsModal.settings.themeLabel").to_string(),
        Some(match s.theme_mode {
            forge_theme::ThemeMode::Light => "Light → Dark".into(),
            forge_theme::ThemeMode::Dark => "Dark → Light".into(),
        }),
        String::new(),
        &["theme", "dark", "light", "mode"],
    );
    for sk in Skin::ALL {
        all.push(PaletteEntry {
            key: format!("skin-{}", sk.label()),
            category: PaletteCategory::Theme,
            label: format!("{}: {}", s.i18n.t(s.locale, "desktop.skin"), sk.label()),
            description: None,
            keywords: vec!["skin".into(), "theme".into(), sk.label().to_ascii_lowercase()],
            shortcut: if s.skin == sk { "active".into() } else { String::new() },
            action: PaletteAction::SwitchSkin(sk),
        });
    }

    // Dynamic Branches
    if let Some(prev) = s
        .prefs
        .recent_branches
        .iter()
        .find(|b| *b != &s.current_branch && s.branches.contains(b))
    {
        all.push(PaletteEntry {
            key: format!("branch-prev-{prev}"),
            category: PaletteCategory::Branch,
            label: s.i18n.t_with(s.locale, "palette.switchPreviousBranch", &[("name", prev)]),
            description: None,
            keywords: vec!["previous".into(), "branch".into(), prev.to_ascii_lowercase()],
            shortcut: String::new(),
            action: PaletteAction::Branch(prev.clone()),
        });
    }
    for b in &s.branches {
        all.push(PaletteEntry {
            key: format!("branch-{b}"),
            category: PaletteCategory::Branch,
            label: b.clone(),
            description: None,
            keywords: vec!["branch".into(), "checkout".into(), "switch".into()],
            shortcut: if b == &s.current_branch {
                "current".into()
            } else {
                String::new()
            },
            action: PaletteAction::Branch(b.clone()),
        });
    }

    // Dynamic Changed Files (+ quick stage/unstage)
    for f in &s.files {
        all.push(PaletteEntry {
            key: format!("file-{}", f.path),
            category: PaletteCategory::File,
            label: f.path.clone(),
            description: Some(if f.staged { "Staged".into() } else { "Unstaged".into() }),
            keywords: vec!["file".into(), "diff".into(), f.status.to_ascii_lowercase()],
            shortcut: f.status.clone(),
            action: PaletteAction::File(f.path.clone()),
        });
        if f.staged {
            all.push(PaletteEntry {
                key: format!("unstage-{}", f.path),
                category: PaletteCategory::File,
                label: s.i18n.t_with(s.locale, "palette.unstageFile", &[("path", &f.path)]),
                description: None,
                keywords: vec!["unstage".into(), "file".into()],
                shortcut: String::new(),
                action: PaletteAction::UnstageFile(f.path.clone()),
            });
        } else {
            all.push(PaletteEntry {
                key: format!("stage-{}", f.path),
                category: PaletteCategory::File,
                label: s.i18n.t_with(s.locale, "palette.stageFile", &[("path", &f.path)]),
                description: None,
                keywords: vec!["stage".into(), "file".into()],
                shortcut: String::new(),
                action: PaletteAction::StageFile(f.path.clone()),
            });
        }
    }

    // Dynamic Recent Repos
    for (i, rp) in s.prefs.recent_repos.iter().enumerate() {
        let (primary_name, folder_opt) = s.repo_display_with_folder(rp);
        let display = if let Some(folder) = folder_opt {
            format!("{primary_name} ({folder})")
        } else {
            primary_name
        };
        all.push(PaletteEntry {
            key: format!("repo-{i}"),
            category: PaletteCategory::Repo,
            label: display,
            description: Some(rp.clone()),
            keywords: vec!["repo".into(), "repository".into(), rp.to_ascii_lowercase()],
            shortcut: if rp == &s.repo_path {
                "active".into()
            } else {
                String::new()
            },
            action: PaletteAction::Repo(rp.clone()),
        });
    }

    // Dynamic Commits
    for cmt in s.commits.iter().take(60) {
        all.push(PaletteEntry {
            key: format!("cmt-{}", cmt.info.sha),
            category: PaletteCategory::Commit,
            label: format!("{} · {}", cmt.info.short_sha, cmt.info.summary),
            description: Some(cmt.info.author.clone()),
            keywords: vec![
                "commit".into(),
                cmt.info.sha.to_ascii_lowercase(),
                cmt.info.author.to_ascii_lowercase(),
            ],
            shortcut: cmt.info.short_sha.clone(),
            action: PaletteAction::Commit(cmt.info.sha.clone()),
        });
    }

    all
}

fn match_score(entry: &PaletteEntry, q: &str) -> Option<i32> {
    if q.is_empty() {
        return Some(0);
    }
    let lbl = entry.label.to_ascii_lowercase();
    if lbl == q {
        return Some(100);
    }
    if lbl.starts_with(q) {
        return Some(80);
    }
    if lbl.contains(q) {
        return Some(60);
    }
    if entry
        .description
        .as_deref()
        .is_some_and(|d| d.to_ascii_lowercase().contains(q))
    {
        return Some(40);
    }
    if entry
        .keywords
        .iter()
        .any(|k| k.to_ascii_lowercase().contains(q))
    {
        return Some(30);
    }
    if entry.category.label().to_ascii_lowercase().contains(q) {
        return Some(20);
    }
    None
}

fn filter_palette_entries(
    all: Vec<PaletteEntry>,
    filter: PaletteFilterTab,
    q: &str,
) -> Vec<PaletteEntry> {
    let mut scored: Vec<(i32, usize, PaletteEntry)> = all
        .into_iter()
        .enumerate()
        .filter_map(|(idx, e)| {
            if !e.category.matches_filter(filter) {
                return None;
            }
            let sc = match_score(&e, q)?;
            Some((sc, idx, e))
        })
        .collect();
    if !q.is_empty() {
        scored.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
    }
    scored.into_iter().take(48).map(|(_, _, e)| e).collect()
}

fn run_palette_entry(s: &mut ForgeAppState, action: PaletteAction) {
    match action {
        PaletteAction::Static(id) => match id {
            "view_changes" => s.active_view = ActiveView::Changes,
            "view_history" => s.active_view = ActiveView::History,
            "refresh" => {
                s.refresh_repo();
                let msg = s.i18n.t(s.locale, "statusMsg.refreshedRepo").to_string();
                s.set_status(msg, false);
            }
            "fetch" => s.fetch_origin(),
            "pull" => s.pull_origin(),
            "push" => s.push_origin(),
            "stage_all" => s.stage_all(),
            "unstage_all" => s.unstage_all(),
            "branch" => s.active_modal = Some(ModalKind::Branch),
            "remotes" => s.open_remotes_modal(),
            "compare" => s.open_compare_modal(None, None),
            "create_tag" => s.open_create_tag_modal(None),
            "rebase" => s.open_interactive_rebase_modal(),
            "stash" => s.active_modal = Some(ModalKind::StashPrompt),
            "conflict" => s.active_modal = Some(ModalKind::ConflictEditor),
            "bisect" => s.active_modal = Some(ModalKind::BisectWizard),
            "worktree" => s.active_modal = Some(ModalKind::Worktree),
            "tools" => s.open_tools_modal(ToolsModalTab::Reflog),
            "open_repo" => s.open_open_repo_modal(),
            "clone_repo" => s.open_clone_modal(),
            "init_repo" => s.open_init_modal(),
            "ai" => {
                s.ai_task = "custom_ask".into();
                s.active_modal = Some(ModalKind::AiAssistant);
            }
            "ai_commit" => {
                let waker = s.ui_waker.clone();
                s.start_ai_task_async("commit_message", "", true, waker);
            }
            "ai_review" => {
                s.ai_task = "review_changes".into();
                s.active_modal = Some(ModalKind::AiAssistant);
            }
            "ai_explain_diff" => {
                s.ai_task = "explain_diff".into();
                s.active_modal = Some(ModalKind::AiAssistant);
            }
            "accounts" => s.open_accounts_modal(),
            "settings" => s.open_settings_modal(SettingsTab::Git),
            "diagnostics" => s.open_diagnostics_modal(),
            "logs" => s.open_logs_modal(),
            "theme_mode" => {
                s.theme_mode = s.theme_mode.toggle();
                s.persist_prefs();
            }
            "locale" => {
                s.locale = s.locale.toggle();
                s.persist_prefs();
            }
            "terminal" => s.terminal_open = !s.terminal_open,
            _ => {}
        },
        PaletteAction::SwitchSkin(sk) => {
            s.skin = sk;
            s.persist_prefs();
        }
        PaletteAction::Branch(b) => s.switch_branch(&b),
        PaletteAction::File(path) => {
            s.active_view = ActiveView::Changes;
            s.select_file(&path);
        }
        PaletteAction::StageFile(path) => {
            let _ = forge_core::git::stage_file(&s.repo_path, &path);
            s.refresh_repo();
        }
        PaletteAction::UnstageFile(path) => {
            let _ = forge_core::git::unstage_file(&s.repo_path, &path);
            s.refresh_repo();
        }
        PaletteAction::Repo(rp) => {
            s.try_open_startup_repo(&rp);
        }
        PaletteAction::Commit(sha) => {
            s.active_view = ActiveView::History;
            s.select_commit(&sha);
        }
    }
    s.command_palette_open = false;
    set_text_edit(&mut s.command_query_edit, "");
    s.command_palette_highlight = 0;
    s.command_palette_filter = PaletteFilterTab::All;
}

pub fn command_palette_overlay(s: &ForgeAppState, t: ForgeTokens) -> El {
    let all_entries = cached_palette_entries(s);

    let tabs_meta: [(PaletteFilterTab, &str, Option<&str>, usize); 8] = [
        (
            PaletteFilterTab::All,
            "palette.filterAll",
            None,
            all_entries.len(),
        ),
        (
            PaletteFilterTab::Commands,
            "palette.filterCommands",
            Some(">"),
            all_entries
                .iter()
                .filter(|e| e.category.matches_filter(PaletteFilterTab::Commands))
                .count(),
        ),
        (
            PaletteFilterTab::Files,
            "palette.filterFiles",
            Some("#"),
            all_entries
                .iter()
                .filter(|e| e.category.matches_filter(PaletteFilterTab::Files))
                .count(),
        ),
        (
            PaletteFilterTab::Branches,
            "palette.filterBranches",
            Some("@"),
            all_entries
                .iter()
                .filter(|e| e.category.matches_filter(PaletteFilterTab::Branches))
                .count(),
        ),
        (
            PaletteFilterTab::Commits,
            "palette.filterCommits",
            Some(":"),
            all_entries
                .iter()
                .filter(|e| e.category.matches_filter(PaletteFilterTab::Commits))
                .count(),
        ),
        (
            PaletteFilterTab::Repos,
            "palette.filterRepos",
            Some("~"),
            all_entries
                .iter()
                .filter(|e| e.category.matches_filter(PaletteFilterTab::Repos))
                .count(),
        ),
        (
            PaletteFilterTab::Themes,
            "palette.filterThemes",
            Some("$"),
            all_entries
                .iter()
                .filter(|e| e.category.matches_filter(PaletteFilterTab::Themes))
                .count(),
        ),
        (
            PaletteFilterTab::Ai,
            "palette.filterAi",
            None,
            all_entries
                .iter()
                .filter(|e| e.category.matches_filter(PaletteFilterTab::Ai))
                .count(),
        ),
    ];

    let (effective_filter, clean_query) =
        parse_palette_query(&s.command_query_edit.text, s.command_palette_filter);
    let entries = filter_palette_entries(all_entries, effective_filter, &clean_query);
    let total = entries.len();
    let highlighted_idx = if total == 0 {
        0
    } else {
        s.command_palette_highlight.min(total - 1)
    };

    let count_text = if total == 1 {
        s.i18n.t(s.locale, "palette.resultsCountSingular").to_string()
    } else {
        s.i18n
            .t_with(s.locale, "palette.resultsCount", &[("count", &total.to_string())])
    };

    let mut chips_row = row().w_full().min_w(0.0).flex_wrap().gap(4.0).items_center();
    for (tab_id, key_i18n, prefix_opt, cnt) in tabs_meta {
        if cnt == 0 && tab_id != PaletteFilterTab::All {
            continue;
        }
        let active = effective_filter == tab_id;
        let mut chip_inner = row().gap(4.0).items_center();
        if let Some(pref) = prefix_opt {
            chip_inner = chip_inner.child(
                text(pref)
                    .font(type_::LABEL)
                    .color(if active { c(t.text_accent) } else { c(t.text_muted) }),
            );
        }
        chip_inner = chip_inner
            .child(
                text(s.i18n.t(s.locale, key_i18n))
                    .font(type_::LABEL)
                    .color(if active { c(t.text_accent) } else { c(t.text) }),
            )
            .child(
                text(cnt.to_string())
                    .font(type_::LABEL)
                    .color(c(t.text_muted)),
            );

        chips_row = chips_row.child(
            el().key(format!("palette-chip-{}", key_i18n))
                .px(7.0)
                .py(3.0)
                .radius(t.radius_sm)
                .fill(if active { c(t.bg_selected) } else { c(t.surface_elevated) })
                .hover_fill(c(t.bg_hover))
                .border(1.0, if active { c(t.accent) } else { c(t.border_muted) })
                .cursor(Cursor::Pointer)
                .on_press(move |s: &mut ForgeAppState, tx: &mut Tx| {
                    s.command_palette_filter = tab_id;
                    s.command_palette_highlight = 0;
                    if let Some(stripped) = strip_palette_prefix(&s.command_query_edit.text) {
                        set_text_edit(&mut s.command_query_edit, &stripped);
                    }
                    tx.scroll_to_y("cmd-palette-list-scroll", 0.0);
                    tx.focus("cmd-palette-search", false);
                })
                .child(chip_inner),
        );
    }

    let mut list = col().gap(4.0).w_full().min_w(0.0);
    if entries.is_empty() {
        list = list.child(
            col().w_full().padding(16.0).gap(6.0).items_center().child(
                text(s.i18n.t(s.locale, "palette.noMatch"))
                    .font(type_::BODY)
                    .color(c(t.text_muted)),
            ).child(
                text(s.i18n.t(s.locale, "palette.prefixHelp"))
                    .font(type_::LABEL)
                    .color(c(t.text_muted))
                    .w_full()
                    .min_w(0.0)
                    .wrap(),
            ),
        );
    } else {
        for (idx, item) in entries.into_iter().enumerate() {
            let action_owned = item.action.clone();
            let highlighted = idx == highlighted_idx;
            let mut label_col = col().min_w(0.0).grow(1.0).gap(1.0).child(
                text(item.label).font(type_::BODY).color(c(t.text)).truncate(),
            );
            if let Some(desc) = item.description {
                label_col = label_col.child(
                    text(desc)
                        .font(type_::LABEL)
                        .color(c(t.text_muted))
                        .truncate_middle(),
                );
            }

            let cat_icon = match item.category {
                PaletteCategory::Git => Icon::GitCompare,
                PaletteCategory::File => Icon::File,
                PaletteCategory::Branch => Icon::Branch,
                PaletteCategory::Commit => Icon::History,
                PaletteCategory::Repo => Icon::Folder,
                PaletteCategory::View => Icon::Eye,
                PaletteCategory::Tools => Icon::Sliders,
                PaletteCategory::Ai => Icon::Sparkles,
                PaletteCategory::Theme => Icon::Palette,
                PaletteCategory::Settings => Icon::Settings,
            };
            let mut r = row()
                .w_full()
                .min_w(0.0)
                .justify_between()
                .items_center()
                .gap(8.0)
                .child(
                    row()
                        .min_w(0.0)
                        .grow(1.0)
                        .gap(8.0)
                        .items_center()
                        .child(icon(cat_icon, 13.0, if highlighted { t.text_accent } else { t.text_muted }))
                        .child(badge_pill(
                            item.category.label(),
                            t.bg_subtle,
                            t.text_muted,
                            t.border_muted,
                            t,
                        ))
                        .child(label_col),
                );
            if !item.shortcut.is_empty() {
                r = r.child(badge_pill(&item.shortcut, t.surface, t.text_muted, t.border, t));
            }
            list = list.child(
                el().key(format!("cmd-item-{}", item.key))
                    .w_full()
                    .px(10.0)
                    .py(7.0)
                    .radius(t.radius_sm)
                    .fill(if highlighted { c(t.bg_selected) } else { c(t.surface_elevated) })
                    .hover_fill(c(t.bg_hover))
                    .border(1.0, if highlighted { c(t.accent) } else { c(t.border_muted) })
                    .cursor(Cursor::Pointer)
                    .on_press(move |s: &mut ForgeAppState| run_palette_entry(s, action_owned.clone()))
                    .child(r),
            );
        }
    }

    let mut search_inner = row()
        .w_full()
        .min_w(0.0)
        .items_center()
        .gap(4.0)
        .child(
            forge_text_input(
                &s.command_query_edit,
                "cmd-palette-search",
                s.i18n.t(s.locale, "palette.placeholder"),
                13.0,
                t,
            )
            .autofocus()
            .on_edit(|s: &mut ForgeAppState| {
                s.command_palette_highlight = 0;
                &mut s.command_query_edit
            })
            .on_input_change(|_s: &mut ForgeAppState, tx: &mut Tx| {
                tx.scroll_to_y("cmd-palette-list-scroll", 0.0);
            })
            .on_submit(|s: &mut ForgeAppState, _tx| {
                let (eff, cq) =
                    parse_palette_query(&s.command_query_edit.text, s.command_palette_filter);
                let list_now = filter_palette_entries(cached_palette_entries(s), eff, &cq);
                if !list_now.is_empty() {
                    let pick = s.command_palette_highlight.min(list_now.len() - 1);
                    let action = list_now.into_iter().nth(pick).unwrap().action;
                    run_palette_entry(s, action);
                }
            })
            .grow(1.0),
        );
    if !s.command_query_edit.text.is_empty() {
        search_inner = search_inner.child(
            el().key("cmd-palette-clear")
                .px(6.0)
                .cursor(Cursor::Pointer)
                .on_press(|s: &mut ForgeAppState, tx: &mut Tx| {
                    set_text_edit(&mut s.command_query_edit, "");
                    s.command_palette_highlight = 0;
                    tx.scroll_to_y("cmd-palette-list-scroll", 0.0);
                    tx.focus("cmd-palette-search", false);
                })
                .child(icon(Icon::Close, 11.0, t.text_muted)),
        );
    }

    let max_dialog_h = (s.window_size[1] - 48.0).clamp(280.0, 540.0);
    let dialog = with_shadow(
        col()
            .key("command-palette")
            .role("dialog")
            .label(s.i18n.t(s.locale, "palette.title"))
            .modal(true, |s: &mut ForgeAppState| {
                s.command_palette_open = false;
            })
            .w_full()
            .max_w(600.0)
            .max_h(max_dialog_h)
            .padding(14.0)
            .gap(10.0)
            .radius(t.radius_lg)
            .fill(c(t.surface))
            .border(t.panel_border_width, c(t.border)),
        t,
        t.shadow_lg_offset,
    )
        .on_key_preview(|s: &mut ForgeAppState, e: &KeyEvent, tx: &mut Tx| {
            if e.key == Key::Tab {
                let (eff, _) =
                    parse_palette_query(&s.command_query_edit.text, s.command_palette_filter);
                s.command_palette_filter = cycle_palette_filter(eff, e.mods.shift);
                if let Some(stripped) = strip_palette_prefix(&s.command_query_edit.text) {
                    set_text_edit(&mut s.command_query_edit, &stripped);
                }
                s.command_palette_highlight = 0;
                tx.scroll_to_y("cmd-palette-list-scroll", 0.0);
                return true;
            }
            let (eff, cq) =
                parse_palette_query(&s.command_query_edit.text, s.command_palette_filter);
            let items = filter_palette_entries(cached_palette_entries(s), eff, &cq);
            let len = items.len();
            if len == 0 {
                return false;
            }
            match e.key {
                Key::Down => {
                    s.command_palette_highlight = (s.command_palette_highlight + 1) % len;
                    let target_key = format!("cmd-item-{}", items[s.command_palette_highlight].key);
                    tx.scroll_into_view_in("cmd-palette-list-scroll", target_key);
                    true
                }
                Key::Up => {
                    s.command_palette_highlight = if s.command_palette_highlight == 0 {
                        len - 1
                    } else {
                        s.command_palette_highlight - 1
                    };
                    let target_key = format!("cmd-item-{}", items[s.command_palette_highlight].key);
                    tx.scroll_into_view_in("cmd-palette-list-scroll", target_key);
                    true
                }
                _ => false,
            }
        })
        .child(
            row()
                .w_full()
                .justify_between()
                .items_center()
                .child(
                    row()
                        .gap(8.0)
                        .items_center()
                        .child(icon(Icon::Search, 14.0, t.text_accent))
                        .child(
                            text(s.i18n.t(s.locale, "palette.title"))
                                .font(type_::TITLE)
                                .color(c(t.text)),
                        ),
                )
                .child(
                    el().key("close-command-palette")
                        .px(8.0)
                        .py(4.0)
                        .radius(t.radius_sm)
                        .fill(c(t.surface_elevated))
                        .hover_fill(c(t.bg_subtle))
                        .border(t.control_border_width, c(t.border))
                        .cursor(Cursor::Pointer)
                        .on_press(|s: &mut ForgeAppState| s.command_palette_open = false)
                        .child(text("Esc").font(type_::LABEL).color(c(t.text))),
                ),
        )
        .child(input_box(search_inner, false, t))
        .child(chips_row)
        .child(
            col()
                .key("cmd-palette-list-scroll")
                .w_full()
                .min_w(0.0)
                .shrink()
                .min_h(0.0)
                .max_h((max_dialog_h - 200.0).max(120.0))
                .scroll(ScrollSpec::default())
                .child(list),
        )
        .child(
            row()
                .w_full()
                .flex_wrap()
                .justify_between()
                .items_center()
                .pt(6.0)
                .border_sides([1.0, 0.0, 0.0, 0.0], c(t.border_muted))
                .child(
                    text(s.i18n.t(s.locale, "palette.footerHints"))
                        .font(type_::LABEL)
                        .color(c(t.text_muted))
                        .min_w(0.0)
                        .shrink()
                        .wrap(),
                )
                .child(
                    text(count_text)
                        .font(type_::LABEL)
                        .color(c(t.text_muted)),
                ),
        );

    el().key("command-palette-overlay")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .padding(12.0)
        .center()
        .on_escape(|s: &mut ForgeAppState, _tx| s.command_palette_open = false)
        .child(
            el().key("command-palette-backdrop")
                .absolute(0.0, 0.0)
                .w_full()
                .h_full()
                .fill(c(t.bg_overlay)),
        )
        .child(dialog)
}
