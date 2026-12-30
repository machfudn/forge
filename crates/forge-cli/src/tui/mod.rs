pub mod input;
pub mod theme;

use std::io;
use std::path::PathBuf;
use crossterm::{
    cursor::Show as ShowCursor,
    event::{self, DisableMouseCapture, EnableMouseCapture, Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers, MouseButton, MouseEvent, MouseEventKind},
    execute,
    terminal::{disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen},
};
use forge_core::ai::AiManager;
use forge_core::git::{
    self, AccountManager, AheadBehind, BranchInfo, CommitDetail, CommitInfo, FileEntry, RepoStatus,
};
use forge_i18n::{I18n, Locale};
use input::TextInput;
use ratatui::{
    backend::CrosstermBackend,
    layout::{Constraint, Direction, Layout, Rect},
    style::{Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, Clear, List, ListItem, ListState, Paragraph, Wrap},
    Terminal,
};

#[derive(Clone, Copy, PartialEq, Eq)]
enum MainView {
    Changes,
    History,
    GitHub,
    Workspace,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum SidebarFocus {
    Staged,
    Unstaged,
    Branches,
    Stashes,
}

#[derive(Clone, PartialEq)]
enum Modal {
    None,
    CommandPalette { input: TextInput, selected: usize },
    CommitInput { input: TextInput, amend: bool },
    BranchCreate(TextInput),
    StashInput(TextInput),
    Message(String),
    Confirm { title: String, body: String, danger: bool, on_yes: ConfirmAction },
    Help { scroll: u16 },
}

#[derive(Clone, Debug, PartialEq)]
enum ConfirmAction {
    DiscardFile(String),
    DiscardAll,
    DiscardSelected(Vec<String>),
    StashPopLatest,
    StashPop(String),
    StashDrop(String),
    UndoCommit,
    ForcePush,
    DeleteBranch(String, bool),
    DeleteRemoteBranch(String),
    ResetHard(String),
    ClearIndexLock,
    DiscardLines(String, Vec<usize>, String),
    DiscardHunk(String),
}

impl Modal {
    fn is_input(&self) -> bool {
        matches!(self, Modal::CommandPalette { .. } | Modal::CommitInput { .. } | Modal::BranchCreate(_) | Modal::StashInput(_))
    }
    fn is_none(&self) -> bool { matches!(self, Modal::None) }
}

#[derive(Clone)]
struct PaletteCommand {
    id: &'static str,
    category: &'static str,
    label: String,
    shortcut: &'static str,
    keywords: &'static str,
    danger: bool,
}

fn palette_commands(app: &App) -> Vec<PaletteCommand> {
    let upstream = app.ahead_behind.as_ref().and_then(|ab| ab.upstream.clone())
        .unwrap_or_else(|| app.status.branch.clone());
    let mut v: Vec<PaletteCommand> = vec![
        PaletteCommand { id: "stage_all", category: "Changes", label: "Stage All Changes".into(), shortcut: "S", keywords: "stage add all", danger: false },
        PaletteCommand { id: "unstage_all", category: "Changes", label: "Unstage All Changes".into(), shortcut: "U", keywords: "unstage reset all", danger: false },
        PaletteCommand { id: "commit", category: "Changes", label: "Commit Staged Changes".into(), shortcut: "c", keywords: "commit message", danger: false },
        PaletteCommand { id: "ai_commit", category: "AI", label: "AI Generate Commit Message".into(), shortcut: "a", keywords: "ai commit message generate", danger: false },
        PaletteCommand { id: "undo_commit", category: "History", label: "Undo Last Commit".into(), shortcut: "u", keywords: "undo soft reset", danger: true },
        PaletteCommand { id: "push", category: "Sync", label: format!("Push to {upstream}"), shortcut: "p / Ctrl+Shift+U", keywords: "push upstream remote", danger: false },
        PaletteCommand { id: "pull", category: "Sync", label: format!("Pull from {upstream}"), shortcut: "P / Ctrl+Shift+P", keywords: "pull upstream remote", danger: false },
        PaletteCommand { id: "fetch", category: "Sync", label: format!("Fetch from {upstream}"), shortcut: "f / Ctrl+Shift+F", keywords: "fetch upstream remote", danger: false },
        PaletteCommand { id: "branch_create", category: "Branch", label: "Create New Branch".into(), shortcut: "b", keywords: "branch create new", danger: false },
        PaletteCommand { id: "stash_save", category: "Stash", label: "Stash Changes".into(), shortcut: "z", keywords: "stash save", danger: false },
        PaletteCommand { id: "stash_pop", category: "Stash", label: "Pop Latest Stash".into(), shortcut: "Z", keywords: "stash pop apply", danger: true },
        PaletteCommand { id: "view_changes", category: "View", label: "View: Changes & Diff".into(), shortcut: "1", keywords: "view changes diff", danger: false },
        PaletteCommand { id: "view_history", category: "View", label: "View: Commit History".into(), shortcut: "2", keywords: "view history log", danger: false },
        PaletteCommand { id: "view_github", category: "View", label: "View: GitHub PRs & Issues".into(), shortcut: "3", keywords: "view github providers pr", danger: false },
        PaletteCommand { id: "view_workspace", category: "View", label: "View: Workspace Tools".into(), shortcut: "4", keywords: "view workspace tools", danger: false },
        PaletteCommand { id: "refresh", category: "View", label: "Refresh Repository".into(), shortcut: "r / F5", keywords: "refresh reload", danger: false },
    ];
    v.extend(app.extra_palette_commands());
    v
}

fn fuzzy_match(query: &str, target: &str) -> bool {
    let q: Vec<char> = query.to_lowercase().chars().filter(|c| !c.is_whitespace()).collect();
    if q.is_empty() { return true; }
    let binding = target.to_lowercase();
    let mut it = binding.chars();
    for qc in q {
        loop {
            match it.next() {
                Some(c) if c == qc => break,
                Some(_) => continue,
                None => return false,
            }
        }
    }
    true
}

fn palette_filtered<'a>(cmds: &'a [PaletteCommand], query: &str) -> Vec<&'a PaletteCommand> {
    cmds.iter().filter(|c| {
        fuzzy_match(query, &c.label) || fuzzy_match(query, c.keywords) || fuzzy_match(query, c.id)
    }).collect()
}

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
enum Action {
    Quit,
    Ignore,
    ModalKey,
    OpenPalette,
    OpenHelp,
    Refresh,
    FetchRemote,
    PushRemote,
    PullRemote,
    OpenRepoPicker,
    OpenSettings,
    ToggleTerminal,
    PassThrough,
}

/// Dispatch order (locked):
/// 1. Ctrl+C: quit only when no modal; ignored in any modal; never inserts `c`.
/// 2. Active modal handles the key.
/// 3. Desktop combos (Ctrl+K palette, Ctrl+P legacy alias, F5, Ctrl+O, Ctrl+,, Ctrl+`, Ctrl+Shift+F/U/P).
/// 4. Legacy TUI keys (handled by caller via PassThrough).
fn resolve_action(key: &KeyEvent, modal: &Modal) -> Action {
    let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
    let shift = key.modifiers.contains(KeyModifiers::SHIFT);
    if ctrl && key.code == KeyCode::Char('c') {
        return if modal.is_none() { Action::Quit } else { Action::Ignore };
    }
    if key.code == KeyCode::F(5) {
        return Action::Refresh;
    }
    if !modal.is_none() {
        return Action::ModalKey;
    }
    if ctrl && key.code == KeyCode::Char('k') {
        return Action::OpenPalette;
    }
    if ctrl && key.code == KeyCode::Char('p') && !shift {
        return Action::OpenPalette;
    }
    if ctrl && shift && key.code == KeyCode::Char('P') {
        return Action::PullRemote;
    }
    if ctrl && shift && key.code == KeyCode::Char('F') {
        return Action::FetchRemote;
    }
    if ctrl && shift && key.code == KeyCode::Char('U') {
        return Action::PushRemote;
    }
    if ctrl && key.code == KeyCode::Char('o') {
        return Action::OpenRepoPicker;
    }
    if ctrl && key.code == KeyCode::Char(',') {
        return Action::OpenSettings;
    }
    if ctrl && key.code == KeyCode::Char('`') {
        return Action::ToggleTerminal;
    }
    if key.code == KeyCode::Char(':') {
        return Action::OpenPalette;
    }
    if key.code == KeyCode::Char('?') {
        return Action::OpenHelp;
    }
    Action::PassThrough
}

const HELP_TEXT: &str = "\
FORGE TUI — Keyboard Shortcuts

Global
  ?            This help
  Ctrl+K / Ctrl+P / :  Command Palette
  F5 / r       Refresh
  Ctrl+O       Open Repository
  Ctrl+,       Settings
  Ctrl+`       Terminal drawer
  Esc          Close layer / exit mode
  q            Quit (no modal)
  Tab          Cycle sidebar focus
  1 2 3 4      Views: Changes / History / Providers / Workspace

Changes
  j/k, arrows  Move selection
  Space        Stage / unstage toggled file
  S / U        Stage all / Unstage all
  c            Commit dialog (Ctrl+S commit, Tab amend)
  a            AI commit message
  Enter / m    File action menu
  J/K PgUp/PgDn Scroll diff

History / Sync
  p            Push (upstream)
  P / Ctrl+Shift+P  Pull (upstream)
  f / Ctrl+Shift+F  Fetch (upstream)
  u            Undo last commit
  b            New branch
  z / Z        Stash save / pop latest (confirm)

Text fields: arrows/Home/End move, Delete/Backspace edit.
Mouse: click sidebar pane to focus, wheel scrolls diff/history.
";


struct App {
    repo: String,
    i18n: I18n,
    locale: Locale,
    ai: AiManager,
    accounts: AccountManager,
    data_dir: PathBuf,
    busy: Option<String>,
    status: RepoStatus,
    ahead_behind: Option<AheadBehind>,
    branches: Vec<BranchInfo>,
    stashes: Vec<String>,
    history: Vec<CommitInfo>,
    commit_detail: Option<CommitDetail>,
    tags: Vec<String>,
    remotes: Vec<git::RemoteInfo>,
    diff_text: String,
    diff_scroll: u16,
    main_view: MainView,
    focus: SidebarFocus,
    staged_state: ListState,
    unstaged_state: ListState,
    branch_state: ListState,
    stash_state: ListState,
    history_state: ListState,
    modal: Modal,
    status_msg: String,
}

impl App {
    fn new(repo: String, data_dir: PathBuf, locale: Locale) -> Result<Self, String> {
        let i18n = I18n::new();
        let ready = i18n.t(locale, "tui.statusReady").to_string();
        let mut app = Self {
            repo: repo.clone(),
            i18n,
            locale,
            ai: AiManager::new(data_dir.clone()),
            accounts: AccountManager::new(data_dir.clone()),
            data_dir,
            busy: None,
            status: git::inspect(&repo)?,
            ahead_behind: None,
            branches: Vec::new(),
            stashes: Vec::new(),
            history: Vec::new(),
            commit_detail: None,
            tags: Vec::new(),
            remotes: Vec::new(),
            diff_text: String::new(),
            diff_scroll: 0,
            main_view: MainView::Changes,
            focus: SidebarFocus::Unstaged,
            staged_state: ListState::default(),
            unstaged_state: ListState::default(),
            branch_state: ListState::default(),
            stash_state: ListState::default(),
            history_state: ListState::default(),
            modal: Modal::None,
            status_msg: ready,
        };
        app.refresh()?;
        Ok(app)
    }

    fn extra_palette_commands(&self) -> Vec<PaletteCommand> {
        Vec::new()
    }

    fn creds(&self) -> impl Fn(&str) -> Option<(String, String)> + '_ {
        crate::commands::cred_resolver(&self.accounts, &self.repo)
    }

    fn ask_confirm(&mut self, title: &str, body: String, danger: bool, on_yes: ConfirmAction) {
        self.modal = Modal::Confirm { title: title.to_string(), body, danger, on_yes };
    }

    fn execute_confirm(&mut self, action: ConfirmAction) {
        self.modal = Modal::None;
        match action {
            ConfirmAction::DiscardFile(p) => match git::discard_changes(&self.repo, &p) {
                Ok(_) => { self.status_msg = format!("Discarded {p}"); let _ = self.refresh(); }
                Err(e) => self.modal = Modal::Message(e),
            },
            ConfirmAction::DiscardAll => match git::discard_all_changes(&self.repo) {
                Ok(_) => { self.status_msg = "Discarded all changes".into(); let _ = self.refresh(); }
                Err(e) => self.modal = Modal::Message(e),
            },
            ConfirmAction::DiscardSelected(paths) => {
                for p in &paths { let _ = git::discard_changes(&self.repo, p); }
                self.status_msg = format!("Discarded {} file(s)", paths.len());
                let _ = self.refresh();
            }
            ConfirmAction::StashPopLatest => match git::stash_pop(&self.repo) {
                Ok(_) => { self.status_msg = "Popped latest stash".into(); let _ = self.refresh(); }
                Err(e) => self.modal = Modal::Message(e),
            },
            ConfirmAction::StashPop(r) => match git::stash_apply(&self.repo, Some(&r)) {
                Ok(_) => { self.status_msg = format!("Applied {r}"); let _ = self.refresh(); }
                Err(e) => self.modal = Modal::Message(e),
            },
            ConfirmAction::StashDrop(r) => match git::stash_drop(&self.repo, Some(&r)) {
                Ok(_) => { self.status_msg = format!("Dropped {r}"); let _ = self.refresh(); }
                Err(e) => self.modal = Modal::Message(e),
            },
            ConfirmAction::UndoCommit => match git::undo_last_commit(&self.repo) {
                Ok(_) => { self.status_msg = "Last commit undone".into(); let _ = self.refresh(); }
                Err(e) => self.modal = Modal::Message(e),
            },
            ConfirmAction::ForcePush => {
                self.busy = Some("Force pushing…".into());
                let r = git::force_push_with(&self.repo, None, None, self.creds());
                self.busy = None;
                match r {
                    Ok(o) => { self.status_msg = o.lines().last().unwrap_or("Force pushed").to_string(); let _ = self.refresh(); }
                    Err(e) => self.modal = Modal::Message(e),
                }
            }
            ConfirmAction::DeleteBranch(name, force) => match git::delete_branch(&self.repo, &name, force) {
                Ok(_) => { self.status_msg = format!("Deleted branch {name}"); let _ = self.refresh(); }
                Err(e) => self.modal = Modal::Message(e),
            },
            ConfirmAction::DeleteRemoteBranch(b) => match git::delete_remote_branch(&self.repo, None, &b, self.creds()) {
                Ok(_) => { self.status_msg = format!("Deleted remote {b}"); let _ = self.refresh(); }
                Err(e) => self.modal = Modal::Message(e),
            },
            ConfirmAction::ResetHard(sha) => match git::reset_to_commit(&self.repo, &sha, true) {
                Ok(_) => { self.status_msg = format!("Reset hard to {sha}"); let _ = self.refresh(); }
                Err(e) => self.modal = Modal::Message(e),
            },
            ConfirmAction::ClearIndexLock => match git::clear_index_lock(&self.repo) {
                Ok(_) => { self.status_msg = "Index lock cleared".into(); let _ = self.refresh(); }
                Err(e) => self.modal = Modal::Message(e),
            },
            ConfirmAction::DiscardLines(path, idx, patch) => match git::discard_lines(&self.repo, &patch, &idx) {
                Ok(_) => { self.status_msg = format!("Discarded lines in {path}"); let _ = self.refresh(); }
                Err(e) => self.modal = Modal::Message(e),
            },
            ConfirmAction::DiscardHunk(patch) => match git::discard_hunk(&self.repo, &patch) {
                Ok(_) => { self.status_msg = "Discarded hunk".into(); let _ = self.refresh(); }
                Err(e) => self.modal = Modal::Message(e),
            },
        }
    }

    fn staged_files(&self) -> Vec<&FileEntry> {
        self.status.files.iter().filter(|f| f.staged).collect()
    }

    fn unstaged_files(&self) -> Vec<&FileEntry> {
        self.status.files.iter().filter(|f| !f.staged).collect()
    }

    fn refresh(&mut self) -> Result<(), String> {
        self.status = git::inspect(&self.repo)?;
        self.ahead_behind = git::get_ahead_behind(&self.repo, &self.status.branch).ok();
        self.branches = git::list_branches(&self.repo)?;
        self.stashes = git::list_stashes(&self.repo).unwrap_or_default();
        self.history = git::get_history(&self.repo, 50)?;
        self.tags = git::list_tags(&self.repo).unwrap_or_default();
        self.remotes = git::list_remotes(&self.repo).unwrap_or_default();

        if !self.staged_files().is_empty() && self.staged_state.selected().is_none() {
            self.staged_state.select(Some(0));
        }
        if !self.unstaged_files().is_empty() && self.unstaged_state.selected().is_none() {
            self.unstaged_state.select(Some(0));
        }
        if !self.branches.is_empty() && self.branch_state.selected().is_none() {
            self.branch_state.select(Some(0));
        }
        if !self.history.is_empty() && self.history_state.selected().is_none() {
            self.history_state.select(Some(0));
        }
        self.update_diff();
        self.update_commit_detail();
        Ok(())
    }

    fn update_diff(&mut self) {
        self.diff_scroll = 0;
        let file = match self.focus {
            SidebarFocus::Staged => self
                .staged_state
                .selected()
                .and_then(|i| self.staged_files().get(i).copied()),
            SidebarFocus::Unstaged => self
                .unstaged_state
                .selected()
                .and_then(|i| self.unstaged_files().get(i).copied()),
            _ => None,
        };
        if let Some(f) = file {
            self.diff_text = git::get_file_diff(&self.repo, &f.path, f.staged, false)
                .unwrap_or_else(|e| format!("Error loading diff: {e}"));
        } else {
            self.diff_text = "Select a staged or unstaged file to view diff.".to_string();
        }
    }

    fn update_commit_detail(&mut self) {
        if let Some(idx) = self.history_state.selected() {
            if let Some(c) = self.history.get(idx) {
                self.commit_detail = git::get_commit_detail(&self.repo, &c.sha).ok();
                return;
            }
        }
        self.commit_detail = None;
    }

    fn toggle_stage(&mut self) {
        let target = match self.focus {
            SidebarFocus::Staged => self
                .staged_state
                .selected()
                .and_then(|i| self.staged_files().get(i).map(|f| (f.path.clone(), true))),
            SidebarFocus::Unstaged => self
                .unstaged_state
                .selected()
                .and_then(|i| self.unstaged_files().get(i).map(|f| (f.path.clone(), false))),
            _ => None,
        };
        if let Some((path, is_staged)) = target {
            let res = if is_staged {
                git::unstage_file(&self.repo, &path)
            } else {
                git::stage_file(&self.repo, &path)
            };
            match res {
                Ok(_) => {
                    let _ = self.refresh();
                }
                Err(e) => self.modal = Modal::Message(e),
            }
        }
    }

    fn switch_selected_branch(&mut self) {
        if let Some(idx) = self.branch_state.selected() {
            if let Some(b) = self.branches.get(idx).cloned() {
                match git::switch_branch(&self.repo, &b.name, None) {
                    Ok(_) => {
                        self.status_msg = format!("Switched to {}", b.name);
                        let _ = self.refresh();
                    }
                    Err(e) => self.modal = Modal::Message(e),
                }
            }
        }
    }

    fn execute_palette_action(&mut self, id: &str) {
        self.modal = Modal::None;
        match id {
            "stage_all" => {
                let _ = git::stage_all(&self.repo);
                let _ = self.refresh();
                self.status_msg = "Staged all changes".into();
            }
            "unstage_all" => {
                let _ = git::unstage_all(&self.repo);
                let _ = self.refresh();
                self.status_msg = "Unstaged all changes".into();
            }
            "commit" => {
                self.modal = Modal::CommitInput { input: TextInput::new(), amend: false };
            }
            "ai_commit" => {
                self.busy = Some("AI commit message…".into());
                let diff = git::get_file_diff(&self.repo, ".", true, false).unwrap_or_default();
                let r = self.ai.run_task("commit_message", &diff, None, None);
                self.busy = None;
                match r {
                    Ok(res) => self.modal = Modal::CommitInput { input: TextInput::from_str(&res.content), amend: false },
                    Err(e) => self.modal = Modal::Message(e),
                }
            }
            "undo_commit" => {
                let head = self.history.first().map(|c| format!("{} {}", c.short_sha, c.summary)).unwrap_or_default();
                self.ask_confirm("Undo Last Commit", format!("Undo (soft reset) last commit?\n\n{head}\n\nChanges stay staged."), false, ConfirmAction::UndoCommit);
            }
            "push" => {
                self.busy = Some("Pushing…".into());
                let r = git::push_with(&self.repo, None, None, self.creds());
                self.busy = None;
                match r {
                    Ok(out) => { self.status_msg = out.lines().last().unwrap_or("Pushed").to_string(); let _ = self.refresh(); }
                    Err(e) => self.modal = Modal::Message(e),
                }
            }
            "pull" => {
                self.busy = Some("Pulling…".into());
                let r = git::pull_with(&self.repo, None, None, None, self.creds());
                self.busy = None;
                match r {
                    Ok(out) => { self.status_msg = out.lines().last().unwrap_or("Pulled").to_string(); let _ = self.refresh(); }
                    Err(e) => self.modal = Modal::Message(e),
                }
            }
            "fetch" => {
                self.busy = Some("Fetching…".into());
                let r = git::fetch_with(&self.repo, None, self.creds());
                self.busy = None;
                match r {
                    Ok(out) => { self.status_msg = out.lines().last().unwrap_or("Fetched").to_string(); let _ = self.refresh(); }
                    Err(e) => self.modal = Modal::Message(e),
                }
            }
            "branch_create" => self.modal = Modal::BranchCreate(TextInput::new()),
            "stash_save" => self.modal = Modal::StashInput(TextInput::new()),
            "stash_pop" => {
                match self.stashes.first() {
                    Some(latest) => {
                        let body = format!("Pop latest stash?\n\n{latest}");
                        self.ask_confirm("Pop Stash", body, true, ConfirmAction::StashPopLatest);
                    }
                    None => self.status_msg = "No stash to pop".into(),
                }
            }
            "view_changes" => self.main_view = MainView::Changes,
            "view_history" => self.main_view = MainView::History,
            "view_github" => self.main_view = MainView::GitHub,
            "view_workspace" => self.main_view = MainView::Workspace,
            "refresh" => {
                let _ = self.refresh();
                self.status_msg = "Refreshed".into();
            }
            _ => {}
        }
    }
}

pub fn run(repo: &str, data_dir: &PathBuf, locale: Locale) -> Result<(), String> {
    let mut app = App::new(repo.to_string(), data_dir.clone(), locale)?;

    std::panic::set_hook(Box::new(|info| {
        let _ = disable_raw_mode();
        let mut so = io::stdout();
        let _ = execute!(so, LeaveAlternateScreen, DisableMouseCapture, ShowCursor);
        eprintln!("forge: panic: {info}");
    }));
    enable_raw_mode().map_err(|e| e.to_string())?;
    let mut stdout = io::stdout();
    execute!(stdout, EnterAlternateScreen, EnableMouseCapture).map_err(|e| e.to_string())?;
    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend).map_err(|e| e.to_string())?;

    let res = run_loop(&mut terminal, &mut app);

    disable_raw_mode().ok();
    execute!(terminal.backend_mut(), LeaveAlternateScreen, DisableMouseCapture).ok();
    terminal.show_cursor().ok();

    res.map_err(|e| e.to_string())
}

fn run_loop(
    terminal: &mut Terminal<CrosstermBackend<io::Stdout>>,
    app: &mut App,
) -> io::Result<()> {
    loop {
        terminal.draw(|f| ui(f, app))?;
        match event::read()? {
            Event::Mouse(m) => handle_mouse(app, m),
            Event::Key(key) => {
                if key.kind != KeyEventKind::Press {
                    continue;
                }
                match resolve_action(&key, &app.modal) {
                    Action::Quit => return Ok(()),
                    Action::Ignore => continue,
                    Action::OpenPalette => {
                        app.modal = Modal::CommandPalette { input: TextInput::new(), selected: 0 };
                        continue;
                    }
                    Action::OpenHelp => { app.modal = Modal::Help { scroll: 0 }; continue; }
                    Action::Refresh => { app.do_refresh_checked(); continue; }
                    Action::FetchRemote => { app.execute_palette_action("fetch"); continue; }
                    Action::PushRemote => { app.execute_palette_action("push"); continue; }
                    Action::PullRemote => { app.execute_palette_action("pull"); continue; }
                    Action::OpenRepoPicker => { app.open_repo_picker(); continue; }
                    Action::OpenSettings => { app.open_settings(); continue; }
                    Action::ToggleTerminal => { app.toggle_terminal(); continue; }
                    Action::ModalKey | Action::PassThrough => {}
                }
                if handle_key(app, &key) {
                    return Ok(());
                }
            }
            _ => continue,
        }
    }
}

fn handle_mouse(app: &mut App, m: MouseEvent) {
    if !app.modal.is_none() {
        return;
    }
    match m.kind {
        MouseEventKind::ScrollDown => {
            if app.main_view == MainView::History { move_selection(app, 1); }
            else { app.diff_scroll = app.diff_scroll.saturating_add(3); }
        }
        MouseEventKind::ScrollUp => {
            if app.main_view == MainView::History { move_selection(app, -1); }
            else { app.diff_scroll = app.diff_scroll.saturating_sub(3); }
        }
        MouseEventKind::Down(MouseButton::Left) => {
            if m.column < 40 {
                app.focus = match m.row {
                    0..=8 => SidebarFocus::Staged,
                    9..=20 => SidebarFocus::Unstaged,
                    21..=28 => SidebarFocus::Branches,
                    _ => SidebarFocus::Stashes,
                };
                if matches!(app.focus, SidebarFocus::Staged | SidebarFocus::Unstaged) {
                    app.update_diff();
                }
            }
        }
        _ => {}
    }
}

/// Returns true when app should quit (plain `q` with no modal).
fn handle_key(app: &mut App, key: &KeyEvent) -> bool {
    if !app.modal.is_none() {
        handle_modal_key(app, key);
        return false;
    }
    if key.code == KeyCode::Char('q') {
        return true;
    }
    handle_main_key(app, key);
    false
}

fn handle_modal_key(app: &mut App, key: &KeyEvent) {
    let cmds = palette_commands(app);
    match &mut app.modal {
        Modal::None => {}
        Modal::Message(_) => {
            if matches!(key.code, KeyCode::Esc | KeyCode::Enter | KeyCode::Char('q')) {
                app.modal = Modal::None;
            }
        }
        Modal::Help { scroll } => match key.code {
            KeyCode::Esc | KeyCode::Char('q') | KeyCode::Char('?') => app.modal = Modal::None,
            KeyCode::Down | KeyCode::Char('j') => *scroll = scroll.saturating_add(1),
            KeyCode::Up | KeyCode::Char('k') => *scroll = scroll.saturating_sub(1),
            KeyCode::PageDown | KeyCode::Char('J') => *scroll = scroll.saturating_add(10),
            KeyCode::PageUp | KeyCode::Char('K') => *scroll = scroll.saturating_sub(10),
            _ => {}
        },
        Modal::Confirm { .. } => match key.code {
            KeyCode::Enter | KeyCode::Char('y') | KeyCode::Char('Y') => {
                let Modal::Confirm { on_yes, .. } = &app.modal else { return };
                let action = on_yes.clone();
                app.execute_confirm(action);
            }
            KeyCode::Esc | KeyCode::Char('n') | KeyCode::Char('N') | KeyCode::Char('q') => app.modal = Modal::None,
            _ => {}
        },
        Modal::CommandPalette { input, selected } => {
            let filtered = palette_filtered(&cmds, &input.text());
            match key.code {
                KeyCode::Esc => app.modal = Modal::None,
                KeyCode::Down => {
                    if !filtered.is_empty() { *selected = (*selected + 1) % filtered.len(); }
                }
                KeyCode::Up => {
                    if !filtered.is_empty() { *selected = (*selected + filtered.len() - 1) % filtered.len(); }
                }
                KeyCode::Enter => {
                    if let Some(c) = filtered.get(*selected) {
                        let id = c.id.to_string();
                        app.execute_palette_action(&id);
                    }
                }
                _ => {
                    if input.handle(key) {
                        *selected = 0;
                    }
                }
            }
        }
        Modal::CommitInput { input, amend } => {
            let commit_keys = key.code == KeyCode::Enter
                || (key.modifiers.contains(KeyModifiers::CONTROL) && key.code == KeyCode::Char('s'));
            match key.code {
                KeyCode::Esc => app.modal = Modal::None,
                KeyCode::Tab => *amend = !*amend,
                _ if commit_keys => {
                    let m = input.text();
                    let is_amend = *amend;
                    app.try_commit(m, is_amend);
                }
                _ => { input.handle(key); }
            }
        }
        Modal::BranchCreate(input) => match key.code {
            KeyCode::Esc => app.modal = Modal::None,
            KeyCode::Enter => {
                let name = input.text();
                app.modal = Modal::None;
                match git::create_branch(&app.repo, &name) {
                    Ok(_) => { app.status_msg = format!("Created branch {name}"); let _ = app.refresh(); }
                    Err(e) => app.modal = Modal::Message(e),
                }
            }
            _ => { input.handle(key); }
        },
        Modal::StashInput(input) => match key.code {
            KeyCode::Esc => app.modal = Modal::None,
            KeyCode::Enter => {
                let raw = input.text();
                let msg = if raw.trim().is_empty() { None } else { Some(raw.trim().to_string()) };
                app.modal = Modal::None;
                match git::stash_save(&app.repo, msg.as_deref()) {
                    Ok(_) => { app.status_msg = "Stash saved".into(); let _ = app.refresh(); }
                    Err(e) => app.modal = Modal::Message(e),
                }
            }
            _ => { input.handle(key); }
        },
    }
}

fn handle_main_key(app: &mut App, key: &KeyEvent) {
    match key.code {
        KeyCode::Char('1') => app.main_view = MainView::Changes,
        KeyCode::Char('2') => app.main_view = MainView::History,
        KeyCode::Char('3') => app.main_view = MainView::GitHub,
        KeyCode::Char('4') => app.main_view = MainView::Workspace,
        KeyCode::Tab => {
            app.focus = match app.focus {
                SidebarFocus::Staged => SidebarFocus::Unstaged,
                SidebarFocus::Unstaged => SidebarFocus::Branches,
                SidebarFocus::Branches => SidebarFocus::Stashes,
                SidebarFocus::Stashes => SidebarFocus::Staged,
            };
            app.update_diff();
        }
        KeyCode::Char('r') => app.do_refresh_checked(),
        KeyCode::Down | KeyCode::Char('j') => move_selection(app, 1),
        KeyCode::Up | KeyCode::Char('k') => move_selection(app, -1),
        KeyCode::PageDown | KeyCode::Char('J') => app.diff_scroll = app.diff_scroll.saturating_add(5),
        KeyCode::PageUp | KeyCode::Char('K') => app.diff_scroll = app.diff_scroll.saturating_sub(5),
        KeyCode::Char(' ') => app.toggle_stage(),
        KeyCode::Char('S') => app.execute_palette_action("stage_all"),
        KeyCode::Char('U') => app.execute_palette_action("unstage_all"),
        KeyCode::Enter => {
            if app.focus == SidebarFocus::Branches {
                app.switch_selected_branch();
            } else if app.main_view == MainView::Changes {
                app.open_file_menu();
            }
        }
        KeyCode::Char('c') => app.execute_palette_action("commit"),
        KeyCode::Char('a') => app.execute_palette_action("ai_commit"),
        KeyCode::Char('u') => app.execute_palette_action("undo_commit"),
        KeyCode::Char('p') => app.execute_palette_action("push"),
        KeyCode::Char('P') => app.execute_palette_action("pull"),
        KeyCode::Char('f') => app.execute_palette_action("fetch"),
        KeyCode::Char('b') => app.execute_palette_action("branch_create"),
        KeyCode::Char('z') => app.execute_palette_action("stash_save"),
        KeyCode::Char('Z') => app.execute_palette_action("stash_pop"),
        _ => {}
    }
}

impl App {
    fn do_refresh_checked(&mut self) {
        match self.refresh() {
            Ok(_) => self.status_msg = "Refreshed".into(),
            Err(e) => self.modal = Modal::Message(e),
        }
    }
    fn try_commit(&mut self, m: String, amend: bool) {
        if m.trim().is_empty() {
            self.status_msg = "Commit message kosong — isi pesan dulu (Esc batal).".into();
            return;
        }
        self.modal = Modal::None;
        self.busy = Some("Committing…".into());
        let r = git::commit(&self.repo, &m, None, amend);
        self.busy = None;
        match r {
            Ok(_) => { self.status_msg = "Committed!".into(); let _ = self.refresh(); }
            Err(e) => self.modal = Modal::Message(e),
        }
    }
    fn open_repo_picker(&mut self) { self.open_large_list("repo_picker"); }
    fn open_settings(&mut self) { self.open_large_list("settings"); }
    fn toggle_terminal(&mut self) { self.open_large_list("terminal"); }
    fn open_file_menu(&mut self) { self.open_large_list("file_menu"); }
    fn open_large_list(&mut self, _kind: &str) {
        // Replaced by concrete modals in S2/S3/S8 steps.
        self.status_msg = "Opening…".into();
    }
}

fn move_selection(app: &mut App, delta: isize) {
    if app.main_view == MainView::History {
        let len = app.history.len();
        if len > 0 {
            let cur = app.history_state.selected().unwrap_or(0) as isize;
            let next = (cur + delta).clamp(0, len as isize - 1) as usize;
            app.history_state.select(Some(next));
            app.update_commit_detail();
        }
        return;
    }

    let staged_len = app.staged_files().len();
    let unstaged_len = app.unstaged_files().len();
    let branches_len = app.branches.len();
    let stashes_len = app.stashes.len();
    let (state, len) = match app.focus {
        SidebarFocus::Staged => (&mut app.staged_state, staged_len),
        SidebarFocus::Unstaged => (&mut app.unstaged_state, unstaged_len),
        SidebarFocus::Branches => (&mut app.branch_state, branches_len),
        SidebarFocus::Stashes => (&mut app.stash_state, stashes_len),
    };
    if len == 0 {
        return;
    }
    let cur = state.selected().unwrap_or(0) as isize;
    let next = (cur + delta).clamp(0, len as isize - 1) as usize;
    state.select(Some(next));
    if matches!(app.focus, SidebarFocus::Staged | SidebarFocus::Unstaged) {
        app.update_diff();
    }
}

fn ui(f: &mut ratatui::Frame, app: &mut App) {
    let root = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(2),
            Constraint::Min(1),
            Constraint::Length(1),
        ])
        .split(f.area());

    render_header(f, app, root[0]);

    let body = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(32), Constraint::Percentage(68)])
        .split(root[1]);

    render_sidebar(f, app, body[0]);
    render_main_canvas(f, app, body[1]);

    let busy = app.busy.as_ref().map(|b| format!("⏳ {b} | ")).unwrap_or_default();
    let bar = Paragraph::new(format!(
        "{busy} {} | ? Help  Ctrl+K Palette  F5 Refresh  q Quit",
        app.status_msg
    ))
    .style(Style::default().bg(theme::BG_PANEL).fg(theme::TEXT_SECONDARY));
    f.render_widget(bar, root[2]);

    render_modal(f, app);
}

fn render_header(f: &mut ratatui::Frame, app: &App, area: Rect) {
    let mut badges = Vec::new();
    if let Some(ab) = &app.ahead_behind {
        if ab.ahead > 0 {
            badges.push(format!("↑{}", ab.ahead));
        }
        if ab.behind > 0 {
            badges.push(format!("↓{}", ab.behind));
        }
    }
    if app.status.has_conflicts {
        badges.push("CONFLICT".to_string());
    }
    let tabs = match app.main_view {
        MainView::Changes => "[1:Changes]  2:History  3:GitHub  4:Workspace",
        MainView::History => " 1:Changes [2:History] 3:GitHub  4:Workspace",
        MainView::GitHub => " 1:Changes  2:History [3:GitHub] 4:Workspace",
        MainView::Workspace => " 1:Changes  2:History  3:GitHub [4:Workspace]",
    };
    let header = Paragraph::new(vec![
        Line::from(vec![
            Span::styled(
                format!(" FORGE "),
                Style::default()
                    .bg(theme::ACCENT_BLUE)
                    .fg(theme::BG_CANVAS)
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled(
                format!(" {} ", app.status.branch),
                Style::default()
                    .fg(theme::TEXT_ACCENT)
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled(
                badges.join(" "),
                Style::default().fg(theme::WARN_YELLOW),
            ),
        ]),
        Line::from(Span::styled(
            format!(" {tabs}   |   Ctrl+P / : Command Palette"),
            Style::default().fg(theme::TEXT_MUTED),
        )),
    ])
    .style(Style::default().bg(theme::BG_SIDEBAR).fg(theme::TEXT_PRIMARY));
    f.render_widget(header, area);
}

fn render_sidebar(f: &mut ratatui::Frame, app: &mut App, area: Rect) {
    let rows = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Percentage(28),
            Constraint::Percentage(32),
            Constraint::Percentage(25),
            Constraint::Percentage(15),
        ])
        .split(area);

    let staged_count = app.staged_files().len();
    let staged_items: Vec<ListItem> = app
        .staged_files()
        .into_iter()
        .map(|f| {
            ListItem::new(Line::from(vec![
                Span::styled(
                    format!(" {:2} ", f.status_code),
                    Style::default().fg(theme::DIFF_ADD_FG),
                ),
                Span::styled(f.path.clone(), Style::default().fg(theme::TEXT_PRIMARY)),
            ]))
        })
        .collect();
    let staged_list = List::new(staged_items)
        .block(
            Block::default()
                .title(format!(" Staged ({staged_count}) "))
                .borders(Borders::ALL)
                .border_style(theme::border_style(app.focus == SidebarFocus::Staged))
                .style(Style::default().bg(theme::BG_SIDEBAR)),
        )
        .highlight_style(theme::highlight_style());
    f.render_stateful_widget(staged_list, rows[0], &mut app.staged_state);

    let unstaged_count = app.unstaged_files().len();
    let unstaged_items: Vec<ListItem> = app
        .unstaged_files()
        .into_iter()
        .map(|f| {
            let color = if f.is_conflict {
                theme::DANGER_RED
            } else {
                theme::WARN_YELLOW
            };
            ListItem::new(Line::from(vec![
                Span::styled(format!(" {:2} ", f.status_code), Style::default().fg(color)),
                Span::styled(f.path.clone(), Style::default().fg(theme::TEXT_PRIMARY)),
            ]))
        })
        .collect();
    let unstaged_list = List::new(unstaged_items)
        .block(
            Block::default()
                .title(format!(" Unstaged ({unstaged_count}) "))
                .borders(Borders::ALL)
                .border_style(theme::border_style(app.focus == SidebarFocus::Unstaged))
                .style(Style::default().bg(theme::BG_SIDEBAR)),
        )
        .highlight_style(theme::highlight_style());
    f.render_stateful_widget(unstaged_list, rows[1], &mut app.unstaged_state);

    let branch_items: Vec<ListItem> = app
        .branches
        .iter()
        .map(|b| {
            let prefix = if b.is_current { "* " } else { "  " };
            let style = if b.is_current {
                Style::default().fg(theme::DIFF_ADD_FG).add_modifier(Modifier::BOLD)
            } else {
                Style::default().fg(theme::TEXT_PRIMARY)
            };
            ListItem::new(Span::styled(format!("{prefix}{}", b.name), style))
        })
        .collect();
    let branches_list = List::new(branch_items)
        .block(
            Block::default()
                .title(format!(" Branches ({}) ", app.branches.len()))
                .borders(Borders::ALL)
                .border_style(theme::border_style(app.focus == SidebarFocus::Branches))
                .style(Style::default().bg(theme::BG_SIDEBAR)),
        )
        .highlight_style(theme::highlight_style());
    f.render_stateful_widget(branches_list, rows[2], &mut app.branch_state);

    let stash_items: Vec<ListItem> = app
        .stashes
        .iter()
        .map(|s| ListItem::new(Span::styled(s.as_str(), Style::default().fg(theme::TEXT_SECONDARY))))
        .collect();
    let stash_list = List::new(stash_items)
        .block(
            Block::default()
                .title(format!(" Stashes ({}) ", app.stashes.len()))
                .borders(Borders::ALL)
                .border_style(theme::border_style(app.focus == SidebarFocus::Stashes))
                .style(Style::default().bg(theme::BG_SIDEBAR)),
        )
        .highlight_style(theme::highlight_style());
    f.render_stateful_widget(stash_list, rows[3], &mut app.stash_state);
}

fn render_main_canvas(f: &mut ratatui::Frame, app: &mut App, area: Rect) {
    match app.main_view {
        MainView::Changes => {
            let lines: Vec<Line> = app
                .diff_text
                .lines()
                .map(|l| {
                    if l.starts_with('+') && !l.starts_with("+++") {
                        Line::from(Span::styled(
                            l,
                            Style::default().fg(theme::DIFF_ADD_FG).bg(theme::DIFF_ADD_BG),
                        ))
                    } else if l.starts_with('-') && !l.starts_with("---") {
                        Line::from(Span::styled(
                            l,
                            Style::default().fg(theme::DIFF_DEL_FG).bg(theme::DIFF_DEL_BG),
                        ))
                    } else if l.starts_with("@@") {
                        Line::from(Span::styled(l, Style::default().fg(theme::DIFF_META_FG)))
                    } else {
                        Line::from(Span::styled(l, Style::default().fg(theme::TEXT_PRIMARY)))
                    }
                })
                .collect();

            let diff_para = Paragraph::new(lines)
                .block(
                    Block::default()
                        .title(" Diff Viewer (J/K or PgUp/PgDn to scroll) ")
                        .borders(Borders::ALL)
                        .border_style(theme::border_style(true))
                        .style(Style::default().bg(theme::BG_CANVAS)),
                )
                .scroll((app.diff_scroll, 0));
            f.render_widget(diff_para, area);
        }
        MainView::History => {
            let cols = Layout::default()
                .direction(Direction::Vertical)
                .constraints([Constraint::Percentage(55), Constraint::Percentage(45)])
                .split(area);
            let items: Vec<ListItem> = app
                .history
                .iter()
                .map(|c| {
                    ListItem::new(Line::from(vec![
                        Span::styled(
                            format!("{} ", c.short_sha),
                            Style::default().fg(theme::TEXT_ACCENT),
                        ),
                        Span::styled(&c.summary, Style::default().fg(theme::TEXT_PRIMARY)),
                        Span::styled(
                            format!("  ({})", c.author),
                            Style::default().fg(theme::TEXT_MUTED),
                        ),
                    ]))
                })
                .collect();
            let list = List::new(items)
                .block(
                    Block::default()
                        .title(" Commit History (j/k to select) ")
                        .borders(Borders::ALL)
                        .border_style(theme::border_style(true))
                        .style(Style::default().bg(theme::BG_CANVAS)),
                )
                .highlight_style(theme::highlight_style());
            f.render_stateful_widget(list, cols[0], &mut app.history_state);

            let detail_text = if let Some(d) = &app.commit_detail {
                let files = d
                    .files
                    .iter()
                    .map(|f| format!("  {} {}", f.status_code, f.path))
                    .collect::<Vec<_>>()
                    .join("\n");
                format!(
                    "Commit: {} ({})\nAuthor: {} <{}>\nDate:   {}\n\nFiles:\n{}",
                    d.sha, d.short_sha, d.author, d.author_email, d.date, files
                )
            } else {
                "Select a commit to view details.".to_string()
            };
            let detail = Paragraph::new(detail_text)
                .block(
                    Block::default()
                        .title(" Commit Detail ")
                        .borders(Borders::ALL)
                        .border_style(theme::border_style(false))
                        .style(Style::default().bg(theme::BG_PANEL)),
                )
                .wrap(Wrap { trim: false });
            f.render_widget(detail, cols[1]);
        }
        MainView::GitHub => {
            let text = "GitHub / GitLab / Bitbucket Integration\n\nUse `forge account login-github` in CLI to authenticate.\nRemotes configured:\n"
                .to_string()
                + &app
                    .remotes
                    .iter()
                    .map(|r| format!("  - {} -> {}", r.name, r.url))
                    .collect::<Vec<_>>()
                    .join("\n");
            let p = Paragraph::new(text)
                .block(
                    Block::default()
                        .title(" GitHub & Remotes ")
                        .borders(Borders::ALL)
                        .border_style(theme::border_style(true))
                        .style(Style::default().bg(theme::BG_CANVAS)),
                )
                .wrap(Wrap { trim: false });
            f.render_widget(p, area);
        }
        MainView::Workspace => {
            let tags_str = if app.tags.is_empty() {
                "  (none)".to_string()
            } else {
                app.tags.iter().map(|t| format!("  - {t}")).collect::<Vec<_>>().join("\n")
            };
            let remotes_str = if app.remotes.is_empty() {
                "  (none)".to_string()
            } else {
                app.remotes
                    .iter()
                    .map(|r| format!("  - {} ({})", r.name, r.url))
                    .collect::<Vec<_>>()
                    .join("\n")
            };
            let text = format!("Workspace Tools\n\nTags:\n{tags_str}\n\nRemotes:\n{remotes_str}");
            let p = Paragraph::new(text)
                .block(
                    Block::default()
                        .title(" Workspace Tools ")
                        .borders(Borders::ALL)
                        .border_style(theme::border_style(true))
                        .style(Style::default().bg(theme::BG_CANVAS)),
                )
                .wrap(Wrap { trim: false });
            f.render_widget(p, area);
        }
    }
}

fn render_modal(f: &mut ratatui::Frame, app: &App) {
    match &app.modal {
        Modal::None => {}
        Modal::CommandPalette { input, selected } => {
            let area = centered_rect(60, 50, f.area());
            f.render_widget(Clear, area);
            let chunks = Layout::default()
                .direction(Direction::Vertical)
                .constraints([Constraint::Length(3), Constraint::Min(1)])
                .split(area);
            let query = input.text();
            let inp = Paragraph::new(format!("> {query}"))
                .block(
                    Block::default()
                        .title(" Command Palette — Ctrl+K / Esc close ")
                        .borders(Borders::ALL)
                        .border_style(theme::border_style(true))
                        .style(Style::default().bg(theme::BG_PANEL)),
                );
            f.render_widget(inp, chunks[0]);
            f.set_cursor_position((chunks[0].x + 3 + input.cursor_col() as u16, chunks[0].y + 1));
            let cmds = palette_commands(app);
            let filtered = palette_filtered(&cmds, &query);
            let items: Vec<ListItem> = filtered
                .iter()
                .enumerate()
                .map(|(i, c)| {
                    let marker = if c.danger { " ⚠" } else { "" };
                    let style = if i == *selected {
                        theme::highlight_style()
                    } else {
                        Style::default().fg(theme::TEXT_PRIMARY)
                    };
                    ListItem::new(Span::styled(format!("[{}] {} ({}){}", c.category, c.label, c.shortcut, marker), style))
                })
                .collect();
            let mut state = ListState::default();
            if !filtered.is_empty() {
                state.select(Some((*selected).min(filtered.len() - 1)));
            }
            let list = List::new(items)
                .block(
                    Block::default()
                        .borders(Borders::ALL)
                        .border_style(theme::border_style(false))
                        .style(Style::default().bg(theme::BG_PANEL)),
                )
                .highlight_style(theme::highlight_style());
            f.render_stateful_widget(list, chunks[1], &mut state);
        }
        Modal::CommitInput { input, amend } => {
            let area = centered_rect(60, 25, f.area());
            f.render_widget(Clear, area);
            let title = if *amend {
                " Commit [AMEND ON] (Tab:Amend, Ctrl+S/Enter:Commit, Esc:Cancel) "
            } else {
                " Commit Message (Tab:Amend, Ctrl+S/Enter:Commit, Esc:Cancel) — kosong ditolak "
            };
            let text = input.text();
            let p = Paragraph::new(text.as_str())
                .block(
                    Block::default()
                        .title(title)
                        .borders(Borders::ALL)
                        .border_style(theme::border_style(true))
                        .style(Style::default().bg(theme::BG_PANEL)),
                )
                .wrap(Wrap { trim: false });
            f.render_widget(p, area);
            f.set_cursor_position((area.x + 1 + input.cursor_col() as u16, area.y + 1));
        }
        Modal::BranchCreate(input) => {
            let area = centered_rect(50, 18, f.area());
            f.render_widget(Clear, area);
            let text = input.text();
            let p = Paragraph::new(text.as_str()).block(
                Block::default()
                    .title(" New Branch Name (Enter:Create, Esc:Cancel) ")
                    .borders(Borders::ALL)
                    .border_style(theme::border_style(true))
                    .style(Style::default().bg(theme::BG_PANEL)),
            );
            f.render_widget(p, area);
            f.set_cursor_position((area.x + 1 + input.cursor_col() as u16, area.y + 1));
        }
        Modal::StashInput(input) => {
            let area = centered_rect(50, 18, f.area());
            f.render_widget(Clear, area);
            let text = input.text();
            let p = Paragraph::new(text.as_str()).block(
                Block::default()
                    .title(" Stash Message (optional, Enter:Save, Esc:Cancel) ")
                    .borders(Borders::ALL)
                    .border_style(theme::border_style(true))
                    .style(Style::default().bg(theme::BG_PANEL)),
            );
            f.render_widget(p, area);
            f.set_cursor_position((area.x + 1 + input.cursor_col() as u16, area.y + 1));
        }
        Modal::Confirm { title, body, danger, .. } => {
            let area = centered_rect(60, 35, f.area());
            f.render_widget(Clear, area);
            let border = if *danger { Style::default().fg(theme::DANGER_RED) } else { theme::border_style(true) };
            let text = format!("{body}\n\n[Enter/Y] Confirm    [Esc/N] Cancel");
            let p = Paragraph::new(text)
                .block(
                    Block::default()
                        .title(format!(" {title} "))
                        .borders(Borders::ALL)
                        .border_style(border)
                        .style(Style::default().bg(theme::BG_PANEL)),
                )
                .wrap(Wrap { trim: false });
            f.render_widget(p, area);
        }
        Modal::Help { scroll } => {
            let area = centered_rect(70, 70, f.area());
            f.render_widget(Clear, area);
            let p = Paragraph::new(HELP_TEXT)
                .block(
                    Block::default()
                        .title(" Help — j/k scroll, Esc close ")
                        .borders(Borders::ALL)
                        .border_style(theme::border_style(true))
                        .style(Style::default().bg(theme::BG_PANEL)),
                )
                .scroll((*scroll, 0))
                .wrap(Wrap { trim: false });
            f.render_widget(p, area);
        }
        Modal::Message(msg) => {
            let area = centered_rect(60, 25, f.area());
            f.render_widget(Clear, area);
            let p = Paragraph::new(msg.as_str())
                .block(
                    Block::default()
                        .title(" Notice (Esc/Enter to close) ")
                        .borders(Borders::ALL)
                        .border_style(theme::border_style(true))
                        .style(Style::default().bg(theme::BG_PANEL)),
                )
                .wrap(Wrap { trim: false });
            f.render_widget(p, area);
        }
    }
}

fn centered_rect(percent_x: u16, percent_y: u16, r: Rect) -> Rect {
    let popup_layout = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Percentage((100 - percent_y) / 2),
            Constraint::Percentage(percent_y),
            Constraint::Percentage((100 - percent_y) / 2),
        ])
        .split(r);
    Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Percentage((100 - percent_x) / 2),
            Constraint::Percentage(percent_x),
            Constraint::Percentage((100 - percent_x) / 2),
        ])
        .split(popup_layout[1])[1]
}

#[cfg(test)]
mod tests {
    use super::*;
    fn key(code: KeyCode, mods: KeyModifiers) -> KeyEvent {
        KeyEvent::new(code, mods)
    }
    #[test]
    fn ctrl_c_quits_only_without_modal() {
        let k = key(KeyCode::Char('c'), KeyModifiers::CONTROL);
        assert_eq!(resolve_action(&k, &Modal::None), Action::Quit);
        let m = Modal::CommitInput { input: TextInput::new(), amend: false };
        assert_eq!(resolve_action(&k, &m), Action::Ignore);
        let m2 = Modal::Message("x".into());
        assert_eq!(resolve_action(&k, &m2), Action::Ignore);
    }
    #[test]
    fn ctrl_p_in_modal_is_modalkey_not_palette() {
        let k = key(KeyCode::Char('p'), KeyModifiers::CONTROL);
        assert_eq!(resolve_action(&k, &Modal::None), Action::OpenPalette);
        let m = Modal::CommitInput { input: TextInput::new(), amend: false };
        assert_eq!(resolve_action(&k, &m), Action::ModalKey);
    }
    #[test]
    fn ctrl_k_opens_palette_and_ctrl_shift_p_pulls() {
        let k = key(KeyCode::Char('k'), KeyModifiers::CONTROL);
        assert_eq!(resolve_action(&k, &Modal::None), Action::OpenPalette);
        let ps = key(KeyCode::Char('P'), KeyModifiers::CONTROL | KeyModifiers::SHIFT);
        assert_eq!(resolve_action(&ps, &Modal::None), Action::PullRemote);
    }
    #[test]
    fn question_help_only_without_modal() {
        let k = key(KeyCode::Char('?'), KeyModifiers::NONE);
        assert_eq!(resolve_action(&k, &Modal::None), Action::OpenHelp);
        let m = Modal::Message("x".into());
        assert_eq!(resolve_action(&k, &m), Action::ModalKey);
    }
    #[test]
    fn f5_refresh_everywhere_except_input() {
        let k = key(KeyCode::F(5), KeyModifiers::NONE);
        assert_eq!(resolve_action(&k, &Modal::None), Action::Refresh);
        let m = Modal::Message("x".into());
        assert_eq!(resolve_action(&k, &m), Action::Refresh);
    }
    #[test]
    fn fuzzy_subsequence_rules() {
        assert!(fuzzy_match("push", "Push origin"));
        assert!(fuzzy_match("psh", "Push"));
        assert!(!fuzzy_match("xyz", "Push"));
        assert!(fuzzy_match("", "anything"));
    }
}
