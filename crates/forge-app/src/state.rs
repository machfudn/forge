use crate::components::commit_graph::{compute_commit_graph, GraphRowLayout};
use crate::utils::{
    app_data_dir, decode_raster_bytes_pixels, fetch_avatar_bytes_http, load_prefs, save_prefs,
    set_text_edit, AppPrefs,
};
use forge_core::ai::{AiConfigPublic, AiManager, AiProviderKind, AiTestResult, SaveAiConfigInput};
use forge_core::diagnostics::DiagnosticReport;
use forge_core::git::auth::{DetectedSession, DeviceFlowInit, LocalSessionSource};
use forge_core::git::github::{DeviceFlowPollOutcome, IssueInfo, PullRequestInfo, PublishRepoParams};
use forge_core::git::history::BlameLine;
use forge_core::git::providers::HostingProvider;
use forge_core::git::time_machine::ReflogEntry;
use forge_core::git::{
    AccountHealth, AccountManager, AccountOverview, AccountProfile, AheadBehind, BranchInfo,
    BranchSwitchPreview, CommitDetail, CommitInfo, CompareSummary, ConflictFileData,
    InteractiveRebasePlan, RemoteInfo, RepoConfig, RepoQuickSummary, RepoStatus, SubmoduleInfo,
    UnpushedTagInfo, WorktreeInfo,
};
use forge_core::system::AvailableEditor;
use forge_core::terminal::{
    resolve_shell_profiles, ShellIconKind, ShellProfile,
    TerminalEvent, TerminalManager, TerminalSettings,
};
use forge_core::updater::{AppUpdateInfo, TargetPackageMode, UpdateApplyResult, UpdateChannel};
use forge_i18n::{I18n, Locale};
use forge_theme::{ForgeTokens, Skin, ThemeMode};
use std::collections::{HashMap, HashSet};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Arc;

const APP_LOG_MAX_BYTES: u64 = 512 * 1024;
const APP_LOG_MAX_ENTRIES: usize = 100;

pub fn app_log_file_path() -> PathBuf {
    app_data_dir().join("logs").join("forge-app.log")
}

pub(crate) fn append_app_log_to_path(path: &Path, level: &str, message: &str) {
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    if let Ok(meta) = std::fs::metadata(path) {
        if meta.len() > APP_LOG_MAX_BYTES {
            if let Ok(existing) = std::fs::read_to_string(path) {
                let lines: Vec<&str> = existing.lines().collect();
                let keep = lines.len().saturating_sub(lines.len() / 2);
                let trimmed = lines[lines.len() - keep..].join("\n");
                let _ = std::fs::write(path, format!("{trimmed}\n"));
            }
        }
    }
    let ts = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let sanitized = message.replace('\r', " ").replace('\n', " | ");
    if let Ok(mut file) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
    {
        let _ = writeln!(file, "[{ts}][{level}] {sanitized}");
    }
}

pub fn append_app_log(level: &str, message: &str) {
    append_app_log_to_path(&app_log_file_path(), level, message);
}

pub(crate) fn read_recent_app_logs_from_path(path: &Path, limit: usize) -> Vec<String> {
    let Ok(content) = std::fs::read_to_string(path) else {
        return Vec::new();
    };
    content
        .lines()
        .rev()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .take(limit)
        .map(ToOwned::to_owned)
        .collect()
}

pub fn read_recent_app_logs(limit: usize) -> Vec<String> {
    read_recent_app_logs_from_path(&app_log_file_path(), limit)
}

pub(crate) fn clear_app_log_file_at(path: &Path) {
    let _ = std::fs::remove_file(path);
}

pub fn clear_app_log_file() {
    clear_app_log_file_at(&app_log_file_path());
}

pub fn install_panic_log_hook() {
    let default_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let thread_name = std::thread::current()
            .name()
            .unwrap_or("unnamed")
            .to_string();
        let location = info
            .location()
            .map(|l| format!("{}:{}:{}", l.file(), l.line(), l.column()))
            .unwrap_or_else(|| "unknown".to_string());
        let payload = if let Some(s) = info.payload().downcast_ref::<&str>() {
            (*s).to_string()
        } else if let Some(s) = info.payload().downcast_ref::<String>() {
            s.clone()
        } else {
            "panic".to_string()
        };
        append_app_log(
            "PANIC",
            &format!("thread={thread_name} at {location}: {payload}"),
        );
        default_hook(info);
    }));
}

pub fn c(v: [f32; 4]) -> rune::Color {
    rune::Color::srgba_u8(
        (v[0].clamp(0.0, 1.0) * 255.0) as u8,
        (v[1].clamp(0.0, 1.0) * 255.0) as u8,
        (v[2].clamp(0.0, 1.0) * 255.0) as u8,
        (v[3].clamp(0.0, 1.0) * 255.0) as u8,
    )
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ActiveView {
    #[default]
    Changes,
    History,
    Diff,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DiffMode {
    #[default]
    Unified,
    SideBySide,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ChangesFilter {
    #[default]
    All,
    Staged,
    Unstaged,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum RowDensity {
    #[default]
    Comfortable,
    Compact,
    Dense,
}

impl RowDensity {
    pub fn padding(self) -> f32 {
        match self {
            Self::Comfortable => 7.0,
            Self::Compact => 4.0,
            Self::Dense => 2.0,
        }
    }

    pub fn row_height(self) -> f32 {
        match self {
            Self::Comfortable => 34.0,
            Self::Compact => 28.0,
            Self::Dense => 24.0,
        }
    }

    pub fn label_key(self) -> &'static str {
        match self {
            Self::Comfortable => "uiText.densityComfortable",
            Self::Compact => "uiText.densityCompact",
            Self::Dense => "uiText.densityDense",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Comfortable => "Comfortable (34px)",
            Self::Compact => "Compact (28px)",
            Self::Dense => "Dense (24px)",
        }
    }

    pub fn as_pref_str(self) -> &'static str {
        match self {
            Self::Comfortable => "comfortable",
            Self::Compact => "compact",
            Self::Dense => "dense",
        }
    }

    pub fn from_pref_str(s: &str) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "compact" => Self::Compact,
            "dense" => Self::Dense,
            _ => Self::Comfortable,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DropdownId {
    RepoPicker,
    SyncMenu,
    ToolsMenu,
    WorkspaceSettings,
    HistoryBranchFilter,
    HistoryTagFilter,
    HistoryColSettings,
    CompareBase,
    CompareTarget,
    PullMessageBranch,
    ConventionalType,
    TerminalShell,
    TerminalLaunch,
    TerminalTabContext,
    TerminalPaneContext,
    CommitAutocomplete,
}

#[derive(Debug, Clone, Copy, Default)]
pub struct AnchorRect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileChange {
    pub path: String,
    pub status: String,
    pub staged: bool,
    pub is_conflict: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiffLine {
    pub kind: DiffLineKind,
    pub old_line: Option<usize>,
    pub new_line: Option<usize>,
    pub content: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiffLineKind {
    Context,
    Added,
    Removed,
    Header,
}

#[derive(Debug, Clone)]
pub struct HistoryRow {
    pub info: CommitInfo,
    pub graph: GraphRowLayout,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CiStatusSummary {
    pub status: String,
    pub conclusion: Option<String>,
    pub html_url: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum ContextTarget {
    #[default]
    None,
    File(String),
    Commit(String),
    Branch(String),
    Stash(String),
    Repo,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ContextMenuItem {
    Action {
        id: String,
        label: String,
        shortcut: Option<String>,
        danger: bool,
        disabled: bool,
    },
    Separator,
}

#[derive(Debug, Clone, Default)]
pub struct ContextMenuState {
    pub open: bool,
    pub target_label: String,
    pub target: ContextTarget,
    pub x: f32,
    pub y: f32,
    pub items: Vec<ContextMenuItem>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModalKind {
    OpenRepo,
    CloneRepo,
    InitRepo,
    PublishRepo,
    Remotes,
    Accounts,
    Diagnostics,
    AppLogs,
    Branch,
    BranchSwitchCarry,
    DivergentBranches,
    PullFirst,
    PullMessage,
    StashPrompt,
    Worktree,
    Compare,
    ConflictEditor,
    BisectWizard,
    SamlAuth,
    SecretProtection,
    ProtectedBranch,
    SshRemoteSwitch,
    LargeFile,
    WorkflowScope,
    WorkspaceTools,
    FileInspect,
    CreateTag,
    RenameTag,
    PushTags,
    SquashCommits,
    InteractiveRebase,
    RewordCommit,
    PullRequests,
    AiAssistant,
    Settings,
    Confirm,
}

impl ModalKind {
    pub const ALL: [Self; 35] = [
        Self::OpenRepo,
        Self::CloneRepo,
        Self::InitRepo,
        Self::PublishRepo,
        Self::Remotes,
        Self::Accounts,
        Self::Diagnostics,
        Self::AppLogs,
        Self::Branch,
        Self::BranchSwitchCarry,
        Self::DivergentBranches,
        Self::PullFirst,
        Self::PullMessage,
        Self::StashPrompt,
        Self::Worktree,
        Self::Compare,
        Self::ConflictEditor,
        Self::BisectWizard,
        Self::SamlAuth,
        Self::SecretProtection,
        Self::ProtectedBranch,
        Self::SshRemoteSwitch,
        Self::LargeFile,
        Self::WorkflowScope,
        Self::WorkspaceTools,
        Self::FileInspect,
        Self::CreateTag,
        Self::RenameTag,
        Self::PushTags,
        Self::SquashCommits,
        Self::InteractiveRebase,
        Self::RewordCommit,
        Self::PullRequests,
        Self::AiAssistant,
        Self::Settings,
    ];

    pub fn title_key(self) -> &'static str {
        match self {
            Self::OpenRepo => "wsModal.titleOpen",
            Self::CloneRepo => "wsModal.titleClone",
            Self::InitRepo => "wsModal.titleInit",
            Self::PublishRepo => "wsModal.titlePublish",
            Self::Remotes => "wsModal.titleRemote",
            Self::Accounts => "wsModal.titleAuthManager",
            Self::Diagnostics => "wsModal.titleDiag",
            Self::AppLogs => "wsModal.titleLogs",
            Self::Branch => "branchModal.title",
            Self::BranchSwitchCarry => "branchSwitch.title",
            Self::DivergentBranches => "divergentModal.title",
            Self::PullFirst => "pullFirstModal.title",
            Self::PullMessage => "pullMessageModal.title",
            Self::StashPrompt => "wsModal.titleStash",
            Self::Worktree => "tools.worktreeTitle",
            Self::Compare => "compareModal.title",
            Self::ConflictEditor => "conflict.title",
            Self::BisectWizard => "bisect.title",
            Self::SamlAuth => "samlModal.title",
            Self::SecretProtection => "secretModal.title",
            Self::ProtectedBranch => "protectedBranchModal.title",
            Self::SshRemoteSwitch => "sshModal.title",
            Self::LargeFile => "largeFileModal.title",
            Self::WorkflowScope => "workflowModal.title",
            Self::WorkspaceTools => "tools.title",
            Self::FileInspect => "inspect.tabBlame",
            Self::CreateTag => "hgModal.titleTag",
            Self::RenameTag => "hgModal.titleRenameTag",
            Self::PushTags => "hgModal.titlePushTags",
            Self::SquashCommits => "hgModal.titleSquash",
            Self::InteractiveRebase => "interactiveRebase.title",
            Self::RewordCommit => "rewordModal.title",
            Self::PullRequests => "hgModal.titlePrFallback",
            Self::AiAssistant => "ai.assistantTitle",
            Self::Settings => "wsModal.titleSettings",
            Self::Confirm => "common.confirmContinue",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ImageDiffMode {
    #[default]
    TwoUp,
    Swipe,
    Onion,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum BranchModalTab {
    #[default]
    All,
    Local,
    Remote,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SettingsTab {
    #[default]
    Git,
    Appearance,
    Safety,
    Updates,
    Ai,
    Terminal,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ToolsModalTab {
    #[default]
    Reflog,
    Submodules,
    Worktrees,
    Maintenance,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum InspectTab {
    #[default]
    Blame,
    FileHistory,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CompareTab {
    #[default]
    Files,
    Commits,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PaletteFilterTab {
    #[default]
    All,
    Commands,
    Files,
    Branches,
    Commits,
    Repos,
    Themes,
    Ai,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConfirmAction {
    None,
    DeleteBranch,
    DeleteRemoteBranch,
    DiscardFile,
    DiscardAll,
    DiscardSelected,
    ForcePush,
    UndoLastCommit,
    DropStash,
    DeleteTag,
    RevertCommit,
    ResetSoft,
    HardResetReflog,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SplitDirection {
    #[default]
    Horizontal, // side-by-side (left | right)
    Vertical,   // stacked (top / bottom)
}

#[derive(Debug, Clone)]
pub enum TerminalPaneNode {
    Leaf {
        pane_id: String,
    },
    Split {
        direction: SplitDirection,
        ratio: f32,
        first: Box<TerminalPaneNode>,
        second: Box<TerminalPaneNode>,
    },
}

impl TerminalPaneNode {
    pub fn leaf(pane_id: impl Into<String>) -> Self {
        Self::Leaf {
            pane_id: pane_id.into(),
        }
    }

    pub fn leaf_ids(&self, out: &mut Vec<String>) {
        match self {
            Self::Leaf { pane_id } => out.push(pane_id.clone()),
            Self::Split { first, second, .. } => {
                first.leaf_ids(out);
                second.leaf_ids(out);
            }
        }
    }

    /// Returns ordered `(pane_id, split_direction_before_this_pane)` entries for paired tab rendering.
    pub fn leaf_entries(&self) -> Vec<(String, Option<SplitDirection>)> {
        fn walk(
            node: &TerminalPaneNode,
            incoming: Option<SplitDirection>,
            out: &mut Vec<(String, Option<SplitDirection>)>,
        ) {
            match node {
                TerminalPaneNode::Leaf { pane_id } => out.push((pane_id.clone(), incoming)),
                TerminalPaneNode::Split {
                    direction,
                    first,
                    second,
                    ..
                } => {
                    walk(first, incoming, out);
                    walk(second, Some(*direction), out);
                }
            }
        }
        let mut out = Vec::new();
        walk(self, None, &mut out);
        out
    }

    pub fn split_leaf(&mut self, target_id: &str, new_id: &str, direction: SplitDirection) -> bool {
        match self {
            Self::Leaf { pane_id } if pane_id == target_id => {
                let existing = pane_id.clone();
                *self = Self::Split {
                    direction,
                    ratio: 0.5,
                    first: Box::new(Self::Leaf { pane_id: existing }),
                    second: Box::new(Self::Leaf {
                        pane_id: new_id.to_string(),
                    }),
                };
                true
            }
            Self::Split { first, second, .. } => {
                first.split_leaf(target_id, new_id, direction)
                    || second.split_leaf(target_id, new_id, direction)
            }
            _ => false,
        }
    }

    /// Removes `target_id` from a split tree, collapsing the parent Split into its sibling.
    /// Returns `true` if `target_id` was removed.
    pub fn remove_leaf(&mut self, target_id: &str) -> bool {
        match self {
            Self::Split { first, second, .. } => {
                if matches!(first.as_ref(), Self::Leaf { pane_id } if pane_id == target_id) {
                    let sibling = (**second).clone();
                    *self = sibling;
                    return true;
                }
                if matches!(second.as_ref(), Self::Leaf { pane_id } if pane_id == target_id) {
                    let sibling = (**first).clone();
                    *self = sibling;
                    return true;
                }
                first.remove_leaf(target_id) || second.remove_leaf(target_id)
            }
            Self::Leaf { .. } => false,
        }
    }

    pub fn set_ratio_at_path(&mut self, path: &[bool], ratio: f32) {
        match self {
            Self::Split {
                ratio: cur,
                first,
                second,
                ..
            } => {
                if let Some((&go_second, rest)) = path.split_first() {
                    if go_second {
                        second.set_ratio_at_path(rest, ratio);
                    } else {
                        first.set_ratio_at_path(rest, ratio);
                    }
                } else {
                    *cur = ratio.clamp(0.15, 0.85);
                }
            }
            Self::Leaf { .. } => {}
        }
    }

    pub fn ratio_at_path(&self, path: &[bool]) -> f32 {
        match self {
            Self::Split {
                ratio,
                first,
                second,
                ..
            } => {
                if let Some((&go_second, rest)) = path.split_first() {
                    if go_second {
                        second.ratio_at_path(rest)
                    } else {
                        first.ratio_at_path(rest)
                    }
                } else {
                    *ratio
                }
            }
            Self::Leaf { .. } => 0.5,
        }
    }
}

#[derive(Debug, Clone)]
pub struct TerminalPaneState {
    pub id: String,
    pub shell_profile_id: String,
    pub shell_label: String,
    pub icon_kind: ShellIconKind,
    pub cwd: String,
    pub title: String,
    pub running: bool,
    pub exit_code: Option<i32>,
    pub cols: u16,
    pub rows: u16,
    pub hovered_link: Option<forge_core::terminal::TermLink>,
}

#[derive(Debug, Clone)]
pub struct TerminalTabState {
    pub id: String,
    pub title: String,
    pub custom_title: Option<String>,
    pub cwd: String,
    pub running: bool,
    pub active_cmd: String,
    pub lines: Vec<String>,
    pub cmd_history: Vec<String>,
    pub history_idx: isize,
    pub exit_code: Option<i32>,
    pub shell_kind: String,
    pub root: TerminalPaneNode,
    pub focused_pane_id: String,
}

impl TerminalTabState {
    pub fn pane_ids(&self) -> Vec<String> {
        let mut out = Vec::new();
        self.root.leaf_ids(&mut out);
        out
    }

    pub fn display_title(&self, panes: &HashMap<String, TerminalPaneState>) -> String {
        if let Some(ref custom) = self.custom_title {
            if !custom.trim().is_empty() {
                return custom.clone();
            }
        }
        if let Some(pane) = panes.get(&self.focused_pane_id) {
            if !pane.title.trim().is_empty() {
                return pane.title.clone();
            }
            if !pane.shell_label.trim().is_empty() {
                return pane.shell_label.clone();
            }
        }
        self.title.clone()
    }
}

#[derive(Debug, Clone)]
pub enum TerminalBgMsg {
    Output { tab_id: String, text: String },
    Exit { tab_id: String, exit_code: i32, cwd: String, is_git_cmd: bool },
    Error { tab_id: String, error: String },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToastAction {
    ResolveConflict,
    OpenUpdates,
    PushTags,
}

pub struct RepoRefreshSnapshot {
    pub repo_path: String,
    pub status: Option<RepoStatus>,
    pub branches: Vec<BranchInfo>,
    pub stashes: Vec<String>,
    pub tags: Vec<String>,
    pub remotes: Vec<RemoteInfo>,
    pub hooks: Option<forge_core::git::GitHooksInfo>,
    pub repo_config: Option<RepoConfig>,
    pub ahead_behind: Option<AheadBehind>,
    pub history: Vec<HistoryRow>,
    pub selected_file: Option<String>,
    pub diff_raw: Option<String>,
    pub image_old: Option<crate::utils::DecodedImage>,
    pub image_new: Option<crate::utils::DecodedImage>,
    pub is_image: bool,
    pub account_overview: AccountOverview,
}

pub enum BgTaskMsg {
    RecentRepoSummaries(HashMap<String, RepoQuickSummary>),
    AvatarLoaded {
        account_id: String,
        pixels: Option<rune::Pixels>,
    },
    CommitAvatarLoaded {
        url: String,
        pixels: Option<rune::Pixels>,
    },
    EditorsDetected(Vec<AvailableEditor>),
    DiagnosticsLoaded(DiagnosticReport),
    UpdateChecked(Result<AppUpdateInfo, String>),
    StartupUpdateChecked(Result<AppUpdateInfo, String>),
    UpdateInstalled(Result<UpdateApplyResult, String>),
    AiTested(Result<AiTestResult, String>),
    PrAndIssuesLoaded {
        pull_requests: Vec<PullRequestInfo>,
        issues: Vec<IssueInfo>,
        error: Option<String>,
    },
    PrCommentsLoaded {
        pr_number: u64,
        comments: Vec<forge_core::git::github::PullRequestReviewComment>,
    },
    RepoRefreshed {
        generation: u64,
        snapshot: Box<RepoRefreshSnapshot>,
    },
    CommitDetailLoaded {
        generation: u64,
        sha: String,
        detail: Result<CommitDetail, String>,
        first_file: Option<String>,
        first_diff: Option<Vec<DiffLine>>,
        first_is_image: bool,
        first_image_old: Option<crate::utils::DecodedImage>,
        first_image_new: Option<crate::utils::DecodedImage>,
    },
    CommitFileDiffLoaded {
        generation: u64,
        sha: String,
        file: String,
        diff: Vec<DiffLine>,
        is_image: bool,
        image_old: Option<crate::utils::DecodedImage>,
        image_new: Option<crate::utils::DecodedImage>,
    },
    CompareLoaded {
        generation: u64,
        summary: Result<CompareSummary, String>,
        first_file: Option<String>,
        first_diff: Vec<DiffLine>,
        first_is_image: bool,
        first_image_old: Option<crate::utils::DecodedImage>,
        first_image_new: Option<crate::utils::DecodedImage>,
    },
    InspectLoaded {
        file_path: String,
        blame: Vec<BlameLine>,
        history: Vec<CommitInfo>,
    },
    RepoToolsLoaded {
        reflog: Vec<ReflogEntry>,
        submodules: Vec<SubmoduleInfo>,
        worktrees: Vec<WorktreeInfo>,
    },
    GitConfigLoaded {
        repo: RepoConfig,
        global: RepoConfig,
    },
    AccountHealthChecked {
        account_id: String,
        health: Result<AccountHealth, String>,
    },
    OAuthDeviceStarted {
        host: String,
        res: Result<DeviceFlowInit, String>,
    },
    OAuthDevicePolled(Result<DeviceFlowPollOutcome, String>),
    LocalSessionsDetected {
        sessions: Vec<DetectedSession>,
    },
    ProviderAuthDone {
        res: Result<AccountProfile, String>,
        memory_only: bool,
    },
    SyncFinished {
        op: &'static str,
        result: Result<String, String>,
    },
    UnpushedTagsLoaded {
        repo_path: String,
        result: Result<Vec<UnpushedTagInfo>, String>,
    },
    AutofetchDone {
        ok: bool,
    },
    BranchPreviewLoaded {
        branch: String,
        preview: Result<BranchSwitchPreview, String>,
    },
    BranchActionDone {
        message: Result<String, String>,
    },
    CloneFinished {
        target: String,
        result: Result<String, String>,
    },
    PublishFinished {
        result: Result<String, String>,
    },
    CommitCheckRunsLoaded {
        generation: u64,
        sha: String,
        summary: Option<CiStatusSummary>,
        rate_limited: bool,
    },
}

pub struct ForgeAppState {
    // Core repository info
    pub repo_name: String,
    pub repo_path: String,
    pub current_branch: String,
    pub repo_status: Option<RepoStatus>,
    pub branches: Vec<String>,
    pub branch_infos: Vec<BranchInfo>,
    pub stashes: Vec<String>,
    pub tags: Vec<String>,
    pub unpushed_tags: Vec<UnpushedTagInfo>,
    pub pending_local_tags: HashSet<String>,
    pub push_tags_selected: HashSet<String>,
    pub unpushed_tags_busy: bool,
    pub need_unpushed_tags_check: bool,
    pub warn_remaining_tags_after_push: bool,
    pub remotes: Vec<String>,
    pub remote_infos: Vec<RemoteInfo>,
    pub ahead: usize,
    pub behind: usize,
    pub ahead_behind: AheadBehind,
    pub provider: String,
    pub bisect_session: forge_core::git::BisectSessionState,
    pub window_size: [f32; 2],

    // Preferences & theme
    pub prefs: AppPrefs,
    pub skin: Skin,
    pub theme_mode: ThemeMode,
    pub locale: Locale,
    pub i18n: I18n,

    // Navigation & layout
    pub active_view: ActiveView,
    pub panel_order_reversed: bool,
    pub workspace_commit_above_files: bool,
    pub workspace_divider_pct: f32,
    pub workspace_vertical_pct: f32,
    pub history_detail_pct: f32,
    pub history_files_w: f32,
    pub history_files_h: f32,
    pub history_files_stacked: bool,
    pub history_desc_h: f32,
    pub history_column_order: Vec<String>,
    pub terminal_height: f32,
    pub show_file_panel: bool,
    pub show_commit_panel: bool,
    pub show_diff_panel: bool,
    pub pending_init_repo: Option<String>,
    pub repo_hooks: Option<forge_core::git::GitHooksInfo>,
    pub hosting_web_url: Option<String>,

    // Changes & Commit Box
    pub files: Vec<FileChange>,
    pub changes_filter: ChangesFilter,
    pub changes_file_search_edit: rune::TextEdit,
    pub selected_file: Option<String>,
    pub selected_files_checked: HashSet<String>,
    pub commit_summary_edit: rune::TextEdit,
    pub commit_body_edit: rune::TextEdit,
    pub draft_before_amend: Option<(String, String, bool)>,
    pub show_description: bool,
    pub show_co_author: bool,
    pub co_author_name_edit: rune::TextEdit,
    pub co_author_email_edit: rune::TextEdit,
    pub show_conventional_form: bool,
    pub conventional_type: String,
    pub conventional_scope_edit: rune::TextEdit,
    pub conventional_breaking: bool,
    pub amend_mode: bool,

    // Diff View
    pub diff_mode: DiffMode,
    pub ignore_whitespace: bool,
    pub show_rendered_markdown: bool,
    pub is_binary_diff: bool,
    pub svg_code_mode: bool,
    pub is_image_diff: bool,
    pub image_diff_mode: ImageDiffMode,
    pub image_diff_old: Option<crate::utils::DecodedImage>,
    pub image_diff_new: Option<crate::utils::DecodedImage>,
    pub image_diff_swipe: f32,
    pub image_diff_opacity: f32,
    pub commit_svg_code_mode: bool,
    pub commit_is_image_diff: bool,
    pub commit_image_old: Option<crate::utils::DecodedImage>,
    pub commit_image_new: Option<crate::utils::DecodedImage>,
    pub compare_svg_code_mode: bool,
    pub compare_is_image_diff: bool,
    pub compare_image_old: Option<crate::utils::DecodedImage>,
    pub compare_image_new: Option<crate::utils::DecodedImage>,
    pub diff_wrap: bool,
    pub diff_full_loaded: bool,
    pub diff_search_open: bool,
    pub diff_search_edit: rune::TextEdit,
    pub diff_search_match_idx: usize,
    pub diff_insertions: usize,
    pub diff_deletions: usize,
    pub selected_hunk: Option<usize>,
    pub selected_diff_lines: HashSet<usize>,
    pub diff_lines: Vec<DiffLine>,

    // History View
    pub commits: Vec<HistoryRow>,
    pub check_runs_map: HashMap<String, CiStatusSummary>,
    pub ci_rate_limited: bool,
    pub ci_fetch_generation: u64,
    pub history_limit: usize,
    pub row_density: RowDensity,
    pub history_show_author: bool,
    pub history_show_date: bool,
    pub history_show_sha: bool,
    pub history_show_changes: bool,
    pub history_date_relative: bool,
    pub history_all_branches: bool,
    pub history_selected_branches: Vec<String>,
    pub history_selected_tag: Option<String>,
    pub history_search_edit: rune::TextEdit,
    pub selected_commit_sha: Option<String>,
    pub commit_detail: Option<CommitDetail>,
    pub commit_files: Vec<String>,
    pub selected_commit_file: Option<String>,
    pub commit_file_diff: Vec<DiffLine>,
    pub commit_diff_revision: u64,
    pub commit_diff_full_loaded: bool,
    pub repo_refresh_gen: u64,
    pub commit_detail_gen: u64,
    pub compare_gen: u64,

    // Terminal Drawer
    pub terminal_open: bool,
    pub terminal_maximized: bool,
    pub terminal_focused: bool,
    pub terminal_shell: String,
    pub terminal_input: String,
    pub terminal_input_edit: rune::TextEdit,
    pub terminal_search_open: bool,
    pub terminal_search_edit: rune::TextEdit,
    pub terminal_search_case_sensitive: bool,
    pub terminal_search_match_idx: usize,
    pub terminal_search_match_count: usize,
    pub terminal_lines: Vec<String>,
    pub terminal_tabs: Vec<TerminalTabState>,
    pub terminal_panes: HashMap<String, TerminalPaneState>,
    pub active_terminal_idx: usize,
    pub terminal_next_seq: u64,
    pub terminal_settings: TerminalSettings,
    pub terminal_cached_profiles: Vec<ShellProfile>,
    pub terminal_renaming_tab: Option<usize>,
    pub terminal_rename_edit: rune::TextEdit,
    pub terminal_custom_label_edit: rune::TextEdit,
    pub terminal_custom_path_edit: rune::TextEdit,
    pub terminal_custom_args_edit: rune::TextEdit,
    pub terminal_font_family_edit: rune::TextEdit,
    pub terminal_tab_ctx_idx: Option<usize>,
    pub terminal_pane_ctx_pane_id: Option<String>,
    pub terminal_manager: Arc<TerminalManager>,
    pub terminal_pty_tx: std::sync::mpsc::Sender<TerminalEvent>,
    pub terminal_pty_rx: Arc<std::sync::Mutex<std::sync::mpsc::Receiver<TerminalEvent>>>,
    pub terminal_event_rx: Option<Arc<std::sync::Mutex<std::sync::mpsc::Receiver<TerminalBgMsg>>>>,

    // Overlays: Dropdowns, Popovers, Context Menu, Command Palette
    pub open_dropdown: Option<DropdownId>,
    pub dropdown_anchors: HashMap<DropdownId, AnchorRect>,
    pub dropdown_menu_sizes: HashMap<DropdownId, [f32; 2]>,
    pub dropdown_search_edit: rune::TextEdit,
    pub dropdown_highlight: usize,
    pub command_palette_open: bool,
    pub command_query_edit: rune::TextEdit,
    pub command_palette_highlight: usize,
    pub command_palette_filter: PaletteFilterTab,
    pub editing_remote_name: Option<String>,
    pub editing_remote_url_edit: rune::TextEdit,
    pub context_menu: ContextMenuState,
    pub autocomplete_kind: Option<&'static str>,
    pub autocomplete_target: &'static str,
    pub autocomplete_query: String,

    // Active Modal & Modal-specific State
    pub active_modal: Option<ModalKind>,
    pub modal_input_1_edit: rune::TextEdit,
    pub modal_input_2_edit: rune::TextEdit,
    pub modal_option: usize,
    pub modal_error: Option<String>,

    // Branch & Carry modal state
    pub branch_modal_tab: BranchModalTab,
    pub branch_search_edit: rune::TextEdit,
    pub branch_rename_target: Option<String>,
    pub branch_rename_remote: bool,
    pub branch_delete_remote: bool,
    pub branch_hovered: Option<String>,
    pub branch_highlight_idx: usize,
    pub branch_divergence_map: HashMap<String, AheadBehind>,
    pub branch_switch_target: String,
    pub branch_switch_preview: Option<BranchSwitchPreview>,
    pub branch_carry_conflict: bool,
    pub branch_carry_stash_ref: Option<String>,
    pub branch_preview_cache: HashMap<String, BranchSwitchPreview>,
    pub branch_preview_loading: Option<String>,
    pub branch_action_busy: Option<String>,
    pub branch_delete_target: Option<String>,

    // Compare modal state
    pub compare_base: String,
    pub compare_target: String,
    pub compare_three_dot: bool,
    pub compare_tab: CompareTab,
    pub compare_summary: Option<CompareSummary>,
    pub compare_selected_file: Option<String>,
    pub compare_file_diff: Vec<DiffLine>,
    pub compare_filter_edit: rune::TextEdit,

    // Conflict editor state
    pub conflict_file_path: String,
    pub conflict_data: Option<ConflictFileData>,
    pub conflict_choices: HashMap<usize, String>, // block idx -> "ours"|"theirs"|"both"
    pub conflict_manual_mode: bool,
    pub conflict_manual_edit: rune::TextEdit,

    // Stash / Worktree / Tools state
    pub selected_stash_ref: Option<String>,
    pub stash_preview_diff: Vec<DiffLine>,
    pub worktrees: Vec<WorktreeInfo>,
    pub reflog_entries: Vec<ReflogEntry>,
    pub submodules: Vec<SubmoduleInfo>,
    pub tools_tab: ToolsModalTab,

    // Workspace / Hosting / AI / Inspect / Settings state
    pub init_object_format: String, // "sha1" | "sha256"
    pub init_gitignore: String,
    pub init_auto_commit: bool,
    pub init_remote_url_edit: rune::TextEdit,
    pub init_commit_msg_edit: rune::TextEdit,
    pub publish_private: bool,
    pub publish_desc_edit: rune::TextEdit,
    pub active_alias_repo: Option<String>,
    pub repo_alias_edit: rune::TextEdit,
    pub open_repo_search_edit: rune::TextEdit,
    pub tools_search_edit: rune::TextEdit,
    pub external_editor_edit: rune::TextEdit,
    pub repo_summaries: HashMap<String, RepoQuickSummary>,
    pub pr_tab: usize,
    pub selected_pr_number: Option<u64>,
    pub pr_comments: Vec<forge_core::git::github::PullRequestReviewComment>,
    pub pr_comment_edit: rune::TextEdit,
    pub pull_requests: Vec<PullRequestInfo>,
    pub issues: Vec<IssueInfo>,
    pub tag_target_sha: Option<String>,
    pub rename_tag_target: String,
    pub reword_target_sha: String,
    pub squash_count: usize,
    pub rebase_plan: Option<InteractiveRebasePlan>,
    pub inspect_tab: InspectTab,
    pub inspect_file_path: String,
    pub blame_lines: Vec<BlameLine>,
    pub file_history_commits: Vec<CommitInfo>,
    pub ai_manager: Arc<AiManager>,
    pub ai_config: Option<AiConfigPublic>,
    pub ai_task: String,
    pub ai_response: String,
    pub ai_loading: bool,
    pub ai_result_rx: Option<Arc<std::sync::Mutex<std::sync::mpsc::Receiver<Result<(String, String), String>>>>>,
    pub ui_waker: Option<rune::Waker>,
    pub last_autofetch_at: std::time::Instant,
    pub files_revision: u64,
    pub diff_revision: u64,
    pub commits_revision: u64,
    pub terminal_revision: u64,
    pub bg_tx: std::sync::mpsc::Sender<BgTaskMsg>,
    pub bg_rx: Arc<std::sync::Mutex<std::sync::mpsc::Receiver<BgTaskMsg>>>,
    pub sync_busy: bool,
    pub autofetch_busy: bool,
    pub app_logo_pixels: Option<rune::Pixels>,
    pub account_avatars: HashMap<String, rune::Pixels>,
    pub avatar_loading: HashSet<String>,
    pub commit_avatars: HashMap<String, rune::Pixels>,
    pub commit_avatar_loading: HashSet<String>,
    pub commit_avatars_revision: u64,
    pub ai_provider_kind: AiProviderKind,
    pub ai_endpoint_edit: rune::TextEdit,
    pub ai_model_edit: rune::TextEdit,
    pub ai_apikey_edit: rune::TextEdit,
    pub ai_system_prompt_edit: rune::TextEdit,
    pub ai_max_tokens_edit: rune::TextEdit,
    pub ai_testing: bool,
    pub ai_test_status: Option<(bool, String)>,
    pub ai_show_key: bool,
    pub settings_tab: SettingsTab,
    pub available_editors: Vec<AvailableEditor>,
    pub editors_loading: bool,
    pub autofetch_edit: rune::TextEdit,
    pub target_package_mode: TargetPackageMode,
    pub update_checking: bool,
    pub update_installing: bool,
    pub update_apply_result: Option<UpdateApplyResult>,
    pub update_show_notes: bool,
    pub pr_loading: bool,
    pub pr_error: Option<String>,
    pub repo_config: RepoConfig,
    pub global_config: RepoConfig,
    pub settings_name_edit: rune::TextEdit,
    pub settings_email_edit: rune::TextEdit,
    pub settings_global_name_edit: rune::TextEdit,
    pub settings_global_email_edit: rune::TextEdit,
    pub auth_adding_mode: bool,
    pub auth_provider: HostingProvider,
    pub auth_is_enterprise: bool,
    pub auth_method_tab: usize,
    pub auth_show_pat: bool,
    pub auth_busy: bool,
    pub auth_keyring_unavailable: bool,
    pub auth_sso_notice_url: Option<String>,
    pub oauth_client_id_edit: rune::TextEdit,
    pub oauth_device_flow: Option<DeviceFlowInit>,
    pub oauth_last_poll: std::time::Instant,
    pub local_repo_fingerprint: Option<u64>,
    pub last_local_watch_check: std::time::Instant,
    pub pending_auto_refresh_at: Option<std::time::Instant>,
    pub oauth_copied: bool,
    pub detected_local_sessions: Vec<DetectedSession>,
    pub scanning_local_sessions: bool,
    pub selected_clone_account_id: Option<String>,
    pub selected_publish_account_id: Option<String>,
    pub clone_busy: bool,
    pub publish_busy: bool,
    pub auth_pat_edit: rune::TextEdit,
    pub auth_host_edit: rune::TextEdit,
    pub auth_label_edit: rune::TextEdit,
    pub account_health_map: HashMap<String, String>,
    pub account_manager: AccountManager,
    pub account_overview: AccountOverview,
    pub active_account: Option<AccountProfile>,
    pub diagnostics: Option<DiagnosticReport>,
    pub runtime_info: Option<forge_core::updater::AppRuntimeInfo>,
    pub update_info: Option<AppUpdateInfo>,
    pub update_channel: String,
    pub error_logs: Vec<String>,

    // Confirmation & Toast Status
    pub confirm_title: String,
    pub confirm_message: String,
    pub confirm_target: String,
    pub confirm_action: ConfirmAction,
    pub status_message: String,
    pub status_is_error: bool,
    pub toast_visible: bool,
    pub toast_message: String,
    pub toast_is_error: bool,
    pub toast_expires_at: Option<std::time::Instant>,
    pub toast_action_kind: Option<ToastAction>,
}

impl Default for ForgeAppState {
    fn default() -> Self {
        let data_dir = app_data_dir();
        let (bg_tx, bg_rx) = std::sync::mpsc::channel();
        let (pty_tx, pty_rx) = std::sync::mpsc::channel();
        Self {
            repo_name: "forge-desktop".into(),
            repo_path: ".".into(),
            current_branch: "main".into(),
            repo_status: None,
            branches: Vec::new(),
            branch_infos: Vec::new(),
            stashes: Vec::new(),
            tags: Vec::new(),
            unpushed_tags: Vec::new(),
            pending_local_tags: HashSet::new(),
            push_tags_selected: HashSet::new(),
            unpushed_tags_busy: false,
            need_unpushed_tags_check: false,
            warn_remaining_tags_after_push: false,
            remotes: Vec::new(),
            remote_infos: Vec::new(),
            ahead: 0,
            behind: 0,
            ahead_behind: AheadBehind::default(),
            provider: "github".into(),
            bisect_session: forge_core::git::BisectSessionState::default(),
            window_size: [1280.0, 800.0],

            prefs: AppPrefs::default(),
            skin: Skin::Neobrutalism,
            theme_mode: ThemeMode::Light,
            locale: Locale::En,
            i18n: I18n::new(),

            active_view: ActiveView::Changes,
            panel_order_reversed: false,
            workspace_commit_above_files: false,
            workspace_divider_pct: 0.34,
            workspace_vertical_pct: 0.56,
            history_detail_pct: 0.50,
            history_files_w: 240.0,
            history_files_h: 136.0,
            history_files_stacked: false,
            history_desc_h: 0.0,
            history_column_order: vec![
                "graph".into(),
                "commit".into(),
                "changes".into(),
                "author".into(),
                "date".into(),
                "sha".into(),
            ],
            terminal_height: 240.0,
            show_file_panel: true,
            show_commit_panel: true,
            show_diff_panel: true,
            pending_init_repo: None,
            repo_hooks: None,
            hosting_web_url: None,

            files: Vec::new(),
            changes_filter: ChangesFilter::All,
            changes_file_search_edit: rune::TextEdit::default(),
            selected_file: None,
            selected_files_checked: HashSet::new(),
            commit_summary_edit: rune::TextEdit::default(),
            commit_body_edit: rune::TextEdit::default(),
            draft_before_amend: None,
            show_description: true,
            show_co_author: false,
            co_author_name_edit: rune::TextEdit::default(),
            co_author_email_edit: rune::TextEdit::default(),
            show_conventional_form: false,
            conventional_type: "feat".into(),
            conventional_scope_edit: rune::TextEdit::default(),
            conventional_breaking: false,
            amend_mode: false,

            diff_mode: DiffMode::Unified,
            ignore_whitespace: false,
            show_rendered_markdown: false,
            is_binary_diff: false,
            svg_code_mode: false,
            is_image_diff: false,
            image_diff_mode: ImageDiffMode::TwoUp,
            image_diff_old: None,
            image_diff_new: None,
            image_diff_swipe: 0.5,
            image_diff_opacity: 0.5,
            commit_svg_code_mode: false,
            commit_is_image_diff: false,
            commit_image_old: None,
            commit_image_new: None,
            compare_svg_code_mode: false,
            compare_is_image_diff: false,
            compare_image_old: None,
            compare_image_new: None,
            diff_wrap: true,
            diff_full_loaded: false,
            diff_search_open: false,
            diff_search_edit: rune::TextEdit::default(),
            diff_search_match_idx: 0,
            diff_insertions: 0,
            diff_deletions: 0,
            selected_hunk: None,
            selected_diff_lines: HashSet::new(),
            diff_lines: Vec::new(),

            commits: Vec::new(),
            check_runs_map: HashMap::new(),
            ci_rate_limited: false,
            ci_fetch_generation: 0,
            history_limit: 100,
            row_density: RowDensity::Comfortable,
            history_show_author: true,
            history_show_date: true,
            history_show_sha: true,
            history_show_changes: true,
            history_date_relative: true,
            history_all_branches: true,
            history_selected_branches: Vec::new(),
            history_selected_tag: None,
            history_search_edit: rune::TextEdit::default(),
            selected_commit_sha: None,
            commit_detail: None,
            commit_files: Vec::new(),
            selected_commit_file: None,
            commit_file_diff: Vec::new(),
            commit_diff_revision: 1,
            commit_diff_full_loaded: false,
            repo_refresh_gen: 0,
            commit_detail_gen: 0,
            compare_gen: 0,

            terminal_open: false,
            terminal_maximized: false,
            terminal_focused: false,
            terminal_shell: if cfg!(windows) { "powershell".into() } else { "bash".into() },
            terminal_input: String::new(),
            terminal_input_edit: rune::TextEdit::default(),
            terminal_search_open: false,
            terminal_search_edit: rune::TextEdit::default(),
            terminal_search_case_sensitive: false,
            terminal_search_match_idx: 0,
            terminal_search_match_count: 0,
            terminal_lines: Vec::new(),
            terminal_tabs: vec![TerminalTabState {
                id: "term-1".into(),
                title: "Terminal 1".into(),
                custom_title: None,
                cwd: ".".into(),
                running: false,
                active_cmd: String::new(),
                lines: Vec::new(),
                cmd_history: Vec::new(),
                history_idx: -1,
                exit_code: None,
                shell_kind: if cfg!(windows) { "powershell".into() } else { "bash".into() },
                root: TerminalPaneNode::leaf("pane-1"),
                focused_pane_id: "pane-1".into(),
            }],
            terminal_panes: HashMap::new(),
            active_terminal_idx: 0,
            terminal_next_seq: 2,
            terminal_settings: TerminalSettings::default(),
            terminal_cached_profiles: Vec::new(),
            terminal_renaming_tab: None,
            terminal_rename_edit: rune::TextEdit::default(),
            terminal_custom_label_edit: rune::TextEdit::default(),
            terminal_custom_path_edit: rune::TextEdit::default(),
            terminal_custom_args_edit: rune::TextEdit::default(),
            terminal_font_family_edit: rune::TextEdit::default(),
            terminal_tab_ctx_idx: None,
            terminal_pane_ctx_pane_id: None,
            terminal_manager: Arc::new(TerminalManager::new()),
            terminal_pty_tx: pty_tx,
            terminal_pty_rx: Arc::new(std::sync::Mutex::new(pty_rx)),
            terminal_event_rx: None,

            open_dropdown: None,
            dropdown_anchors: HashMap::new(),
            dropdown_menu_sizes: HashMap::new(),
            dropdown_search_edit: rune::TextEdit::default(),
            dropdown_highlight: 0,
            command_palette_open: false,
            command_query_edit: rune::TextEdit::default(),
            command_palette_highlight: 0,
            command_palette_filter: PaletteFilterTab::All,
            editing_remote_name: None,
            editing_remote_url_edit: rune::TextEdit::default(),
            context_menu: ContextMenuState::default(),
            autocomplete_kind: None,
            autocomplete_target: "summary",
            autocomplete_query: String::new(),

            active_modal: None,
            modal_input_1_edit: rune::TextEdit::default(),
            modal_input_2_edit: rune::TextEdit::default(),
            modal_option: 0,
            modal_error: None,

            branch_modal_tab: BranchModalTab::All,
            branch_search_edit: rune::TextEdit::default(),
            branch_rename_target: None,
            branch_rename_remote: false,
            branch_delete_remote: false,
            branch_hovered: None,
            branch_highlight_idx: 0,
            branch_divergence_map: HashMap::new(),
            branch_switch_target: String::new(),
            branch_switch_preview: None,
            branch_carry_conflict: false,
            branch_carry_stash_ref: None,
            branch_preview_cache: HashMap::new(),
            branch_preview_loading: None,
            branch_action_busy: None,
            branch_delete_target: None,

            compare_base: "main".into(),
            compare_target: "HEAD".into(),
            compare_three_dot: true,
            compare_tab: CompareTab::Files,
            compare_summary: None,
            compare_selected_file: None,
            compare_file_diff: Vec::new(),
            compare_filter_edit: rune::TextEdit::default(),

            conflict_file_path: String::new(),
            conflict_data: None,
            conflict_choices: HashMap::new(),
            conflict_manual_mode: false,
            conflict_manual_edit: rune::TextEdit::default(),

            selected_stash_ref: None,
            stash_preview_diff: Vec::new(),
            worktrees: Vec::new(),
            reflog_entries: Vec::new(),
            submodules: Vec::new(),
            tools_tab: ToolsModalTab::Reflog,

            init_object_format: "sha1".into(),
            init_gitignore: "None".into(),
            init_auto_commit: false,
            init_remote_url_edit: rune::TextEdit::default(),
            init_commit_msg_edit: rune::TextEdit::default(),
            publish_private: true,
            publish_desc_edit: rune::TextEdit::default(),
            active_alias_repo: None,
            repo_alias_edit: rune::TextEdit::default(),
            open_repo_search_edit: rune::TextEdit::default(),
            tools_search_edit: rune::TextEdit::default(),
            external_editor_edit: rune::TextEdit::default(),
            repo_summaries: HashMap::new(),
            pr_tab: 0,
            selected_pr_number: None,
            pr_comments: Vec::new(),
            pr_comment_edit: rune::TextEdit::default(),
            pull_requests: Vec::new(),
            issues: Vec::new(),
            tag_target_sha: None,
            rename_tag_target: String::new(),
            reword_target_sha: String::new(),
            squash_count: 2,
            rebase_plan: None,
            inspect_tab: InspectTab::Blame,
            inspect_file_path: String::new(),
            blame_lines: Vec::new(),
            file_history_commits: Vec::new(),
            ai_manager: Arc::new(AiManager::new(data_dir.clone())),
            ai_config: None,
            ai_task: "commit_message".into(),
            ai_response: String::new(),
            ai_loading: false,
            ai_result_rx: None,
            ui_waker: None,
            last_autofetch_at: std::time::Instant::now(),
            files_revision: 1,
            diff_revision: 1,
            commits_revision: 1,
            terminal_revision: 1,
            bg_tx: bg_tx,
            bg_rx: Arc::new(std::sync::Mutex::new(bg_rx)),
            sync_busy: false,
            autofetch_busy: false,
            app_logo_pixels: decode_raster_bytes_pixels(
                include_bytes!("../../../packaging/icons/128x128.png"),
                128,
            ),
            account_avatars: HashMap::new(),
            avatar_loading: HashSet::new(),
            commit_avatars: HashMap::new(),
            commit_avatar_loading: HashSet::new(),
            commit_avatars_revision: 1,
            ai_provider_kind: AiProviderKind::OpenaiCompatible,
            ai_endpoint_edit: rune::TextEdit::default(),
            ai_model_edit: rune::TextEdit::default(),
            ai_apikey_edit: rune::TextEdit::default().secure(),
            ai_system_prompt_edit: rune::TextEdit::default(),
            ai_max_tokens_edit: rune::TextEdit::default(),
            ai_testing: false,
            ai_test_status: None,
            ai_show_key: false,
            settings_tab: SettingsTab::Git,
            available_editors: Vec::new(),
            editors_loading: false,
            autofetch_edit: rune::TextEdit::default(),
            target_package_mode: TargetPackageMode::Auto,
            update_checking: false,
            update_installing: false,
            update_apply_result: None,
            update_show_notes: false,
            pr_loading: false,
            pr_error: None,
            repo_config: RepoConfig {
                user_name: String::new(),
                user_email: String::new(),
                object_format: "sha1".into(),
            },
            global_config: RepoConfig {
                user_name: String::new(),
                user_email: String::new(),
                object_format: "sha1".into(),
            },
            settings_name_edit: rune::TextEdit::default(),
            settings_email_edit: rune::TextEdit::default(),
            settings_global_name_edit: rune::TextEdit::default(),
            settings_global_email_edit: rune::TextEdit::default(),
            auth_adding_mode: false,
            auth_provider: HostingProvider::Github,
            auth_is_enterprise: false,
            auth_method_tab: 0,
            auth_show_pat: false,
            auth_busy: false,
            auth_keyring_unavailable: false,
            auth_sso_notice_url: None,
            oauth_client_id_edit: rune::TextEdit::default(),
            oauth_device_flow: None,
            oauth_last_poll: std::time::Instant::now(),
            local_repo_fingerprint: None,
            last_local_watch_check: std::time::Instant::now(),
            pending_auto_refresh_at: None,
            oauth_copied: false,
            detected_local_sessions: Vec::new(),
            scanning_local_sessions: false,
            selected_clone_account_id: None,
            selected_publish_account_id: None,
            clone_busy: false,
            publish_busy: false,
            auth_pat_edit: rune::TextEdit::default().secure(),
            auth_host_edit: rune::TextEdit::default(),
            auth_label_edit: rune::TextEdit::default(),
            account_health_map: HashMap::new(),
            account_manager: AccountManager::new(data_dir),
            account_overview: AccountOverview {
                accounts: Vec::new(),
                default_by_host: HashMap::new(),
                active_repo_account_id: None,
                primary_account_id: None,
            },
            active_account: None,
            diagnostics: None,
            runtime_info: None,
            update_info: None,
            update_channel: "stable".into(),
            error_logs: Vec::new(),

            confirm_title: String::new(),
            confirm_message: String::new(),
            confirm_target: String::new(),
            confirm_action: ConfirmAction::None,
            status_message: "Ready".into(),
            status_is_error: false,
            toast_visible: false,
            toast_message: String::new(),
            toast_is_error: false,
            toast_expires_at: None,
            toast_action_kind: None,
        }
    }
}

impl ForgeAppState {
    pub fn startup() -> Self {
        let mut state = Self::default();
        state.error_logs = read_recent_app_logs(APP_LOG_MAX_ENTRIES);
        let prefs = load_prefs();
        state.skin = prefs.skin;
        state.theme_mode = prefs.theme_mode;
        state.locale = prefs.locale;
        state.panel_order_reversed = prefs.panel_order_reversed;
        state.workspace_commit_above_files = prefs.workspace_commit_above_files;
        state.workspace_divider_pct = prefs.workspace_divider_pct.clamp(0.20, 0.70);
        state.workspace_vertical_pct = prefs.workspace_vertical_pct.clamp(0.25, 0.80);
        state.history_detail_pct = prefs.history_detail_pct.clamp(0.24, 0.75);
        state.history_files_w = prefs.history_files_w.clamp(140.0, 480.0);
        state.history_files_h = prefs.history_files_h.clamp(56.0, 320.0);
        state.history_files_stacked = prefs.history_files_stacked;
        state.terminal_height = prefs.terminal_height.clamp(140.0, 640.0);
        state.terminal_settings = prefs.terminal.clone().normalized();
        if let Some(ref ff) = state.terminal_settings.font_family {
            set_text_edit(&mut state.terminal_font_family_edit, ff);
        }
        state.refresh_shell_profiles();
        if !prefs.history_column_order.is_empty() {
            state.history_column_order = prefs.history_column_order.clone();
        }
        state.history_show_author = prefs.history_show_author;
        state.history_show_date = prefs.history_show_date;
        state.history_show_sha = prefs.history_show_sha;
        state.history_show_changes = prefs.history_show_changes;
        state.history_date_relative = prefs.history_date_relative;
        state.row_density = RowDensity::from_pref_str(&prefs.history_row_density);
        state.show_file_panel = prefs.show_file_panel;
        state.show_commit_panel = prefs.show_commit_panel;
        state.show_diff_panel = prefs.show_diff_panel;
        state.update_channel = prefs.update_channel.clone();
        state.target_package_mode = TargetPackageMode::parse(Some(&prefs.target_package_mode));
        set_text_edit(&mut state.external_editor_edit, &prefs.external_editor);
        set_text_edit(&mut state.autofetch_edit, &prefs.autofetch_seconds.to_string());
        state.prefs = prefs;
        state.runtime_info = Some(forge_core::updater::get_app_runtime_info());
        state.ai_config = state.ai_manager.get_config().ok();
        if let Some(cfg) = &state.ai_config {
            state.ai_provider_kind = cfg.provider_kind;
            set_text_edit(&mut state.ai_endpoint_edit, &cfg.endpoint);
            set_text_edit(&mut state.ai_model_edit, &cfg.model);
            set_text_edit(&mut state.ai_system_prompt_edit, &cfg.system_prompt);
            set_text_edit(&mut state.ai_max_tokens_edit, &cfg.max_tokens.to_string());
        }
        state.try_open_startup_repo(".");
        state.detect_editors_async();
        state
    }

    pub fn persist_prefs(&mut self) {
        self.prefs.skin = self.skin;
        self.prefs.theme_mode = self.theme_mode;
        self.prefs.locale = self.locale;
        self.prefs.panel_order_reversed = self.panel_order_reversed;
        self.prefs.workspace_commit_above_files = self.workspace_commit_above_files;
        self.prefs.workspace_divider_pct = self.workspace_divider_pct;
        self.prefs.workspace_vertical_pct = self.workspace_vertical_pct;
        self.prefs.history_detail_pct = self.history_detail_pct;
        self.prefs.history_files_w = self.history_files_w;
        self.prefs.history_files_h = self.history_files_h;
        self.prefs.history_files_stacked = self.history_files_stacked;
        self.prefs.terminal_height = self.terminal_height;
        self.prefs.terminal = self.terminal_settings.clone().normalized();
        self.prefs.history_column_order = self.history_column_order.clone();
        self.prefs.history_show_author = self.history_show_author;
        self.prefs.history_show_date = self.history_show_date;
        self.prefs.history_show_sha = self.history_show_sha;
        self.prefs.history_show_changes = self.history_show_changes;
        self.prefs.history_date_relative = self.history_date_relative;
        self.prefs.history_row_density = self.row_density.as_pref_str().to_string();
        self.prefs.show_file_panel = self.show_file_panel;
        self.prefs.show_commit_panel = self.show_commit_panel;
        self.prefs.show_diff_panel = self.show_diff_panel;
        self.prefs.external_editor = self.external_editor_edit.text.trim().to_string();
        self.prefs.update_channel = self.update_channel.clone();
        self.prefs.target_package_mode = self.target_package_mode.as_str().to_string();
        save_prefs(&self.prefs);
    }

    pub fn refresh_recent_repo_summaries(&mut self) {
        if !self.prefs.recent_repos.is_empty() {
            self.repo_summaries =
                forge_core::git::batch_inspect_repo_summaries(&self.prefs.recent_repos);
        }
    }

    pub fn show_toast(
        &mut self,
        msg: impl Into<String>,
        is_error: bool,
        action: Option<ToastAction>,
    ) {
        let msg = msg.into();
        if msg.trim().is_empty() {
            return;
        }
        let duration_secs = if is_error
            || matches!(
                action,
                Some(ToastAction::OpenUpdates) | Some(ToastAction::PushTags)
            )
        {
            8
        } else {
            6
        };
        self.toast_visible = true;
        self.toast_message = msg;
        self.toast_is_error = is_error;
        self.toast_action_kind = action;
        self.toast_expires_at = Some(
            std::time::Instant::now() + std::time::Duration::from_secs(duration_secs),
        );
        if let Some(w) = &self.ui_waker {
            w();
        }
    }

    pub fn dismiss_toast(&mut self) {
        self.toast_visible = false;
        self.toast_expires_at = None;
        self.toast_action_kind = None;
    }

    pub fn set_passive_status(&mut self, msg: impl Into<String>) {
        self.status_message = msg.into();
        self.status_is_error = false;
    }

    pub fn set_status(&mut self, msg: impl Into<String>, is_error: bool) {
        let msg = msg.into();
        if is_error {
            self.error_logs.insert(0, msg.clone());
            if self.error_logs.len() > APP_LOG_MAX_ENTRIES {
                self.error_logs.truncate(APP_LOG_MAX_ENTRIES);
            }
            append_app_log("ERROR", &msg);
        }
        self.status_message = msg.clone();
        self.status_is_error = is_error;
        let is_passive = msg.trim().is_empty()
            || msg == self.i18n.t(self.locale, "statusMsg.ready")
            || msg == self.i18n.t(self.locale, "statusMsg.readyNoRepo")
            || msg == "Ready"
            || msg == "Ready (no repository opened)";
        if !is_passive {
            let parsed = forge_i18n::errors::localize_git_error(&msg, self.locale);
            let act = if parsed.kind == forge_i18n::errors::GitErrorKind::MergeConflict {
                Some(ToastAction::ResolveConflict)
            } else {
                None
            };
            self.show_toast(msg, is_error, act);
        }
    }

    fn apply_repo_snapshot(&mut self, snap: RepoRefreshSnapshot) {
        if let Some(status) = snap.status {
            if !status.branch.is_empty() {
                self.current_branch = status.branch.clone();
            }
            self.files = status
                .files
                .iter()
                .map(|f| FileChange {
                    path: f.path.clone(),
                    status: f.status_code.clone(),
                    staged: f.staged,
                    is_conflict: f.is_conflict,
                })
                .collect();
            self.repo_status = Some(status);
        }

        self.branches = snap
            .branches
            .iter()
            .filter(|b| !b.is_remote)
            .map(|b| b.name.clone())
            .collect();
        self.branch_infos = snap.branches;
        self.stashes = snap.stashes;
        self.tags = snap.tags;

        if let Some(origin) = snap
            .remotes
            .iter()
            .find(|r| r.name == "origin")
            .or_else(|| snap.remotes.first())
        {
            if let Some(parsed) = forge_core::git::providers::parse_hosting_repo(&origin.url) {
                self.provider = match parsed.provider {
                    HostingProvider::Github => "github".into(),
                    HostingProvider::Gitlab => "gitlab".into(),
                    HostingProvider::Bitbucket => "bitbucket".into(),
                    HostingProvider::AzureDevops => "azure".into(),
                };
                self.hosting_web_url = Some(parsed.web_url);
            } else {
                let lower = origin.url.to_ascii_lowercase();
                self.provider = if lower.contains("gitlab") {
                    "gitlab".into()
                } else if lower.contains("bitbucket") {
                    "bitbucket".into()
                } else if lower.contains("azure") || lower.contains("visualstudio") {
                    "azure".into()
                } else {
                    "github".into()
                };
                self.hosting_web_url = origin
                    .url
                    .trim_end_matches(".git")
                    .strip_prefix("git@github.com:")
                    .map(|p| format!("https://github.com/{p}"))
                    .or_else(|| {
                        if origin.url.starts_with("http") {
                            Some(origin.url.trim_end_matches(".git").to_string())
                        } else {
                            None
                        }
                    });
            }
        } else {
            self.provider = "local".into();
            self.hosting_web_url = None;
        }
        self.remotes = snap.remotes.iter().map(|r| r.name.clone()).collect();
        self.remote_infos = snap.remotes;
        self.repo_hooks = snap.hooks;
        if let Some(cfg) = snap.repo_config {
            self.repo_config = cfg;
        }
        if let Some(ab) = snap.ahead_behind {
            self.ahead = ab.ahead;
            self.behind = ab.behind;
            self.ahead_behind = ab;
        }
        self.commits = snap.history;
        self.account_overview = snap.account_overview;
        self.active_account = self
            .account_overview
            .active_repo_account_id
            .as_deref()
            .and_then(|id| self.account_overview.accounts.iter().find(|a| a.id == id).cloned())
            .or_else(|| self.account_overview.accounts.first().cloned());

        self.ensure_account_avatars();
        self.ensure_commit_avatars();
        self.files_revision = self.files_revision.wrapping_add(1);
        self.commits_revision = self.commits_revision.wrapping_add(1);
        self.branch_preview_cache.clear();
        self.local_repo_fingerprint = compute_local_repo_fingerprint(&self.repo_path);
        self.pending_auto_refresh_at = None;
        self.refresh_check_runs_async();

        self.selected_file = snap.selected_file.clone();
        self.is_image_diff = snap.is_image;
        self.image_diff_old = snap.image_old;
        self.image_diff_new = snap.image_new;
        if let Some(raw) = snap.diff_raw {
            self.is_binary_diff = !self.is_image_diff
                && ((raw.contains("Binary files ") && raw.contains(" differ"))
                    || raw.starts_with("GIT binary patch"));
            let parsed = parse_unified_diff(&raw);
            let mut ins = 0;
            let mut del = 0;
            for l in &parsed {
                match l.kind {
                    DiffLineKind::Added => ins += 1,
                    DiffLineKind::Removed => del += 1,
                    _ => {}
                }
            }
            self.diff_insertions = ins;
            self.diff_deletions = del;
            self.diff_lines = parsed;
        } else {
            self.is_binary_diff = false;
            self.diff_lines.clear();
            self.diff_insertions = 0;
            self.diff_deletions = 0;
        }
        if let Some(ref sel) = self.selected_file {
            if sel.to_ascii_lowercase().ends_with(".svg")
                && self.image_diff_old.is_none()
                && self.image_diff_new.is_none()
            {
                self.svg_code_mode = true;
            }
        }
        self.diff_revision = self.diff_revision.wrapping_add(1);
        if self.need_unpushed_tags_check {
            self.need_unpushed_tags_check = false;
            self.check_unpushed_tags_async();
        }
    }

    fn build_repo_snapshot(
        repo: &str,
        history_limit: usize,
        history_all_branches: bool,
        history_selected_branches: Option<Vec<String>>,
        current_selected_file: Option<String>,
        ignore_whitespace: bool,
        account_manager: &AccountManager,
    ) -> RepoRefreshSnapshot {
        let status = forge_core::git::inspect(repo).ok();
        let branch_name = status
            .as_ref()
            .map(|st| st.branch.clone())
            .filter(|b| !b.is_empty())
            .unwrap_or_else(|| "HEAD".into());
        let branches = forge_core::git::list_branches(repo).unwrap_or_default();
        let stashes = forge_core::git::list_stashes(repo).unwrap_or_default();
        let tags = forge_core::git::list_tags(repo).unwrap_or_default();
        let remotes = forge_core::git::list_remotes(repo).unwrap_or_default();
        let hooks = forge_core::git::detect_git_hooks(repo).ok();
        let repo_config = forge_core::git::get_repo_config(repo).ok();
        let ahead_behind = forge_core::git::get_ahead_behind(repo, &branch_name).ok();
        let history = forge_core::git::get_history_with_options(
            repo,
            history_limit,
            history_all_branches,
            history_selected_branches,
        )
        .map(|list| {
            let graph_rows = compute_commit_graph(&list);
            list.into_iter()
                .zip(graph_rows)
                .map(|(info, graph)| HistoryRow { info, graph })
                .collect()
        })
        .unwrap_or_default();
        let account_overview = account_manager.list_overview(Some(repo));

        let files_ref = status.as_ref().map(|s| s.files.as_slice()).unwrap_or(&[]);
        let target_file = if let Some(sel) = current_selected_file {
            if files_ref.iter().any(|f| f.path == sel) {
                Some(sel)
            } else {
                files_ref.first().map(|f| f.path.clone())
            }
        } else {
            files_ref.first().map(|f| f.path.clone())
        };

        let mut diff_raw = None;
        let mut is_image = false;
        let mut image_old = None;
        let mut image_new = None;
        if let Some(ref fp) = target_file {
            let staged = files_ref
                .iter()
                .find(|f| f.path == *fp)
                .map(|f| f.staged)
                .unwrap_or(false);
            is_image = forge_core::git::is_image_path(fp);
            if is_image {
                if let Ok(raw_img) = forge_core::git::get_working_image_bytes(repo, fp, staged) {
                    let ext = raw_img.extension;
                    image_old = raw_img
                        .old_bytes
                        .as_deref()
                        .and_then(|b| crate::utils::decode_image_bytes(b, &ext));
                    image_new = raw_img
                        .new_bytes
                        .as_deref()
                        .and_then(|b| crate::utils::decode_image_bytes(b, &ext));
                }
            }
            diff_raw = forge_core::git::get_file_diff(repo, fp, staged, ignore_whitespace).ok();
        }

        RepoRefreshSnapshot {
            repo_path: repo.to_string(),
            status,
            branches,
            stashes,
            tags,
            remotes,
            hooks,
            repo_config,
            ahead_behind,
            history,
            selected_file: target_file,
            diff_raw,
            image_old,
            image_new,
            is_image,
            account_overview,
        }
    }

    pub fn refresh_repo(&mut self) {
        if self.ui_waker.is_some() {
            self.refresh_repo_async();
        } else {
            self.refresh_repo_sync();
        }
    }

    pub fn refresh_repo_sync(&mut self) {
        let selected_filter = if self.history_all_branches || self.history_selected_branches.is_empty() {
            None
        } else {
            Some(self.history_selected_branches.clone())
        };
        let snap = Self::build_repo_snapshot(
            &self.repo_path,
            self.history_limit,
            self.history_all_branches,
            selected_filter,
            self.selected_file.clone(),
            self.ignore_whitespace,
            &self.account_manager,
        );
        self.apply_repo_snapshot(snap);
    }

    pub fn refresh_repo_async(&mut self) {
        self.repo_refresh_gen = self.repo_refresh_gen.wrapping_add(1);
        let generation = self.repo_refresh_gen;
        let repo = self.repo_path.clone();
        let history_limit = self.history_limit;
        let history_all_branches = self.history_all_branches;
        let selected_filter = if self.history_all_branches || self.history_selected_branches.is_empty() {
            None
        } else {
            Some(self.history_selected_branches.clone())
        };
        let current_selected_file = self.selected_file.clone();
        let ignore_whitespace = self.ignore_whitespace;
        let mgr = self.account_manager.clone();
        let tx = self.bg_tx.clone();
        let waker = self.ui_waker.clone();

        std::thread::spawn(move || {
            let snap = Self::build_repo_snapshot(
                &repo,
                history_limit,
                history_all_branches,
                selected_filter,
                current_selected_file,
                ignore_whitespace,
                &mgr,
            );
            let _ = tx.send(BgTaskMsg::RepoRefreshed {
                generation,
                snapshot: Box::new(snap),
            });
            if let Some(w) = waker {
                w();
            }
        });
    }

    pub fn try_open_startup_repo(&mut self, path: &str) {
        if forge_core::git::inspect(path).is_ok() {
            let resolved = std::fs::canonicalize(path)
                .map(|p| p.to_string_lossy().to_string())
                .unwrap_or_else(|_| path.to_string());
            let clean = resolved.strip_prefix(r"\\?\").unwrap_or(&resolved).to_string();
            self.pending_init_repo = None;
            self.repo_path = clean.clone();
            if let Some(name) = std::path::Path::new(&clean).file_name().and_then(|n| n.to_str()) {
                self.repo_name = name.to_string();
            }
            self.prefs.recent_repos.retain(|p| p != &clean);
            self.prefs.recent_repos.insert(0, clean.clone());
            self.prefs.recent_repos.truncate(15);
            self.persist_prefs();
            self.check_runs_map.clear();
            self.ci_rate_limited = false;
            self.unpushed_tags.clear();
            self.pending_local_tags.clear();
            self.unpushed_tags_busy = false;
            self.warn_remaining_tags_after_push = false;
            self.need_unpushed_tags_check = true;
            self.refresh_repo();
            self.refresh_recent_repo_summaries_async();
            let msg = self.i18n.t_with(self.locale, "statusMsg.openedRepo", &[("repo", &self.repo_name)]);
            self.set_status(msg, false);
        } else {
            self.repo_status = None;
            self.repo_hooks = None;
            self.hosting_web_url = None;
            self.check_runs_map.clear();
            self.ci_rate_limited = false;
            self.unpushed_tags.clear();
            self.pending_local_tags.clear();
            self.unpushed_tags_busy = false;
            self.warn_remaining_tags_after_push = false;
            self.need_unpushed_tags_check = false;
            self.files.clear();
            self.branches.clear();
            self.branch_infos.clear();
            self.stashes.clear();
            self.tags.clear();
            self.remotes.clear();
            self.remote_infos.clear();
            self.commits.clear();
            self.diff_lines.clear();
            self.selected_file = None;
            self.selected_commit_sha = None;
            self.commit_detail = None;
            self.commit_files.clear();
            let msg = self.i18n.t(self.locale, "statusMsg.readyNoRepo").to_string();
            self.set_passive_status(msg);
        }
    }

    pub fn select_file(&mut self, path: &str) {
        self.selected_file = Some(path.to_string());
        self.selected_hunk = None;
        self.selected_diff_lines.clear();
        self.diff_full_loaded = false;
        self.is_binary_diff = false;
        self.svg_code_mode = false;
        let lower = path.to_lowercase();
        let staged = self
            .files
            .iter()
            .find(|f| f.path == path)
            .map(|f| f.staged)
            .unwrap_or(false);
        self.is_image_diff = forge_core::git::is_image_path(path);
        self.image_diff_old = None;
        self.image_diff_new = None;
        if self.is_image_diff {
            if let Ok(raw_img) = forge_core::git::get_working_image_bytes(&self.repo_path, path, staged) {
                let ext = raw_img.extension;
                self.image_diff_old = raw_img
                    .old_bytes
                    .as_deref()
                    .and_then(|b| crate::utils::decode_image_bytes(b, &ext));
                self.image_diff_new = raw_img
                    .new_bytes
                    .as_deref()
                    .and_then(|b| crate::utils::decode_image_bytes(b, &ext));
            }
            if lower.ends_with(".svg")
                && self.image_diff_old.is_none()
                && self.image_diff_new.is_none()
            {
                self.svg_code_mode = true;
            }
        }
        self.load_file_diff(path);
    }

    pub fn load_file_diff(&mut self, path: &str) {
        self.selected_diff_lines.clear();
        let staged = self
            .files
            .iter()
            .find(|f| f.path == path)
            .map(|f| f.staged)
            .unwrap_or(false);
        match forge_core::git::get_file_diff(&self.repo_path, path, staged, self.ignore_whitespace) {
            Ok(raw) => {
                self.is_binary_diff = !self.is_image_diff
                    && ((raw.contains("Binary files ") && raw.contains(" differ"))
                        || raw.starts_with("GIT binary patch"));
                let parsed = parse_unified_diff(&raw);
                let mut ins = 0;
                let mut del = 0;
                for l in &parsed {
                    match l.kind {
                        DiffLineKind::Added => ins += 1,
                        DiffLineKind::Removed => del += 1,
                        _ => {}
                    }
                }
                self.diff_insertions = ins;
                self.diff_deletions = del;
                self.diff_lines = parsed;
                self.diff_revision = self.diff_revision.wrapping_add(1);
            }
            Err(e) => {
                self.is_binary_diff = false;
                self.diff_lines.clear();
                self.diff_insertions = 0;
                self.diff_deletions = 0;
                self.diff_revision = self.diff_revision.wrapping_add(1);
                let msg = self.i18n.t_with(self.locale, "statusMsg.diffError", &[("error", &e)]);
                self.set_status(msg, true);
            }
        }
    }

    pub fn select_commit(&mut self, sha: &str) {
        self.selected_commit_sha = Some(sha.to_string());
        self.selected_commit_file = None;
        self.commit_file_diff.clear();
        self.commit_diff_full_loaded = false;
        self.commit_svg_code_mode = false;
        self.commit_is_image_diff = false;
        self.commit_image_old = None;
        self.commit_image_new = None;
        self.commit_diff_revision = self.commit_diff_revision.wrapping_add(1);
        self.commit_detail_gen = self.commit_detail_gen.wrapping_add(1);
        let generation = self.commit_detail_gen;

        if self.ui_waker.is_some() {
            let repo = self.repo_path.clone();
            let sha_s = sha.to_string();
            let ignore_ws = self.ignore_whitespace;
            let tx = self.bg_tx.clone();
            let waker = self.ui_waker.clone();
            std::thread::spawn(move || {
                let detail = forge_core::git::get_commit_detail(&repo, &sha_s);
                let (first_file, first_diff, first_is_image, first_image_old, first_image_new) = match &detail {
                    Ok(d) => {
                        if let Some(first_cf) = d.files.first() {
                            let first = first_cf.path.clone();
                            let old_p = first_cf.old_path.as_deref();
                            let is_img = forge_core::git::is_image_path(&first);
                            let (img_old, img_new) = if is_img {
                                load_commit_decoded_images(&repo, &sha_s, &first, old_p)
                            } else {
                                (None, None)
                            };
                            let parsed = forge_core::git::get_commit_file_diff(
                                &repo,
                                &sha_s,
                                &first,
                                old_p,
                                ignore_ws,
                            )
                            .ok()
                            .map(|raw| parse_unified_diff(&raw));
                            (Some(first), parsed, is_img, img_old, img_new)
                        } else {
                            (None, None, false, None, None)
                        }
                    }
                    Err(_) => (None, None, false, None, None),
                };
                let _ = tx.send(BgTaskMsg::CommitDetailLoaded {
                    generation,
                    sha: sha_s,
                    detail,
                    first_file,
                    first_diff,
                    first_is_image,
                    first_image_old,
                    first_image_new,
                });
                if let Some(w) = waker {
                    w();
                }
            });
            return;
        }

        match forge_core::git::get_commit_detail(&self.repo_path, sha) {
            Ok(detail) => {
                self.commit_files = detail.files.iter().map(|f| f.path.clone()).collect();
                if let Some(first_cf) = detail.files.first().cloned() {
                    let first = first_cf.path.clone();
                    let old_p = first_cf.old_path.as_deref();
                    self.selected_commit_file = Some(first.clone());
                    let is_img = forge_core::git::is_image_path(&first);
                    self.commit_is_image_diff = is_img;
                    if is_img {
                        let (io, in_) = load_commit_decoded_images(&self.repo_path, sha, &first, old_p);
                        self.commit_image_old = io;
                        self.commit_image_new = in_;
                        if first.to_ascii_lowercase().ends_with(".svg")
                            && self.commit_image_old.is_none()
                            && self.commit_image_new.is_none()
                        {
                            self.commit_svg_code_mode = true;
                        }
                    }
                    if let Ok(raw) = forge_core::git::get_commit_file_diff(
                        &self.repo_path,
                        sha,
                        &first,
                        old_p,
                        self.ignore_whitespace,
                    ) {
                        self.commit_file_diff = parse_unified_diff(&raw);
                    }
                }
                self.commit_detail = Some(detail);
                self.commit_diff_revision = self.commit_diff_revision.wrapping_add(1);
            }
            Err(e) => {
                self.commit_files.clear();
                self.commit_detail = None;
                let msg = self.i18n.t_with(self.locale, "statusMsg.commitDetailError", &[("error", &e)]);
                self.set_status(msg, true);
            }
        }
    }

    pub fn select_commit_file(&mut self, sha: &str, file: &str) {
        self.selected_commit_file = Some(file.to_string());
        self.commit_diff_full_loaded = false;
        self.commit_svg_code_mode = false;
        let is_img = forge_core::git::is_image_path(file);
        self.commit_is_image_diff = is_img;
        self.commit_image_old = None;
        self.commit_image_new = None;
        let old_path = self
            .commit_detail
            .as_ref()
            .and_then(|d| d.files.iter().find(|f| f.path == file))
            .and_then(|f| f.old_path.clone());
        self.commit_detail_gen = self.commit_detail_gen.wrapping_add(1);
        let generation = self.commit_detail_gen;

        if self.ui_waker.is_some() {
            let repo = self.repo_path.clone();
            let sha_s = sha.to_string();
            let file_s = file.to_string();
            let ignore_ws = self.ignore_whitespace;
            let tx = self.bg_tx.clone();
            let waker = self.ui_waker.clone();
            std::thread::spawn(move || {
                let (img_old, img_new) = if is_img {
                    load_commit_decoded_images(&repo, &sha_s, &file_s, old_path.as_deref())
                } else {
                    (None, None)
                };
                let diff = forge_core::git::get_commit_file_diff(
                    &repo,
                    &sha_s,
                    &file_s,
                    old_path.as_deref(),
                    ignore_ws,
                )
                .map(|raw| parse_unified_diff(&raw))
                .unwrap_or_default();
                let _ = tx.send(BgTaskMsg::CommitFileDiffLoaded {
                    generation,
                    sha: sha_s,
                    file: file_s,
                    diff,
                    is_image: is_img,
                    image_old: img_old,
                    image_new: img_new,
                });
                if let Some(w) = waker {
                    w();
                }
            });
            return;
        }

        if is_img {
            let (io, in_) = load_commit_decoded_images(&self.repo_path, sha, file, old_path.as_deref());
            self.commit_image_old = io;
            self.commit_image_new = in_;
            if file.to_ascii_lowercase().ends_with(".svg")
                && self.commit_image_old.is_none()
                && self.commit_image_new.is_none()
            {
                self.commit_svg_code_mode = true;
            }
        }
        if let Ok(raw) = forge_core::git::get_commit_file_diff(
            &self.repo_path,
            sha,
            file,
            old_path.as_deref(),
            self.ignore_whitespace,
        ) {
            self.commit_file_diff = parse_unified_diff(&raw);
            self.commit_diff_revision = self.commit_diff_revision.wrapping_add(1);
        }
    }

    pub fn switch_branch(&mut self, branch: &str) {
        if branch == self.current_branch {
            return;
        }
        match forge_core::git::switch_branch(&self.repo_path, branch, None) {
            Ok(_) => {
                self.current_branch = branch.to_string();
                self.refresh_repo();
                let msg = self.i18n.t_with(self.locale, "statusMsg.switchedBranch", &[("branch", branch)]);
                self.set_status(msg, false);
            }
            Err(e) => {
                let lower = e.to_lowercase();
                if lower.contains("local changes")
                    || lower.contains("overwritten")
                    || lower.contains("dirty")
                    || lower.contains("conflict")
                    || lower.contains("uncommitted")
                {
                    self.open_branch_switch_carry(branch, Some(e));
                } else {
                    let msg = self.i18n.t_with(self.locale, "statusMsg.switchBranchFailed", &[("error", &e)]);
                    self.set_status(msg, true);
                }
            }
        }
    }

    pub fn open_branch_switch_carry(&mut self, target: &str, err: Option<String>) {
        self.branch_switch_target = target.to_string();
        set_text_edit(&mut self.modal_input_1_edit, target);
        self.branch_switch_preview =
            forge_core::git::preview_branch_switch(&self.repo_path, target).ok();
        self.branch_carry_conflict = false;
        self.branch_carry_stash_ref = None;
        self.modal_option = 0;
        self.modal_error = err;
        self.active_modal = Some(ModalKind::BranchSwitchCarry);
    }

    pub fn tokens(&self) -> ForgeTokens {
        ForgeTokens::for_theme(self.skin, self.theme_mode)
    }

    pub fn set_dropdown_anchor(&mut self, id: DropdownId, r: [f32; 4]) {
        if let Some(prev) = self.dropdown_anchors.get(&id) {
            if (prev.x - r[0]).abs() <= 0.5
                && (prev.y - r[1]).abs() <= 0.5
                && (prev.w - r[2]).abs() <= 0.5
                && (prev.h - r[3]).abs() <= 0.5
            {
                return;
            }
        }
        self.dropdown_anchors.insert(
            id,
            AnchorRect {
                x: r[0],
                y: r[1],
                w: r[2],
                h: r[3],
            },
        );
    }

    pub fn set_dropdown_size(&mut self, id: DropdownId, w: f32, h: f32) {
        if let Some(prev) = self.dropdown_menu_sizes.get(&id) {
            if (prev[0] - w).abs() <= 0.5 && (prev[1] - h).abs() <= 0.5 {
                return;
            }
        }
        self.dropdown_menu_sizes.insert(id, [w, h]);
    }

    pub fn toggle_dropdown(&mut self, id: DropdownId) {
        if self.open_dropdown == Some(id) {
            self.open_dropdown = None;
        } else {
            self.open_dropdown = Some(id);
            self.dropdown_highlight = 0;
            set_text_edit(&mut self.dropdown_search_edit, "");
        }
    }

    pub fn close_overlays(&mut self) -> bool {
        if self.open_dropdown.is_some() {
            self.open_dropdown = None;
            return true;
        }
        if self.context_menu.open {
            self.context_menu.open = false;
            return true;
        }
        if self.command_palette_open {
            self.command_palette_open = false;
            return true;
        }
        if self.terminal_open && self.terminal_search_open {
            self.terminal_search_open = false;
            set_text_edit(&mut self.terminal_search_edit, "");
            return true;
        }
        if self.terminal_open && self.terminal_maximized {
            self.terminal_maximized = false;
            return true;
        }
        if self.active_modal.is_some() {
            self.active_modal = None;
            self.modal_error = None;
            return true;
        }
        if self.active_view == ActiveView::History && self.selected_commit_sha.is_some() {
            self.selected_commit_sha = None;
            self.commit_detail = None;
            return true;
        }
        false
    }

    fn extract_hunk_at(&self, header_idx: usize) -> Option<(String, Vec<String>)> {
        let header = self.diff_lines.get(header_idx)?;
        if header.kind != DiffLineKind::Header {
            return None;
        }
        let mut lines = Vec::new();
        for line in self.diff_lines.iter().skip(header_idx + 1) {
            if line.kind == DiffLineKind::Header {
                break;
            }
            let prefix = match line.kind {
                DiffLineKind::Added => "+",
                DiffLineKind::Removed => "-",
                DiffLineKind::Context => " ",
                DiffLineKind::Header => "@",
            };
            lines.push(format!("{prefix}{}", line.content));
        }
        Some((header.content.clone(), lines))
    }

    pub fn stage_hunk_at(&mut self, h_idx: usize) {
        self.selected_hunk = Some(h_idx);
        self.stage_selected_hunk();
    }

    pub fn unstage_hunk_at(&mut self, h_idx: usize) {
        self.selected_hunk = Some(h_idx);
        self.unstage_selected_hunk();
    }

    pub fn discard_hunk_at(&mut self, h_idx: usize) {
        self.selected_hunk = Some(h_idx);
        self.discard_selected_hunk();
    }

    pub fn stage_selected_hunk(&mut self) {
        let (Some(file), Some(h_idx)) = (self.selected_file.clone(), self.selected_hunk) else {
            let msg = self.i18n.t(self.locale, "statusMsg.selectHunkFirst").to_string();
            self.set_status(msg, false);
            return;
        };
        let Some((header, lines)) = self.extract_hunk_at(h_idx) else {
            return;
        };
        let patch = forge_core::git::build_hunk_patch(&file, &header, &lines);
        match forge_core::git::stage_hunk_patch(&self.repo_path, &patch) {
            Ok(()) => {
                self.refresh_repo();
                self.load_file_diff(&file);
                let idx_s = h_idx.to_string();
                let msg = self.i18n.t_with(self.locale, "statusMsg.stagedHunk", &[("index", &idx_s)]);
                self.set_status(msg, false);
            }
            Err(e) => {
                let msg = self.i18n.t_with(self.locale, "statusMsg.stageHunkFailed", &[("error", &e)]);
                self.set_status(msg, true);
            }
        }
    }

    pub fn unstage_selected_hunk(&mut self) {
        let (Some(file), Some(h_idx)) = (self.selected_file.clone(), self.selected_hunk) else {
            let msg = self.i18n.t(self.locale, "statusMsg.selectHunkFirst").to_string();
            self.set_status(msg, false);
            return;
        };
        let Some((header, lines)) = self.extract_hunk_at(h_idx) else {
            return;
        };
        let patch = forge_core::git::build_hunk_patch(&file, &header, &lines);
        match forge_core::git::unstage_hunk_patch(&self.repo_path, &patch) {
            Ok(()) => {
                self.refresh_repo();
                self.load_file_diff(&file);
                let idx_s = h_idx.to_string();
                let msg = self.i18n.t_with(self.locale, "statusMsg.unstagedHunk", &[("index", &idx_s)]);
                self.set_status(msg, false);
            }
            Err(e) => {
                let msg = self.i18n.t_with(self.locale, "statusMsg.unstageHunkFailed", &[("error", &e)]);
                self.set_status(msg, true);
            }
        }
    }

    pub fn discard_selected_hunk(&mut self) {
        let (Some(file), Some(h_idx)) = (self.selected_file.clone(), self.selected_hunk) else {
            let msg = self.i18n.t(self.locale, "statusMsg.selectHunkFirst").to_string();
            self.set_status(msg, false);
            return;
        };
        let Some((header, lines)) = self.extract_hunk_at(h_idx) else {
            return;
        };
        let patch = forge_core::git::build_hunk_patch(&file, &header, &lines);
        match forge_core::git::discard_hunk_patch(&self.repo_path, &patch) {
            Ok(()) => {
                self.refresh_repo();
                self.load_file_diff(&file);
                let idx_s = h_idx.to_string();
                let msg = self.i18n.t_with(self.locale, "statusMsg.discardedHunk", &[("index", &idx_s)]);
                self.set_status(msg, false);
            }
            Err(e) => {
                let msg = self.i18n.t_with(self.locale, "statusMsg.discardHunkFailed", &[("error", &e)]);
                self.set_status(msg, true);
            }
        }
    }

    pub fn stage_single_line(&mut self, line_idx: usize) {
        let Some(file) = self.selected_file.clone() else {
            return;
        };
        let Some(line) = self.diff_lines.get(line_idx) else {
            return;
        };
        if line.kind != DiffLineKind::Added && line.kind != DiffLineKind::Removed {
            return;
        }
        let header = self.diff_lines[..=line_idx]
            .iter()
            .rev()
            .find(|l| l.kind == DiffLineKind::Header)
            .map(|l| l.content.clone())
            .unwrap_or_else(|| "@@ -1,1 +1,1 @@".to_string());
        let prefix = if line.kind == DiffLineKind::Added { "+" } else { "-" };
        let single = vec![format!("{prefix}{}", line.content)];
        let is_staged = self.files.iter().find(|f| f.path == file).map(|f| f.staged).unwrap_or(false);
        let patch = forge_core::git::build_hunk_patch(&file, &header, &single);
        let res = if is_staged {
            forge_core::git::unstage_hunk_patch(&self.repo_path, &patch)
        } else {
            forge_core::git::stage_hunk_patch(&self.repo_path, &patch)
        };
        match res {
            Ok(()) => {
                self.refresh_repo();
                self.load_file_diff(&file);
                let idx_s = line_idx.to_string();
                let key = if is_staged { "statusMsg.unstagedLine" } else { "statusMsg.stagedLine" };
                let msg = self.i18n.t_with(self.locale, key, &[("index", &idx_s)]);
                self.set_status(msg, false);
            }
            Err(e) => {
                let msg = self.i18n.t_with(self.locale, "statusMsg.linePatchFailed", &[("error", &e)]);
                self.set_status(msg, true);
            }
        }
    }

    pub fn apply_selected_diff_lines(&mut self, discard: bool) {
        let Some(file) = self.selected_file.clone() else {
            return;
        };
        if self.selected_diff_lines.is_empty() {
            return;
        }
        let is_staged = self
            .files
            .iter()
            .find(|f| f.path == file)
            .map(|f| f.staged)
            .unwrap_or(false);
        if discard && is_staged {
            return;
        }

        // Partition diff_lines into hunks and collect 0-based within-hunk selected indices.
        let mut hunks: Vec<(String, Vec<String>, Vec<usize>)> = Vec::new();
        let mut cur_header: Option<String> = None;
        let mut cur_lines: Vec<String> = Vec::new();
        let mut cur_sel: Vec<usize> = Vec::new();

        for (idx, line) in self.diff_lines.iter().enumerate() {
            if line.kind == DiffLineKind::Header {
                if let Some(h) = cur_header.take() {
                    if !cur_sel.is_empty() {
                        hunks.push((h, std::mem::take(&mut cur_lines), std::mem::take(&mut cur_sel)));
                    } else {
                        cur_lines.clear();
                    }
                }
                cur_header = Some(line.content.clone());
                continue;
            }
            if cur_header.is_some() {
                let within_idx = cur_lines.len();
                let prefix = match line.kind {
                    DiffLineKind::Added => '+',
                    DiffLineKind::Removed => '-',
                    DiffLineKind::Context => ' ',
                    DiffLineKind::Header => unreachable!(),
                };
                cur_lines.push(format!("{prefix}{}", line.content));
                if self.selected_diff_lines.contains(&idx)
                    && matches!(line.kind, DiffLineKind::Added | DiffLineKind::Removed)
                {
                    cur_sel.push(within_idx);
                }
            }
        }
        if let Some(h) = cur_header {
            if !cur_sel.is_empty() {
                hunks.push((h, cur_lines, cur_sel));
            }
        }

        let mut last_err: Option<String> = None;
        let mut applied = 0usize;
        for (header, lines, sel_indices) in hunks {
            let patch = forge_core::git::build_hunk_patch(&file, &header, &lines);
            let res = if discard {
                forge_core::git::discard_lines(&self.repo_path, &patch, &sel_indices)
            } else {
                forge_core::git::stage_lines(&self.repo_path, &patch, sel_indices, is_staged)
            };
            match res {
                Ok(()) => applied += 1,
                Err(e) => last_err = Some(e),
            }
        }

        self.selected_diff_lines.clear();
        self.refresh_repo();
        self.load_file_diff(&file);
        if let Some(err) = last_err {
            self.set_status(err, true);
        } else if applied > 0 {
            let key = if discard {
                "diff.linesDiscarded"
            } else if is_staged {
                "app.status.linesUnstaged"
            } else {
                "app.status.linesStaged"
            };
            let msg = self.i18n.t(self.locale, key).to_string();
            self.set_status(msg, false);
        }
    }

    pub fn toggle_stage(&mut self, path: &str) {
        let is_staged = self
            .files
            .iter()
            .find(|f| f.path == path)
            .map(|f| f.staged)
            .unwrap_or(false);
        let res = if is_staged {
            forge_core::git::unstage_file(&self.repo_path, path)
        } else {
            forge_core::git::stage_file(&self.repo_path, path)
        };
        match res {
            Ok(()) => {
                self.refresh_repo();
                let key = if is_staged { "statusMsg.unstagedFile" } else { "statusMsg.stagedFile" };
                let msg = self.i18n.t_with(self.locale, key, &[("path", path)]);
                self.set_status(msg, false);
            }
            Err(e) => {
                let msg = self.i18n.t_with(self.locale, "statusMsg.stageError", &[("error", &e)]);
                self.set_status(msg, true);
            }
        }
    }

    pub fn stage_all(&mut self) {
        match forge_core::git::stage_all(&self.repo_path) {
            Ok(()) => {
                self.refresh_repo();
                let msg = self.i18n.t(self.locale, "statusMsg.stagedAll").to_string();
                self.set_status(msg, false);
            }
            Err(e) => {
                let msg = self.i18n.t_with(self.locale, "statusMsg.stageAllError", &[("error", &e)]);
                self.set_status(msg, true);
            }
        }
    }

    pub fn unstage_all(&mut self) {
        match forge_core::git::unstage_all(&self.repo_path) {
            Ok(()) => {
                self.refresh_repo();
                let msg = self.i18n.t(self.locale, "statusMsg.unstagedAll").to_string();
                self.set_status(msg, false);
            }
            Err(e) => {
                let msg = self.i18n.t_with(self.locale, "statusMsg.unstageAllError", &[("error", &e)]);
                self.set_status(msg, true);
            }
        }
    }

    pub fn commit_staged(&mut self) {
        let staged_count = self.files.iter().filter(|f| f.staged).count();
        if staged_count == 0 && !self.amend_mode {
            let msg = self.i18n.t(self.locale, "statusMsg.noStagedFiles").to_string();
            self.set_status(msg, true);
            return;
        }
        let summary_raw = self.commit_summary_edit.text.trim().to_string();
        if summary_raw.is_empty() && !self.amend_mode {
            let msg = self.i18n.t(self.locale, "app.status.commitSummaryRequired").to_string();
            self.set_status(msg, true);
            return;
        }

        let prefix = if self.show_conventional_form && !self.conventional_type.is_empty() {
            let scope = self.conventional_scope_edit.text.trim();
            let bang = if self.conventional_breaking { "!" } else { "" };
            if scope.is_empty() {
                format!("{}{bang}: ", self.conventional_type)
            } else {
                format!("{}({scope}){bang}: ", self.conventional_type)
            }
        } else {
            String::new()
        };

        let full_summary = if summary_raw.is_empty() && self.amend_mode {
            String::new()
        } else {
            format!("{prefix}{summary_raw}")
        };

        let mut body_parts = Vec::new();
        let body_text = self.commit_body_edit.text.trim().to_string();
        if !body_text.is_empty() {
            body_parts.push(body_text);
        }
        if self.show_co_author {
            let cname = self.co_author_name_edit.text.trim();
            let cemail = self.co_author_email_edit.text.trim();
            if !cname.is_empty() && !cemail.is_empty() {
                body_parts.push(format!("Co-authored-by: {cname} <{cemail}>"));
            }
        }
        let body_joined = body_parts.join("\n\n");
        let body = if body_joined.is_empty() {
            None
        } else {
            Some(body_joined.as_str())
        };

        match forge_core::git::commit(&self.repo_path, &full_summary, body, self.amend_mode) {
            Ok(_) => {
                set_text_edit(&mut self.commit_summary_edit, "");
                set_text_edit(&mut self.commit_body_edit, "");
                self.draft_before_amend = None;
                self.amend_mode = false;
                self.refresh_repo();
                let count_s = staged_count.to_string();
                let msg = self.i18n.t_with(self.locale, "statusMsg.committedFiles", &[("count", &count_s)]);
                self.set_status(msg, false);
            }
            Err(e) => {
                let msg = self.i18n.t_with(self.locale, "statusMsg.commitError", &[("error", &e)]);
                self.set_status(msg, true);
            }
        }
    }

    pub fn undo_last_commit(&mut self) {
        match forge_core::git::undo_last_commit(&self.repo_path) {
            Ok(msg) => {
                self.refresh_repo();
                self.set_status(msg, false);
            }
            Err(e) => self.set_status(e, true),
        }
    }

    pub fn run_terminal_sample(&mut self, cmd: &str) {
        let waker = self.ui_waker.clone();
        self.run_terminal_cmd_async(cmd, waker);
    }

    pub fn active_terminal_tab(&self) -> Option<&TerminalTabState> {
        self.terminal_tabs.get(self.active_terminal_idx)
    }

    pub fn active_terminal_tab_mut(&mut self) -> Option<&mut TerminalTabState> {
        self.terminal_tabs.get_mut(self.active_terminal_idx)
    }

    pub fn refresh_shell_profiles(&mut self) {
        self.terminal_cached_profiles = resolve_shell_profiles(&self.terminal_settings);
        if let Some(def) = self.terminal_cached_profiles.iter().find(|p| p.is_default) {
            self.terminal_shell = def.id.clone();
        }
    }

    pub fn refresh_shell_profiles_if_needed(&mut self) {
        if self.terminal_cached_profiles.is_empty() {
            self.refresh_shell_profiles();
        }
    }

    /// Zero-I/O profile lookup strictly from `terminal_cached_profiles`.
    /// Safe to call inside `view()` and hot keyboard/render paths.
    pub fn cached_profile(&self, requested_id: Option<&str>) -> ShellProfile {
        if let Some(id) = requested_id {
            if let Some(found) = self.terminal_cached_profiles.iter().find(|p| p.id == id) {
                return found.clone();
            }
        }
        if let Some(ref pref) = self.terminal_settings.default_shell_id {
            if let Some(found) = self.terminal_cached_profiles.iter().find(|p| &p.id == pref) {
                return found.clone();
            }
        }
        if let Some(def) = self.terminal_cached_profiles.iter().find(|p| p.is_default) {
            return def.clone();
        }
        if let Some(first) = self.terminal_cached_profiles.first() {
            return first.clone();
        }
        ShellProfile {
            id: "default".into(),
            label: if cfg!(windows) {
                "PowerShell".into()
            } else {
                "Shell".into()
            },
            path: if cfg!(windows) {
                "powershell.exe".into()
            } else {
                "/bin/sh".into()
            },
            args: Vec::new(),
            env: std::collections::BTreeMap::new(),
            icon_kind: ShellIconKind::Terminal,
            font_family: None,
            is_default: true,
            is_custom: false,
        }
    }

    pub fn available_shell_profiles(&self) -> &[ShellProfile] {
        &self.terminal_cached_profiles
    }

    pub fn next_terminal_seq(&mut self) -> u64 {
        let id = self.terminal_next_seq;
        self.terminal_next_seq = self.terminal_next_seq.wrapping_add(1);
        id
    }

    pub fn active_terminal_pane_id(&self) -> Option<String> {
        self.active_terminal_tab()
            .map(|t| t.focused_pane_id.clone())
    }

    pub fn spawn_terminal_pane(
        &mut self,
        pane_id: String,
        profile_id: Option<&str>,
        cwd_override: Option<String>,
    ) {
        if self.terminal_cached_profiles.is_empty() {
            self.refresh_shell_profiles();
        }
        let profile = self.cached_profile(profile_id);
        let cwd = cwd_override
            .filter(|c| !c.is_empty() && c != ".")
            .or_else(|| {
                (!self.repo_path.is_empty() && self.repo_path != ".")
                    .then(|| self.repo_path.clone())
            })
            .unwrap_or_else(|| {
                std::env::current_dir()
                    .map(|p| p.to_string_lossy().to_string())
                    .unwrap_or_else(|_| ".".into())
            });

        let pane = TerminalPaneState {
            id: pane_id.clone(),
            shell_profile_id: profile.id.clone(),
            shell_label: profile.label.clone(),
            icon_kind: profile.icon_kind,
            cwd: cwd.clone(),
            title: profile.label.clone(),
            running: true,
            exit_code: None,
            cols: 96,
            rows: 16,
            hovered_link: None,
        };
        self.terminal_panes.insert(pane_id.clone(), pane);

        let tx = self.terminal_pty_tx.clone();
        let waker = self.ui_waker.clone();
        let (fwd_tx, fwd_rx) = std::sync::mpsc::channel::<TerminalEvent>();
        let tx_fwd = tx.clone();
        let waker_fwd = waker.clone();
        std::thread::spawn(move || {
            while let Ok(ev) = fwd_rx.recv() {
                let is_exit = matches!(ev, TerminalEvent::Exited { .. });
                let _ = tx_fwd.send(ev);
                if let Some(ref w) = waker_fwd {
                    w();
                }
                if is_exit {
                    break;
                }
            }
        });

        let scrollback = self.terminal_settings.scrollback_lines.clamp(1000, 50_000);
        let mgr = Arc::clone(&self.terminal_manager);
        let pid_bg = pane_id;
        std::thread::spawn(move || {
            match mgr.spawn_session(&pid_bg, &profile, &cwd, 96, 16, scrollback, fwd_tx) {
                Ok(()) => {
                    let _ = tx.send(TerminalEvent::Wake { session_id: pid_bg });
                }
                Err(_) => {
                    let _ = tx.send(TerminalEvent::Exited {
                        session_id: pid_bg,
                        exit_code: -1,
                    });
                }
            }
            if let Some(ref w) = waker {
                w();
            }
        });
        self.terminal_revision = self.terminal_revision.wrapping_add(1);
    }

    pub fn ensure_active_terminal_started(&mut self) {
        if self.terminal_tabs.is_empty() {
            self.add_terminal_tab_with_profile(None);
            return;
        }
        let pane_id = self.terminal_tabs[self.active_terminal_idx].focused_pane_id.clone();
        if !self.terminal_manager.has_session(&pane_id) {
            let requested = self.terminal_tabs[self.active_terminal_idx].shell_kind.clone();
            let req_opt = if requested.is_empty() {
                None
            } else {
                Some(requested.as_str())
            };
            self.spawn_terminal_pane(pane_id, req_opt, None);
        }
    }

    pub fn add_terminal_tab(&mut self) {
        self.add_terminal_tab_with_profile(None);
    }

    pub fn add_terminal_tab_with_profile(&mut self, profile_id: Option<&str>) {
        self.refresh_shell_profiles_if_needed();
        let seq = self.next_terminal_seq();
        let tab_id = format!("term-{seq}");
        let pane_id = format!("pane-{seq}");
        let profile = self.cached_profile(profile_id);
        let cwd = if !self.repo_path.is_empty() && self.repo_path != "." {
            self.repo_path.clone()
        } else {
            std::env::current_dir()
                .map(|p| p.to_string_lossy().to_string())
                .unwrap_or_else(|_| ".".into())
        };
        self.terminal_tabs.push(TerminalTabState {
            id: tab_id,
            title: profile.label.clone(),
            custom_title: None,
            cwd: cwd.clone(),
            running: true,
            active_cmd: String::new(),
            lines: Vec::new(),
            cmd_history: Vec::new(),
            history_idx: -1,
            exit_code: None,
            shell_kind: profile.id.clone(),
            root: TerminalPaneNode::leaf(pane_id.clone()),
            focused_pane_id: pane_id.clone(),
        });
        self.active_terminal_idx = self.terminal_tabs.len() - 1;
        self.terminal_focused = true;
        self.spawn_terminal_pane(pane_id, Some(&profile.id), Some(cwd));
    }

    pub fn split_active_terminal_pane(&mut self, direction: SplitDirection) {
        let Some(tab) = self.terminal_tabs.get(self.active_terminal_idx) else {
            return;
        };
        let target_pane = tab.focused_pane_id.clone();
        let inherited_profile = self
            .terminal_panes
            .get(&target_pane)
            .map(|p| p.shell_profile_id.clone());
        let inherited_cwd = self
            .terminal_panes
            .get(&target_pane)
            .map(|p| p.cwd.clone());

        let seq = self.next_terminal_seq();
        let new_pane_id = format!("pane-{seq}");
        if let Some(tab_mut) = self.terminal_tabs.get_mut(self.active_terminal_idx) {
            if tab_mut.root.split_leaf(&target_pane, &new_pane_id, direction) {
                tab_mut.focused_pane_id = new_pane_id.clone();
            }
        }
        self.terminal_focused = true;
        self.spawn_terminal_pane(
            new_pane_id,
            inherited_profile.as_deref(),
            inherited_cwd,
        );
    }

    pub fn close_terminal_pane(&mut self, pane_id: &str) {
        let _ = self.terminal_manager.kill_session(pane_id);
        self.terminal_panes.remove(pane_id);
        let tab_idx = self.active_terminal_idx;
        let should_close_tab = if let Some(tab) = self.terminal_tabs.get_mut(tab_idx) {
            let ids = tab.pane_ids();
            if ids.len() <= 1 {
                true
            } else {
                let removed = tab.root.remove_leaf(pane_id);
                if removed && tab.focused_pane_id == pane_id {
                    let remaining = tab.pane_ids();
                    if let Some(first) = remaining.first() {
                        tab.focused_pane_id = first.clone();
                    }
                }
                false
            }
        } else {
            false
        };
        if should_close_tab {
            if self.terminal_tabs.len() > 1 {
                self.close_terminal_tab(tab_idx);
            } else {
                self.terminal_open = false;
                self.terminal_focused = false;
            }
        }
        self.terminal_revision = self.terminal_revision.wrapping_add(1);
    }

    pub fn focus_terminal_pane(&mut self, pane_id: &str) {
        if let Some(tab) = self.terminal_tabs.get_mut(self.active_terminal_idx) {
            if tab.pane_ids().iter().any(|id| id == pane_id) {
                tab.focused_pane_id = pane_id.to_string();
                self.terminal_focused = true;
                self.terminal_revision = self.terminal_revision.wrapping_add(1);
            }
        }
    }

    pub fn focus_adjacent_terminal_pane(&mut self, delta: isize) {
        let Some(tab) = self.terminal_tabs.get(self.active_terminal_idx) else {
            return;
        };
        let ids = tab.pane_ids();
        if ids.len() <= 1 {
            return;
        }
        let cur = ids
            .iter()
            .position(|id| id == &tab.focused_pane_id)
            .unwrap_or(0);
        let next = ((cur as isize + delta).rem_euclid(ids.len() as isize)) as usize;
        let next_id = ids[next].clone();
        self.focus_terminal_pane(&next_id);
    }

    pub fn rename_terminal_tab(&mut self, idx: usize, new_title: String) {
        if let Some(tab) = self.terminal_tabs.get_mut(idx) {
            let trimmed = new_title.trim().to_string();
            tab.custom_title = if trimmed.is_empty() {
                None
            } else {
                Some(trimmed)
            };
        }
        self.terminal_renaming_tab = None;
        self.terminal_revision = self.terminal_revision.wrapping_add(1);
    }

    pub fn update_terminal_search(&mut self) {
        let Some(pane_id) = self.active_terminal_pane_id() else {
            return;
        };
        let query = self.terminal_search_edit.text.clone();
        let (idx, count) = self.terminal_manager.set_search(
            &pane_id,
            &query,
            self.terminal_search_case_sensitive,
        );
        self.terminal_search_match_idx = idx;
        self.terminal_search_match_count = count;
        self.terminal_revision = self.terminal_revision.wrapping_add(1);
    }

    pub fn navigate_terminal_search(&mut self, forward: bool) {
        let Some(pane_id) = self.active_terminal_pane_id() else {
            return;
        };
        let (idx, count) = self.terminal_manager.search_navigate(&pane_id, forward);
        self.terminal_search_match_idx = idx;
        self.terminal_search_match_count = count;
        self.terminal_revision = self.terminal_revision.wrapping_add(1);
    }

    pub fn set_default_shell_profile(&mut self, id: String) {
        self.terminal_settings.default_shell_id = Some(id);
        self.refresh_shell_profiles();
        self.persist_prefs();
    }

    pub fn add_custom_shell_profile(&mut self) {
        let label = self.terminal_custom_label_edit.text.trim().to_string();
        let path = self.terminal_custom_path_edit.text.trim().to_string();
        if label.is_empty() || path.is_empty() {
            let msg = self.i18n.t(self.locale, "statusMsg.profileFieldsRequired").to_string();
            self.set_status(msg, true);
            return;
        }
        let args: Vec<String> = self
            .terminal_custom_args_edit
            .text
            .split_whitespace()
            .map(|s| s.to_string())
            .collect();
        let slug = label
            .to_ascii_lowercase()
            .chars()
            .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
            .collect::<String>();
        let id = format!("custom-{slug}-{}", self.next_terminal_seq());
        self.terminal_settings.custom_profiles.push(ShellProfile {
            id,
            label,
            path: path.clone(),
            args,
            env: std::collections::BTreeMap::new(),
            icon_kind: ShellProfile::icon_for_path(&path),
            font_family: None,
            is_default: false,
            is_custom: true,
        });
        set_text_edit(&mut self.terminal_custom_label_edit, "");
        set_text_edit(&mut self.terminal_custom_path_edit, "");
        set_text_edit(&mut self.terminal_custom_args_edit, "");
        self.refresh_shell_profiles();
        self.persist_prefs();
        let msg = self.i18n.t(self.locale, "statusMsg.addedCustomShellProfile").to_string();
        self.set_status(msg, false);
    }

    pub fn remove_custom_shell_profile(&mut self, id: &str) {
        self.terminal_settings.custom_profiles.retain(|p| p.id != id);
        if self.terminal_settings.default_shell_id.as_deref() == Some(id) {
            self.terminal_settings.default_shell_id = None;
        }
        self.refresh_shell_profiles();
        self.persist_prefs();
    }

    pub fn pane_effective_font(&self, pane_id: &str) -> (String, bool) {
        let requested = self
            .terminal_panes
            .get(pane_id)
            .map(|p| p.shell_profile_id.as_str());
        let profile = self.cached_profile(requested);
        forge_core::terminal::resolve_effective_font_family(&self.terminal_settings, &profile)
    }

    pub fn active_terminal_effective_font(&self) -> (String, bool) {
        if let Some(pid) = self.active_terminal_pane_id() {
            self.pane_effective_font(&pid)
        } else {
            let profile = self.cached_profile(None);
            forge_core::terminal::resolve_effective_font_family(&self.terminal_settings, &profile)
        }
    }

    pub fn apply_terminal_font_family_override(&mut self, raw: &str) {
        let trimmed = raw.trim();
        self.terminal_settings.font_family = if trimmed.is_empty() {
            None
        } else {
            Some(trimmed.to_string())
        };
        set_text_edit(&mut self.terminal_font_family_edit, trimmed);
        self.persist_prefs();
        self.terminal_revision = self.terminal_revision.wrapping_add(1);
    }

    pub fn close_terminal_tab(&mut self, idx: usize) {
        if self.terminal_tabs.len() <= 1 || idx >= self.terminal_tabs.len() {
            return;
        }
        let pane_ids = self.terminal_tabs[idx].pane_ids();
        for pid in &pane_ids {
            let _ = self.terminal_manager.kill_session(pid);
            self.terminal_panes.remove(pid);
        }
        self.terminal_tabs.remove(idx);
        if self.active_terminal_idx >= self.terminal_tabs.len() {
            self.active_terminal_idx = self.terminal_tabs.len() - 1;
        }
        self.terminal_revision = self.terminal_revision.wrapping_add(1);
    }

    pub fn select_terminal_tab(&mut self, idx: usize) {
        if idx < self.terminal_tabs.len() {
            self.active_terminal_idx = idx;
            if let Some(tab) = self.terminal_tabs.get(idx) {
                self.terminal_lines = tab.lines.clone();
                self.terminal_shell = tab.shell_kind.clone();
            }
            self.terminal_revision = self.terminal_revision.wrapping_add(1);
        }
    }

    pub fn cycle_terminal_tab(&mut self, delta: isize) {
        let len = self.terminal_tabs.len();
        if len <= 1 {
            return;
        }
        let next = ((self.active_terminal_idx as isize + delta).rem_euclid(len as isize)) as usize;
        self.select_terminal_tab(next);
    }

    pub fn clear_active_terminal(&mut self) {
        if let Some(pane_id) = self.active_terminal_pane_id() {
            self.terminal_manager.clear_screen(&pane_id);
        }
        if let Some(tab) = self.active_terminal_tab_mut() {
            tab.lines.clear();
        }
        self.terminal_lines.clear();
        self.terminal_revision = self.terminal_revision.wrapping_add(1);
    }

    pub fn kill_active_terminal(&mut self) {
        if let Some(pane_id) = self.active_terminal_pane_id() {
            let _ = self.terminal_manager.kill_session(&pane_id);
            if let Some(pane) = self.terminal_panes.get_mut(&pane_id) {
                pane.running = false;
                pane.exit_code = Some(130);
            }
        }
        if let Some(tab) = self.terminal_tabs.get_mut(self.active_terminal_idx) {
            tab.running = false;
            tab.exit_code = Some(130);
            self.terminal_revision = self.terminal_revision.wrapping_add(1);
        }
    }

    pub fn terminal_history_prev(&mut self) {
        let Some(tab) = self.terminal_tabs.get_mut(self.active_terminal_idx) else {
            return;
        };
        if tab.cmd_history.is_empty() {
            return;
        }
        let next = (tab.history_idx + 1).min((tab.cmd_history.len() as isize) - 1);
        tab.history_idx = next;
        if let Some(cmd) = tab.cmd_history.get(next as usize).cloned() {
            set_text_edit(&mut self.terminal_input_edit, &cmd);
        }
    }

    pub fn terminal_history_next(&mut self) {
        let Some(tab) = self.terminal_tabs.get_mut(self.active_terminal_idx) else {
            return;
        };
        if tab.history_idx <= 0 {
            tab.history_idx = -1;
            set_text_edit(&mut self.terminal_input_edit, "");
        } else {
            tab.history_idx -= 1;
            if let Some(cmd) = tab.cmd_history.get(tab.history_idx as usize).cloned() {
                set_text_edit(&mut self.terminal_input_edit, &cmd);
            }
        }
    }

    pub fn terminal_tab_complete(&mut self) {
        const VERBS: &[&str] = &[
            "status", "log", "diff", "checkout", "switch", "branch", "commit",
            "push", "pull", "fetch", "merge", "rebase", "stash", "reset",
            "restore", "add", "remote", "tag", "clean", "show",
        ];
        let cur = self.terminal_input_edit.text.clone();
        let trimmed = cur.trim();
        if trimmed == "git" {
            set_text_edit(&mut self.terminal_input_edit, "git status ");
            return;
        }
        if let Some(rest) = trimmed.strip_prefix("git ") {
            if !rest.contains(' ') {
                let prefix = rest.to_ascii_lowercase();
                let matches: Vec<&str> = VERBS.iter().copied().filter(|v| v.starts_with(&prefix)).collect();
                if matches.len() == 1 {
                    set_text_edit(&mut self.terminal_input_edit, &format!("git {} ", matches[0]));
                } else if !matches.is_empty() {
                    set_text_edit(&mut self.terminal_input_edit, &format!("git {} ", matches[0]));
                }
            }
        }
    }

    pub fn run_terminal_cmd_async(&mut self, cmd: &str, _waker: Option<rune::Waker>) {
        let cmd = cmd.trim().to_string();
        if cmd.is_empty() {
            return;
        }
        self.ensure_active_terminal_started();
        if let Some(pane_id) = self.active_terminal_pane_id() {
            let payload = format!("{cmd}\r");
            if let Err(e) = self.terminal_manager.write_bytes(&pane_id, payload.as_bytes()) {
                let msg = self.i18n.t_with(self.locale, "statusMsg.terminalWriteFailed", &[("error", &e)]);
                self.set_status(msg, true);
            }
        }
        self.terminal_revision = self.terminal_revision.wrapping_add(1);
    }

    pub fn toggle_amend_mode(&mut self) {
        self.amend_mode = !self.amend_mode;
        if self.amend_mode {
            if self.draft_before_amend.is_none() {
                self.draft_before_amend = Some((
                    self.commit_summary_edit.text.clone(),
                    self.commit_body_edit.text.clone(),
                    self.show_description,
                ));
            }
            if self.commit_summary_edit.text.trim().is_empty() {
                if let Some(head) = self.commits.first() {
                    let sha = head.info.sha.clone();
                    let fallback_summary = head.info.summary.clone();
                    if let Ok(detail) = forge_core::git::get_commit_detail(&self.repo_path, &sha) {
                        set_text_edit(&mut self.commit_summary_edit, &detail.summary);
                        if !detail.description.trim().is_empty() {
                            self.show_description = true;
                            set_text_edit(&mut self.commit_body_edit, &detail.description);
                        }
                    } else {
                        set_text_edit(&mut self.commit_summary_edit, &fallback_summary);
                    }
                }
            }
        } else if let Some((sum, body, show_desc)) = self.draft_before_amend.take() {
            set_text_edit(&mut self.commit_summary_edit, &sum);
            set_text_edit(&mut self.commit_body_edit, &body);
            self.show_description = show_desc;
        }
    }

    pub fn start_ai_task_async(&mut self, task: &str, prompt: &str, apply_to_commit: bool, waker: Option<rune::Waker>) {
        if self.ai_loading {
            return;
        }
        self.ai_loading = true;
        self.modal_error = None;
        let (tx, rx) = std::sync::mpsc::channel();
        self.ai_result_rx = Some(Arc::new(std::sync::Mutex::new(rx)));
        let mgr = Arc::clone(&self.ai_manager);
        let task_s = task.to_string();
        let prompt_s = prompt.to_string();
        let repo_s = self.repo_path.clone();
        std::thread::spawn(move || {
            let res = mgr.run_task(&task_s, &prompt_s, Some(&repo_s), None).map(|r| {
                let tag = if apply_to_commit {
                    format!("COMMIT_APPLY::{}", r.model)
                } else {
                    r.model
                };
                (r.content, tag)
            });
            let _ = tx.send(res);
            if let Some(w) = waker {
                w();
            }
        });
    }

    pub fn poll_with_tx(&mut self, tx: &mut rune::Tx) -> bool {
        let mut changed = self.poll_background_tasks();
        if self.toast_visible {
            if let Some(exp) = self.toast_expires_at {
                let now = std::time::Instant::now();
                if now >= exp {
                    self.dismiss_toast();
                    changed = true;
                } else {
                    tx.wake_after(exp.saturating_duration_since(now));
                }
            }
        }
        if self.prefs.auto_refresh_local && !self.repo_path.is_empty() && self.repo_status.is_some() {
            let now = std::time::Instant::now();
            const CHECK_INTERVAL: std::time::Duration = std::time::Duration::from_millis(750);
            const DEBOUNCE_DELAY: std::time::Duration = std::time::Duration::from_millis(400);

            if let Some(fire_at) = self.pending_auto_refresh_at {
                if now >= fire_at {
                    self.pending_auto_refresh_at = None;
                    self.local_repo_fingerprint = compute_local_repo_fingerprint(&self.repo_path);
                    self.refresh_repo_async();
                    changed = true;
                } else {
                    tx.wake_after(fire_at.saturating_duration_since(now));
                }
            } else {
                let elapsed = now.saturating_duration_since(self.last_local_watch_check);
                if elapsed >= CHECK_INTERVAL {
                    self.last_local_watch_check = now;
                    let fp = compute_local_repo_fingerprint(&self.repo_path);
                    match (self.local_repo_fingerprint, fp) {
                        (None, Some(new_fp)) => {
                            self.local_repo_fingerprint = Some(new_fp);
                        }
                        (Some(old_fp), Some(new_fp)) if old_fp != new_fp => {
                            let fire_at = now + DEBOUNCE_DELAY;
                            self.pending_auto_refresh_at = Some(fire_at);
                            tx.wake_after(DEBOUNCE_DELAY);
                        }
                        _ => {}
                    }
                    tx.wake_after(CHECK_INTERVAL);
                } else {
                    tx.wake_after(CHECK_INTERVAL.saturating_sub(elapsed));
                }
            }
        }
        changed
    }

    pub fn poll_background_tasks(&mut self) -> bool {
        let mut changed = false;
        let mut need_refresh_repo = false;

        let mut drained_pty = Vec::new();
        if let Ok(rx) = self.terminal_pty_rx.lock() {
            while let Ok(ev) = rx.try_recv() {
                drained_pty.push(ev);
            }
        }
        if !drained_pty.is_empty() {
            changed = true;
            for ev in drained_pty {
                match ev {
                    TerminalEvent::Wake { .. } => {
                        self.terminal_revision = self.terminal_revision.wrapping_add(1);
                    }
                    TerminalEvent::TitleChanged { session_id, title } => {
                        if let Some(pane) = self.terminal_panes.get_mut(&session_id) {
                            if !title.trim().is_empty() {
                                pane.title = title;
                            } else {
                                pane.title = pane.shell_label.clone();
                            }
                        }
                        self.terminal_revision = self.terminal_revision.wrapping_add(1);
                    }
                    TerminalEvent::CwdChanged { session_id, cwd } => {
                        if let Some(pane) = self.terminal_panes.get_mut(&session_id) {
                            pane.cwd = cwd.clone();
                        }
                        self.terminal_manager
                            .set_cwd(&session_id, std::path::PathBuf::from(cwd));
                        self.terminal_revision = self.terminal_revision.wrapping_add(1);
                    }
                    TerminalEvent::Bell { .. } => {}
                    TerminalEvent::ClipboardStore { .. } => {}
                    TerminalEvent::Exited {
                        session_id,
                        exit_code,
                    } => {
                        if let Some(pane) = self.terminal_panes.get_mut(&session_id) {
                            pane.running = false;
                            pane.exit_code = Some(exit_code);
                        }
                        self.terminal_revision = self.terminal_revision.wrapping_add(1);
                    }
                }
            }
        }

        let mut drained_term = Vec::new();
        if let Some(rx_arc) = &self.terminal_event_rx {
            if let Ok(rx) = rx_arc.lock() {
                while let Ok(msg) = rx.try_recv() {
                    drained_term.push(msg);
                }
            }
        }
        for msg in drained_term {
            changed = true;
            match msg {
                TerminalBgMsg::Output { tab_id, text } => {
                    let is_active = self
                        .terminal_tabs
                        .get(self.active_terminal_idx)
                        .is_some_and(|a| a.id == tab_id);
                    if let Some(tab) = self.terminal_tabs.iter_mut().find(|t| t.id == tab_id) {
                        for line in text.lines() {
                            tab.lines.push(line.to_string());
                        }
                        if tab.lines.len() > 400 {
                            let drain = tab.lines.len() - 400;
                            tab.lines.drain(..drain);
                        }
                        if is_active {
                            self.terminal_lines = tab.lines.clone();
                        }
                    }
                }
                TerminalBgMsg::Exit { tab_id, exit_code, cwd, is_git_cmd } => {
                    let is_active = self
                        .terminal_tabs
                        .get(self.active_terminal_idx)
                        .is_some_and(|a| a.id == tab_id);
                    if let Some(tab) = self.terminal_tabs.iter_mut().find(|t| t.id == tab_id) {
                        tab.running = false;
                        tab.exit_code = Some(exit_code);
                        if !cwd.is_empty() {
                            tab.cwd = cwd;
                        }
                        if exit_code != 0 {
                            tab.lines.push(format!("\x1b[33m[exit {exit_code}]\x1b[0m"));
                        }
                        if is_active {
                            self.terminal_lines = tab.lines.clone();
                        }
                    }
                    let code_s = exit_code.to_string();
                    let msg = self.i18n.t_with(self.locale, "statusMsg.terminalExited", &[("code", &code_s)]);
                    self.set_status(msg, exit_code != 0);
                    if is_git_cmd {
                        need_refresh_repo = true;
                    }
                }
                TerminalBgMsg::Error { tab_id, error } => {
                    let is_active = self
                        .terminal_tabs
                        .get(self.active_terminal_idx)
                        .is_some_and(|a| a.id == tab_id);
                    if let Some(tab) = self.terminal_tabs.iter_mut().find(|t| t.id == tab_id) {
                        tab.running = false;
                        tab.exit_code = Some(-1);
                        tab.lines.push(format!("\x1b[31merror: {error}\x1b[0m"));
                        if is_active {
                            self.terminal_lines = tab.lines.clone();
                        }
                    }
                    self.set_status(error, true);
                }
            }
        }

        if need_refresh_repo {
            self.refresh_repo();
        }

        let mut drained_ai = Vec::new();
        if let Some(rx_arc) = &self.ai_result_rx {
            if let Ok(rx) = rx_arc.lock() {
                while let Ok(res) = rx.try_recv() {
                    drained_ai.push(res);
                }
            }
        }
        for res in drained_ai {
            changed = true;
            self.ai_loading = false;
            match res {
                Ok((content, meta)) => {
                    self.ai_response = content.clone();
                    if let Some(model) = meta.strip_prefix("COMMIT_APPLY::") {
                        let (sum, desc) = forge_core::ai::parse_commit_suggestion(&content);
                        if let Some(su) = sum {
                            set_text_edit(&mut self.commit_summary_edit, &su);
                        }
                        if let Some(de) = desc {
                            self.show_description = true;
                            set_text_edit(&mut self.commit_body_edit, &de);
                        }
                        let msg = self.i18n.t_with(self.locale, "ai.generatedCommit", &[("model", model)]);
                        self.set_status(msg, false);
                    } else if self.ai_task == "commit_message" {
                        let (sum, desc) = forge_core::ai::parse_commit_suggestion(&content);
                        if let Some(su) = sum {
                            set_text_edit(&mut self.commit_summary_edit, &su);
                        }
                        if let Some(de) = desc {
                            self.show_description = true;
                            set_text_edit(&mut self.commit_body_edit, &de);
                        }
                    }
                    self.modal_error = None;
                }
                Err(e) => {
                    self.modal_error = Some(e.clone());
                    self.set_status(e, true);
                }
            }
        }

        if self.prefs.autofetch_seconds > 0
            && !self.autofetch_busy
            && self.repo_status.is_some()
            && !self.remotes.is_empty()
            && self.last_autofetch_at.elapsed().as_secs() >= self.prefs.autofetch_seconds
        {
            self.last_autofetch_at = std::time::Instant::now();
            self.autofetch_busy = true;
            let tx = self.bg_tx.clone();
            let repo = self.repo_path.clone();
            let waker = self.ui_waker.clone();
            std::thread::spawn(move || {
                let ok = forge_core::git::fetch(&repo, Some("origin"), None).is_ok();
                let _ = tx.send(BgTaskMsg::AutofetchDone { ok });
                if let Some(w) = waker {
                    w();
                }
            });
        }

        if let Some(df) = self.oauth_device_flow.clone() {
            let interval = df.interval.max(5);
            if self.oauth_last_poll.elapsed().as_secs() >= interval && !self.auth_busy {
                self.oauth_last_poll = std::time::Instant::now();
                let tx = self.bg_tx.clone();
                let mgr = self.account_manager.clone();
                let cid = self.oauth_client_id_edit.text.trim().to_string();
                let host = if self.auth_is_enterprise {
                    let h = self.auth_host_edit.text.trim().to_string();
                    if h.is_empty() { None } else { Some(h) }
                } else {
                    None
                };
                let lbl = self.auth_label_edit.text.trim().to_string();
                let dcode = df.device_code;
                let waker = self.ui_waker.clone();
                std::thread::spawn(move || {
                    let outcome = forge_core::git::github::poll_and_connect_device_flow(
                        &mgr,
                        host.as_deref(),
                        &cid,
                        &dcode,
                        if lbl.is_empty() { None } else { Some(&lbl) },
                        false,
                    );
                    let _ = tx.send(BgTaskMsg::OAuthDevicePolled(outcome));
                    if let Some(w) = waker {
                        w();
                    }
                });
            }
        }

        let mut drained_bg = Vec::new();
        if let Ok(rx) = self.bg_rx.lock() {
            while let Ok(msg) = rx.try_recv() {
                drained_bg.push(msg);
            }
        }
        let mut bg_refresh_repo = false;
        for msg in drained_bg {
            changed = true;
            match msg {
                BgTaskMsg::RepoRefreshed {
                    generation,
                    snapshot,
                } => {
                    if generation == self.repo_refresh_gen && snapshot.repo_path == self.repo_path {
                        self.apply_repo_snapshot(*snapshot);
                    }
                }
                BgTaskMsg::CommitDetailLoaded {
                    generation,
                    sha,
                    detail,
                    first_file,
                    first_diff,
                    first_is_image,
                    first_image_old,
                    first_image_new,
                } => {
                    if generation == self.commit_detail_gen
                        && self.selected_commit_sha.as_deref() == Some(sha.as_str())
                    {
                        match detail {
                            Ok(d) => {
                                self.commit_files = d.files.iter().map(|f| f.path.clone()).collect();
                                self.selected_commit_file = first_file.clone();
                                self.commit_file_diff = first_diff.unwrap_or_default();
                                self.commit_is_image_diff = first_is_image;
                                self.commit_image_old = first_image_old;
                                self.commit_image_new = first_image_new;
                                self.commit_svg_code_mode = first_file
                                    .as_deref()
                                    .is_some_and(|p| p.to_ascii_lowercase().ends_with(".svg"))
                                    && self.commit_image_old.is_none()
                                    && self.commit_image_new.is_none();
                                self.commit_detail = Some(d);
                                self.commit_diff_revision = self.commit_diff_revision.wrapping_add(1);
                            }
                            Err(e) => {
                                self.commit_files.clear();
                                self.commit_detail = None;
                                let msg = self.i18n.t_with(self.locale, "statusMsg.commitDetailError", &[("error", &e)]);
                self.set_status(msg, true);
                            }
                        }
                    }
                }
                BgTaskMsg::CommitFileDiffLoaded {
                    generation,
                    sha,
                    file,
                    diff,
                    is_image,
                    image_old,
                    image_new,
                } => {
                    if generation == self.commit_detail_gen
                        && self.selected_commit_sha.as_deref() == Some(sha.as_str())
                        && self.selected_commit_file.as_deref() == Some(file.as_str())
                    {
                        self.commit_file_diff = diff;
                        self.commit_is_image_diff = is_image;
                        self.commit_image_old = image_old;
                        self.commit_image_new = image_new;
                        self.commit_svg_code_mode = file.to_ascii_lowercase().ends_with(".svg")
                            && self.commit_image_old.is_none()
                            && self.commit_image_new.is_none();
                        self.commit_diff_revision = self.commit_diff_revision.wrapping_add(1);
                    }
                }
                BgTaskMsg::CompareLoaded {
                    generation,
                    summary,
                    first_file,
                    first_diff,
                    first_is_image,
                    first_image_old,
                    first_image_new,
                } => {
                    if generation == self.compare_gen {
                        match summary {
                            Ok(sum) => {
                                self.compare_selected_file = first_file.clone();
                                self.compare_file_diff = first_diff;
                                self.compare_is_image_diff = first_is_image;
                                self.compare_image_old = first_image_old;
                                self.compare_image_new = first_image_new;
                                self.compare_svg_code_mode = first_file
                                    .as_deref()
                                    .is_some_and(|p| p.to_ascii_lowercase().ends_with(".svg"))
                                    && self.compare_image_old.is_none()
                                    && self.compare_image_new.is_none();
                                self.compare_summary = Some(sum);
                                self.modal_error = None;
                            }
                            Err(e) => self.modal_error = Some(e),
                        }
                    }
                }
                BgTaskMsg::InspectLoaded {
                    file_path,
                    blame,
                    history,
                } => {
                    if self.inspect_file_path == file_path {
                        self.blame_lines = blame;
                        self.file_history_commits = history;
                    }
                }
                BgTaskMsg::PrCommentsLoaded {
                    pr_number,
                    comments,
                } => {
                    if self.selected_pr_number == Some(pr_number) {
                        self.pr_comments = comments;
                    }
                }
                BgTaskMsg::StartupUpdateChecked(res) => {
                    if let Ok(info) = res {
                        let cur_ver = info.current_version.clone();
                        let last_seen = self.prefs.last_seen_version.clone();
                        self.update_info = Some(info);
                        if !cur_ver.is_empty() {
                            if !last_seen.is_empty() && last_seen != cur_ver {
                                let msg = self.i18n.t_with(
                                    self.locale,
                                    "app.status.whatsNewTitle",
                                    &[("version", &cur_ver)],
                                );
                                self.show_toast(msg, false, Some(ToastAction::OpenUpdates));
                            }
                            if last_seen != cur_ver {
                                self.prefs.last_seen_version = cur_ver;
                                self.persist_prefs();
                            }
                        }
                    }
                }
                BgTaskMsg::RecentRepoSummaries(map) => {
                    self.repo_summaries = map;
                }
                BgTaskMsg::AvatarLoaded { account_id, pixels } => {
                    self.avatar_loading.remove(&account_id);
                    if let Some(px) = pixels {
                        self.account_avatars.insert(account_id, px);
                    }
                }
                BgTaskMsg::CommitAvatarLoaded { url, pixels } => {
                    self.commit_avatar_loading.remove(&url);
                    if let Some(px) = pixels {
                        self.commit_avatars.insert(url, px);
                        self.commit_avatars_revision = self.commit_avatars_revision.wrapping_add(1);
                    }
                }
                BgTaskMsg::EditorsDetected(list) => {
                    self.editors_loading = false;
                    self.available_editors = list;
                }
                BgTaskMsg::DiagnosticsLoaded(rep) => {
                    self.diagnostics = Some(rep);
                }
                BgTaskMsg::UpdateChecked(res) => {
                    self.update_checking = false;
                    match res {
                        Ok(info) => {
                            self.update_info = Some(info);
                            self.modal_error = None;
                        }
                        Err(e) => {
                            self.modal_error = Some(e.clone());
                            self.set_status(e, true);
                        }
                    }
                }
                BgTaskMsg::UpdateInstalled(res) => {
                    self.update_installing = false;
                    match res {
                        Ok(r) => {
                            self.set_status(r.message.clone(), false);
                            self.update_apply_result = Some(r);
                            self.modal_error = None;
                        }
                        Err(e) => {
                            self.modal_error = Some(e.clone());
                            self.set_status(e, true);
                        }
                    }
                }
                BgTaskMsg::AiTested(res) => {
                    self.ai_testing = false;
                    match res {
                        Ok(r) => {
                            let msg = self.i18n.t_with(
                                self.locale,
                                "ai.testSuccess",
                                &[
                                    ("model", r.model.as_str()),
                                    ("ms", &r.latency_ms.to_string()),
                                ],
                            );
                            self.ai_test_status = Some((true, msg.clone()));
                            self.set_status(msg, false);
                        }
                        Err(e) => {
                            self.ai_test_status = Some((false, e.clone()));
                            self.set_status(e, true);
                        }
                    }
                }
                BgTaskMsg::PrAndIssuesLoaded {
                    pull_requests,
                    issues,
                    error,
                } => {
                    self.pr_loading = false;
                    self.pull_requests = pull_requests;
                    self.issues = issues;
                    self.pr_error = error;
                }
                BgTaskMsg::RepoToolsLoaded {
                    reflog,
                    submodules,
                    worktrees,
                } => {
                    self.reflog_entries = reflog;
                    self.submodules = submodules;
                    self.worktrees = worktrees;
                }
                BgTaskMsg::GitConfigLoaded { repo, global } => {
                    self.repo_config = repo;
                    self.global_config = global;
                    set_text_edit(&mut self.settings_name_edit, &self.repo_config.user_name);
                    set_text_edit(&mut self.settings_email_edit, &self.repo_config.user_email);
                    set_text_edit(
                        &mut self.settings_global_name_edit,
                        &self.global_config.user_name,
                    );
                    set_text_edit(
                        &mut self.settings_global_email_edit,
                        &self.global_config.user_email,
                    );
                }
                BgTaskMsg::AccountHealthChecked { account_id, health } => {
                    match health {
                        Ok(AccountHealth::Valid { profile }) => {
                            self.account_health_map.insert(account_id, "valid".into());
                            self.account_overview =
                                self.account_manager.list_overview(Some(&self.repo_path));
                            self.active_account = self
                                .account_overview
                                .active_repo_account_id
                                .as_deref()
                                .and_then(|id| {
                                    self.account_overview.accounts.iter().find(|a| a.id == id).cloned()
                                })
                                .or_else(|| self.account_overview.accounts.first().cloned());
                            let _ = profile;
                            self.ensure_account_avatars();
                        }
                        Ok(AccountHealth::Expired { message }) => {
                            self.account_health_map.insert(account_id, "expired".into());
                            self.modal_error = Some(message);
                        }
                        Ok(AccountHealth::SsoRequired { message, sso_url }) => {
                            self.account_health_map.insert(account_id, "sso".into());
                            self.auth_sso_notice_url = sso_url;
                            self.modal_error = Some(message);
                        }
                        Ok(AccountHealth::Offline { message }) => {
                            self.account_health_map.insert(account_id, "offline".into());
                            self.set_status(message, true);
                        }
                        Err(e) => {
                            self.account_health_map.insert(account_id, "error".into());
                            self.modal_error = Some(e);
                        }
                    }
                }
                BgTaskMsg::OAuthDeviceStarted { host, res } => {
                    self.auth_busy = false;
                    match res {
                        Ok(df) => {
                            let url = df.verification_uri.clone();
                            self.oauth_device_flow = Some(df);
                            self.oauth_last_poll = std::time::Instant::now();
                            self.modal_error = None;
                            let cid = self.oauth_client_id_edit.text.trim().to_string();
                            if !cid.is_empty() {
                                self.prefs.oauth_client_ids.insert(host, cid);
                                self.persist_prefs();
                            }
                            let _ = crate::platform::open_external(&url);
                        }
                        Err(e) => {
                            self.modal_error = Some(e.clone());
                            self.set_status(e, true);
                        }
                    }
                }
                BgTaskMsg::OAuthDevicePolled(outcome) => match outcome {
                    Ok(out) => match out.status.as_str() {
                        "authorized" => {
                            self.oauth_device_flow = None;
                            self.auth_adding_mode = false;
                            self.modal_error = None;
                            self.account_overview =
                                self.account_manager.list_overview(Some(&self.repo_path));
                            self.active_account = out.profile.clone().or_else(|| {
                                self.account_overview.accounts.first().cloned()
                            });
                            self.ensure_account_avatars();
                            if let Some(p) = out.profile {
                                let msg = self.i18n.t_with(
                                    self.locale,
                                    "wsModal.auth.authorizedHost",
                                    &[("host", &p.host), ("login", &p.login)],
                                );
                                self.set_status(msg, false);
                            }
                        }
                        "pending" | "slow_down" => {}
                        _ => {
                            self.oauth_device_flow = None;
                            let err = out
                                .error
                                .unwrap_or_else(|| self.i18n.t(self.locale, "wsModal.auth.authFailed").into());
                            self.modal_error = Some(err);
                        }
                    },
                    Err(e) => {
                        self.oauth_device_flow = None;
                        self.modal_error = Some(e);
                    }
                },
                BgTaskMsg::LocalSessionsDetected { sessions } => {
                    self.scanning_local_sessions = false;
                    self.detected_local_sessions = sessions;
                }
                BgTaskMsg::ProviderAuthDone { res, memory_only } => {
                    self.auth_busy = false;
                    match res {
                        Ok(prof) => {
                            self.auth_keyring_unavailable = false;
                            self.auth_sso_notice_url = None;
                            self.auth_adding_mode = false;
                            self.modal_error = None;
                            set_text_edit(&mut self.auth_pat_edit, "");
                            self.account_overview =
                                self.account_manager.list_overview(Some(&self.repo_path));
                            self.active_account = Some(prof.clone());
                            self.ensure_account_avatars();
                            let msg = if memory_only || prof.memory_only {
                                self.i18n.t_with(
                                    self.locale,
                                    "wsModal.auth.connectedMemory",
                                    &[("login", &prof.login)],
                                )
                            } else {
                                self.i18n.t_with(
                                    self.locale,
                                    "wsModal.auth.connectedHost",
                                    &[("login", &prof.login), ("host", &prof.host)],
                                )
                            };
                            self.set_status(msg, false);
                        }
                        Err(e) => {
                            if e.contains("[KEYRING_UNAVAILABLE]") {
                                self.auth_keyring_unavailable = true;
                            }
                            if let Some(rest) = e.strip_prefix("[SSO_REQUIRED:") {
                                if let Some((url, _)) = rest.split_once(']') {
                                    if !url.is_empty() {
                                        self.auth_sso_notice_url = Some(url.to_string());
                                    }
                                }
                            }
                            self.modal_error = Some(e.clone());
                            self.set_status(e, true);
                        }
                    }
                }
                BgTaskMsg::SyncFinished { op, result } => {
                    self.sync_busy = false;
                    match result {
                        Ok(msg) => {
                            bg_refresh_repo = true;
                            if matches!(op, "fetch" | "pull" | "push" | "force_push" | "push_tags") {
                                if matches!(op, "push" | "force_push") {
                                    self.warn_remaining_tags_after_push = true;
                                }
                                self.need_unpushed_tags_check = true;
                            }
                            self.set_status(msg.clone(), false);
                        }
                        Err(e) => {
                            let _ = op;
                            self.handle_git_sync_error(&e);
                        }
                    }
                }
                BgTaskMsg::UnpushedTagsLoaded { repo_path, result } => {
                    self.unpushed_tags_busy = false;
                    if repo_path != self.repo_path {
                        self.warn_remaining_tags_after_push = false;
                        continue;
                    }
                    let should_warn = self.warn_remaining_tags_after_push;
                    self.warn_remaining_tags_after_push = false;
                    if let Ok(tags) = result {
                        self.unpushed_tags = tags;
                        // Reconcile optimistic set against verified server state.
                        let remote_missing: HashSet<String> =
                            self.unpushed_tags.iter().map(|t| t.name.clone()).collect();
                        self.pending_local_tags.retain(|name| remote_missing.contains(name));
                        if should_warn {
                            let remaining = self.manual_unpushed_tag_count();
                            if remaining > 0 {
                                let count = remaining.to_string();
                                let msg = self.i18n.t_with(
                                    self.locale,
                                    "app.status.pushRemainingTags",
                                    &[("count", &count)],
                                );
                                self.status_message = msg.clone();
                                self.status_is_error = false;
                                self.show_toast(msg, false, Some(ToastAction::PushTags));
                            }
                        }
                    }
                }
                BgTaskMsg::AutofetchDone { ok } => {
                    self.autofetch_busy = false;
                    if ok {
                        self.need_unpushed_tags_check = true;
                        bg_refresh_repo = true;
                    }
                }
                BgTaskMsg::BranchPreviewLoaded { branch, preview } => {
                    if self.branch_preview_loading.as_deref() == Some(&branch) {
                        self.branch_preview_loading = None;
                    }
                    if let Ok(p) = preview {
                        self.branch_preview_cache.insert(branch, p);
                    }
                }
                BgTaskMsg::BranchActionDone { message } => {
                    self.branch_action_busy = None;
                    match message {
                        Ok(msg) => {
                            bg_refresh_repo = true;
                            self.set_status(msg, false);
                        }
                        Err(e) => {
                            self.modal_error = Some(e.clone());
                            self.set_status(e, true);
                        }
                    }
                }
                BgTaskMsg::CloneFinished { target, result } => {
                    self.clone_busy = false;
                    match result {
                        Ok(_) => {
                            self.active_modal = None;
                            self.modal_error = None;
                            self.try_open_startup_repo(&target);
                            let msg = self.i18n.t(self.locale, "wsModal.clone.cloneSuccess").to_string();
                            self.set_status(msg, false);
                        }
                        Err(e) => {
                            self.modal_error = Some(e.clone());
                            self.set_status(e, true);
                        }
                    }
                }
                BgTaskMsg::PublishFinished { result } => {
                    self.publish_busy = false;
                    match result {
                        Ok(url) => {
                            self.active_modal = None;
                            self.modal_error = None;
                            bg_refresh_repo = true;
                            let msg = self.i18n.t_with(
                                self.locale,
                                "wsModal.publish.publishedStatus",
                                &[("url", &url)],
                            );
                            self.set_status(msg, false);
                        }
                        Err(e) => {
                            self.modal_error = Some(e.clone());
                            self.set_status(e, true);
                        }
                    }
                }
                BgTaskMsg::CommitCheckRunsLoaded {
                    generation,
                    sha,
                    summary,
                    rate_limited,
                } => {
                    if rate_limited {
                        self.ci_rate_limited = true;
                    }
                    if generation == self.ci_fetch_generation {
                        if let Some(ci) = summary {
                            let is_head_fail = self
                                .commits
                                .first()
                                .is_some_and(|c| c.info.sha == sha)
                                && matches!(ci.conclusion.as_deref(), Some("failure" | "timed_out"));
                            self.check_runs_map.insert(sha.clone(), ci);
                            self.commits_revision = self.commits_revision.wrapping_add(1);
                            if is_head_fail && self.prefs.desktop_notifications && self.ui_waker.is_some() {
                                if let Some(head) = self.commits.first() {
                                    let title = self.i18n.t_with(
                                        self.locale,
                                        "app.status.ciFailedTitle",
                                        &[("sha", &head.info.short_sha)],
                                    );
                                    let body = self.i18n.t_with(
                                        self.locale,
                                        "app.status.ciFailedBody",
                                        &[("summary", &head.info.summary)],
                                    );
                                    self.show_toast(format!("{title}: {body}"), true, None);
                                }
                            }
                        }
                    }
                }
            }
        }

        if bg_refresh_repo {
            self.refresh_repo();
        }

        changed
    }

    pub fn open_settings_modal(&mut self, tab: SettingsTab) {
        self.settings_tab = tab;
        self.open_dropdown = None;
        set_text_edit(&mut self.external_editor_edit, &self.prefs.external_editor);
        set_text_edit(&mut self.autofetch_edit, &self.prefs.autofetch_seconds.to_string());
        self.target_package_mode = TargetPackageMode::parse(Some(&self.prefs.target_package_mode));
        if let Ok(cfg) = self.ai_manager.get_config() {
            self.ai_provider_kind = cfg.provider_kind;
            set_text_edit(&mut self.ai_endpoint_edit, &cfg.endpoint);
            set_text_edit(&mut self.ai_model_edit, &cfg.model);
            set_text_edit(&mut self.ai_system_prompt_edit, &cfg.system_prompt);
            set_text_edit(&mut self.ai_max_tokens_edit, &cfg.max_tokens.to_string());
            self.ai_config = Some(cfg);
        }
        self.modal_error = None;
        self.active_modal = Some(ModalKind::Settings);
        // Load git configs & editors asynchronously so modal opens instantaneously
        let tx = self.bg_tx.clone();
        let repo = self.repo_path.clone();
        let waker = self.ui_waker.clone();
        std::thread::spawn(move || {
            let repo_cfg = forge_core::git::get_repo_config(&repo).unwrap_or(RepoConfig {
                user_name: String::new(),
                user_email: String::new(),
                object_format: "sha1".into(),
            });
            let global_cfg = forge_core::git::get_global_config().unwrap_or(RepoConfig {
                user_name: String::new(),
                user_email: String::new(),
                object_format: "sha1".into(),
            });
            let _ = tx.send(BgTaskMsg::GitConfigLoaded {
                repo: repo_cfg,
                global: global_cfg,
            });
            if let Some(w) = waker {
                w();
            }
        });
        if self.available_editors.is_empty() && !self.editors_loading {
            self.detect_editors_async();
        }
    }

    pub fn save_ai_settings(&mut self) -> Result<String, String> {
        let max_tok = self
            .ai_max_tokens_edit
            .text
            .trim()
            .parse::<u32>()
            .ok()
            .filter(|v| *v >= 64)
            .unwrap_or(1200);
        let input = SaveAiConfigInput {
            provider_kind: self.ai_provider_kind,
            endpoint: self.ai_endpoint_edit.text.trim().to_string(),
            model: self.ai_model_edit.text.trim().to_string(),
            system_prompt: self.ai_system_prompt_edit.text.trim().to_string(),
            max_tokens: max_tok,
            api_key: if self.ai_apikey_edit.text.trim().is_empty() {
                None
            } else {
                Some(self.ai_apikey_edit.text.trim().to_string())
            },
            clear_api_key: false,
            allow_memory_fallback: true,
        };
        let cfg = self.ai_manager.save_config(input)?;
        self.ai_config = Some(cfg);
        set_text_edit(&mut self.ai_apikey_edit, "");
        Ok("AI settings saved".into())
    }

    pub fn open_compare_modal(&mut self, base: Option<&str>, target: Option<&str>) {
        self.compare_base = base
            .map(str::to_string)
            .unwrap_or_else(|| self.current_branch.clone());
        self.compare_target = target.map(str::to_string).unwrap_or_else(|| "HEAD".into());
        self.compare_tab = CompareTab::Files;
        set_text_edit(&mut self.compare_filter_edit, "");
        self.run_compare();
        self.active_modal = Some(ModalKind::Compare);
    }

    pub fn run_compare(&mut self) {
        self.compare_gen = self.compare_gen.wrapping_add(1);
        let generation = self.compare_gen;
        if self.ui_waker.is_some() {
            let repo = self.repo_path.clone();
            let base = self.compare_base.clone();
            let target = self.compare_target.clone();
            let three_dot = self.compare_three_dot;
            let ignore_ws = self.ignore_whitespace;
            let tx = self.bg_tx.clone();
            let waker = self.ui_waker.clone();
            std::thread::spawn(move || {
                let summary = forge_core::git::compare_revisions(&repo, &base, &target, three_dot);
                let (first_file, first_diff, first_is_image, first_image_old, first_image_new) = match &summary {
                    Ok(sum) => {
                        if let Some(first_f) = sum.files.first() {
                            let fp = first_f.path.clone();
                            let old_p = first_f.old_path.as_deref();
                            let is_img = forge_core::git::is_image_path(&fp);
                            let (io, in_) = if is_img {
                                load_compare_decoded_images(&repo, &base, &target, &fp, old_p, three_dot)
                            } else {
                                (None, None)
                            };
                            let diff = forge_core::git::get_compare_file_diff(
                                &repo,
                                &base,
                                &target,
                                &fp,
                                old_p,
                                three_dot,
                                ignore_ws,
                            )
                            .map(|raw| parse_unified_diff(&raw))
                            .unwrap_or_default();
                            (Some(fp), diff, is_img, io, in_)
                        } else {
                            (None, Vec::new(), false, None, None)
                        }
                    }
                    Err(_) => (None, Vec::new(), false, None, None),
                };
                let _ = tx.send(BgTaskMsg::CompareLoaded {
                    generation,
                    summary,
                    first_file,
                    first_diff,
                    first_is_image,
                    first_image_old,
                    first_image_new,
                });
                if let Some(w) = waker {
                    w();
                }
            });
            return;
        }

        match forge_core::git::compare_revisions(
            &self.repo_path,
            &self.compare_base,
            &self.compare_target,
            self.compare_three_dot,
        ) {
            Ok(summary) => {
                self.compare_svg_code_mode = false;
                self.compare_is_image_diff = false;
                self.compare_image_old = None;
                self.compare_image_new = None;
                self.compare_selected_file = summary.files.first().map(|f| f.path.clone());
                if let Some(first_f) = summary.files.first() {
                    let fp = &first_f.path;
                    let old_p = first_f.old_path.as_deref();
                    if forge_core::git::is_image_path(fp) {
                        self.compare_is_image_diff = true;
                        let (io, in_) = load_compare_decoded_images(
                            &self.repo_path,
                            &self.compare_base,
                            &self.compare_target,
                            fp,
                            old_p,
                            self.compare_three_dot,
                        );
                        self.compare_image_old = io;
                        self.compare_image_new = in_;
                        if fp.to_ascii_lowercase().ends_with(".svg")
                            && self.compare_image_old.is_none()
                            && self.compare_image_new.is_none()
                        {
                            self.compare_svg_code_mode = true;
                        }
                    }
                    if let Ok(raw) = forge_core::git::get_compare_file_diff(
                        &self.repo_path,
                        &self.compare_base,
                        &self.compare_target,
                        fp,
                        old_p,
                        self.compare_three_dot,
                        self.ignore_whitespace,
                    ) {
                        self.compare_file_diff = parse_unified_diff(&raw);
                    }
                } else {
                    self.compare_file_diff.clear();
                }
                self.compare_summary = Some(summary);
                self.modal_error = None;
            }
            Err(e) => {
                self.modal_error = Some(e);
            }
        }
    }

    pub fn open_conflict_editor(&mut self, path: &str) {
        self.conflict_file_path = path.to_string();
        self.conflict_choices.clear();
        match forge_core::git::get_conflict_file(&self.repo_path, path) {
            Ok(data) => {
                self.conflict_data = Some(data);
                self.modal_error = None;
            }
            Err(e) => {
                self.conflict_data = None;
                self.modal_error = Some(e);
            }
        }
        self.active_modal = Some(ModalKind::ConflictEditor);
    }

    pub fn open_inspect_modal(&mut self, path: &str, tab: InspectTab) {
        self.inspect_file_path = path.to_string();
        self.inspect_tab = tab;
        self.blame_lines.clear();
        self.file_history_commits.clear();
        self.active_modal = Some(ModalKind::FileInspect);
        if self.ui_waker.is_some() {
            let repo = self.repo_path.clone();
            let path_s = path.to_string();
            let tx = self.bg_tx.clone();
            let waker = self.ui_waker.clone();
            std::thread::spawn(move || {
                let blame = forge_core::git::get_file_blame(&repo, &path_s, None).unwrap_or_default();
                let history = forge_core::git::get_file_history(&repo, &path_s, 50).unwrap_or_default();
                let _ = tx.send(BgTaskMsg::InspectLoaded {
                    file_path: path_s,
                    blame,
                    history,
                });
                if let Some(w) = waker {
                    w();
                }
            });
            return;
        }
        self.blame_lines = forge_core::git::get_file_blame(&self.repo_path, path, None).unwrap_or_default();
        self.file_history_commits =
            forge_core::git::get_file_history(&self.repo_path, path, 50).unwrap_or_default();
    }

    pub fn open_tools_modal(&mut self, tab: ToolsModalTab) {
        self.tools_tab = tab;
        self.open_dropdown = None;
        set_text_edit(&mut self.tools_search_edit, "");
        self.active_modal = Some(ModalKind::WorkspaceTools);
        let tx = self.bg_tx.clone();
        let repo = self.repo_path.clone();
        let waker = self.ui_waker.clone();
        std::thread::spawn(move || {
            let reflog = forge_core::git::time_machine::list_reflog(std::path::Path::new(&repo), 50)
                .unwrap_or_default();
            let submodules = forge_core::git::list_submodules(&repo).unwrap_or_default();
            let worktrees = forge_core::git::list_worktrees(&repo).unwrap_or_default();
            let _ = tx.send(BgTaskMsg::RepoToolsLoaded {
                reflog,
                submodules,
                worktrees,
            });
            if let Some(w) = waker {
                w();
            }
        });
    }

    pub fn open_open_repo_modal(&mut self) {
        self.open_dropdown = None;
        self.modal_error = None;
        set_text_edit(&mut self.modal_input_1_edit, "");
        set_text_edit(&mut self.open_repo_search_edit, "");
        set_text_edit(&mut self.repo_alias_edit, "");
        self.active_alias_repo = None;
        self.active_modal = Some(ModalKind::OpenRepo);
        self.refresh_recent_repo_summaries_async();
    }

    pub fn open_clone_modal(&mut self) {
        self.open_dropdown = None;
        self.modal_error = None;
        self.clone_busy = false;
        self.account_overview = self.account_manager.list_overview(Some(&self.repo_path));
        if self.selected_clone_account_id.is_none() {
            self.selected_clone_account_id = self
                .active_account
                .as_ref()
                .map(|a| a.id.clone());
        }
        set_text_edit(&mut self.modal_input_1_edit, "");
        set_text_edit(&mut self.modal_input_2_edit, "");
        self.active_modal = Some(ModalKind::CloneRepo);
    }

    pub fn open_init_modal(&mut self) {
        self.open_dropdown = None;
        self.modal_error = None;
        set_text_edit(&mut self.modal_input_1_edit, "");
        set_text_edit(&mut self.modal_input_2_edit, "main");
        self.init_gitignore = "None".into();
        self.init_object_format = "sha1".into();
        self.init_auto_commit = false;
        set_text_edit(&mut self.init_remote_url_edit, "");
        set_text_edit(&mut self.init_commit_msg_edit, "chore: initial commit");
        self.active_modal = Some(ModalKind::InitRepo);
    }

    pub fn open_publish_modal(&mut self) {
        self.open_dropdown = None;
        self.modal_error = None;
        self.publish_busy = false;
        self.account_overview = self.account_manager.list_overview(Some(&self.repo_path));
        if self.selected_publish_account_id.is_none() {
            self.selected_publish_account_id = self
                .active_account
                .as_ref()
                .map(|a| a.id.clone())
                .or_else(|| self.account_overview.accounts.first().map(|a| a.id.clone()));
        }
        set_text_edit(&mut self.modal_input_1_edit, &self.repo_name);
        set_text_edit(&mut self.publish_desc_edit, "");
        self.publish_private = true;
        self.active_modal = Some(ModalKind::PublishRepo);
    }

    pub fn open_remotes_modal(&mut self) {
        self.open_dropdown = None;
        self.modal_error = None;
        self.editing_remote_name = None;
        set_text_edit(&mut self.editing_remote_url_edit, "");
        set_text_edit(&mut self.modal_input_1_edit, "origin");
        set_text_edit(&mut self.modal_input_2_edit, "");
        self.active_modal = Some(ModalKind::Remotes);
    }

    pub fn open_accounts_modal(&mut self) {
        self.open_dropdown = None;
        self.modal_error = None;
        self.auth_sso_notice_url = None;
        self.auth_keyring_unavailable = false;
        self.oauth_device_flow = None;
        self.account_overview = self.account_manager.list_overview(Some(&self.repo_path));
        self.auth_adding_mode = self.account_overview.accounts.is_empty();
        self.auth_provider = match self.provider.as_str() {
            "gitlab" => HostingProvider::Gitlab,
            "bitbucket" => HostingProvider::Bitbucket,
            "azure" => HostingProvider::AzureDevops,
            _ => HostingProvider::Github,
        };
        let default_host = match self.auth_provider {
            HostingProvider::Github => "github.com",
            HostingProvider::Gitlab => "gitlab.com",
            HostingProvider::Bitbucket => "bitbucket.org",
            HostingProvider::AzureDevops => "dev.azure.com",
        };
        self.auth_is_enterprise = false;
        set_text_edit(&mut self.auth_host_edit, default_host);
        set_text_edit(&mut self.auth_pat_edit, "");
        set_text_edit(&mut self.auth_label_edit, "");
        if let Some(cid) = self.prefs.oauth_client_ids.get(default_host).cloned() {
            set_text_edit(&mut self.oauth_client_id_edit, &cid);
        }
        self.ensure_account_avatars();
        self.active_modal = Some(ModalKind::Accounts);
    }

    pub fn open_diagnostics_modal(&mut self) {
        self.open_dropdown = None;
        self.modal_error = None;
        self.active_modal = Some(ModalKind::Diagnostics);
        let tx = self.bg_tx.clone();
        let repo = self.repo_path.clone();
        let waker = self.ui_waker.clone();
        std::thread::spawn(move || {
            let rep = forge_core::diagnostics::generate_report(Some(&repo));
            let _ = tx.send(BgTaskMsg::DiagnosticsLoaded(rep));
            if let Some(w) = waker {
                w();
            }
        });
    }

    pub fn open_logs_modal(&mut self) {
        self.open_dropdown = None;
        self.modal_error = None;
        self.active_modal = Some(ModalKind::AppLogs);
    }

    pub fn open_create_tag_modal(&mut self, target_sha: Option<&str>) {
        self.open_dropdown = None;
        self.modal_error = None;
        self.tag_target_sha = target_sha.map(str::to_string);
        set_text_edit(&mut self.modal_input_1_edit, "");
        set_text_edit(
            &mut self.modal_input_2_edit,
            target_sha.unwrap_or("HEAD"),
        );
        self.active_modal = Some(ModalKind::CreateTag);
    }

    pub fn open_rename_tag_modal(&mut self, tag_name: &str) {
        self.open_dropdown = None;
        self.modal_error = None;
        self.rename_tag_target = tag_name.to_string();
        set_text_edit(&mut self.modal_input_1_edit, tag_name);
        self.active_modal = Some(ModalKind::RenameTag);
    }

    pub fn open_interactive_rebase_modal(&mut self) {
        self.open_dropdown = None;
        self.modal_error = None;
        if let Ok((onto, items)) = forge_core::git::get_all_rebase_commits(&self.repo_path) {
            let entries = items
                .into_iter()
                .map(|it| forge_core::git::RebaseEntry {
                    sha: it.sha,
                    message: it.summary,
                    action: forge_core::git::RebaseAction::Pick,
                })
                .collect();
            self.rebase_plan = Some(forge_core::git::InteractiveRebasePlan::new(onto, entries));
        }
        self.active_modal = Some(ModalKind::InteractiveRebase);
    }

    pub fn open_reword_modal(&mut self, sha: &str, summary: &str) {
        self.open_dropdown = None;
        self.modal_error = None;
        self.reword_target_sha = sha.to_string();
        set_text_edit(&mut self.modal_input_1_edit, summary);
        set_text_edit(&mut self.modal_input_2_edit, "");
        self.active_modal = Some(ModalKind::RewordCommit);
    }

    pub fn open_squash_modal(&mut self, count: usize, initial_summary: &str) {
        self.open_dropdown = None;
        self.modal_error = None;
        self.squash_count = count.max(2);
        set_text_edit(&mut self.modal_input_1_edit, initial_summary);
        set_text_edit(&mut self.modal_input_2_edit, "");
        self.active_modal = Some(ModalKind::SquashCommits);
    }

    pub fn open_pr_modal(&mut self, tab: usize) {
        self.open_dropdown = None;
        self.modal_error = None;
        self.pr_error = None;
        self.pr_tab = tab;
        self.selected_pr_number = None;
        self.pr_comments.clear();
        self.active_modal = Some(ModalKind::PullRequests);
        let Some(origin) = self
            .remote_infos
            .iter()
            .find(|r| r.name == "origin")
            .or_else(|| self.remote_infos.first())
            .cloned()
        else {
            return;
        };
        self.pr_loading = true;
        let tx = self.bg_tx.clone();
        let mgr = self.account_manager.clone();
        let repo = self.repo_path.clone();
        let waker = self.ui_waker.clone();
        std::thread::spawn(move || {
            let prs_res =
                forge_core::git::providers::list_provider_pull_requests(&mgr, &origin.url, Some(&repo));
            let iss_res =
                forge_core::git::providers::list_provider_issues(&mgr, &origin.url, Some(&repo));
            let err = prs_res
                .as_ref()
                .err()
                .cloned()
                .or_else(|| iss_res.as_ref().err().cloned());
            let _ = tx.send(BgTaskMsg::PrAndIssuesLoaded {
                pull_requests: prs_res.unwrap_or_default(),
                issues: iss_res.unwrap_or_default(),
                error: err,
            });
            if let Some(w) = waker {
                w();
            }
        });
    }

    pub fn select_pr(&mut self, pr_number: u64) {
        self.selected_pr_number = Some(pr_number);
        self.pr_comments.clear();
        if let Some(origin) = self
            .remote_infos
            .iter()
            .find(|r| r.name == "origin")
            .or_else(|| self.remote_infos.first())
            .cloned()
        {
            let hosts = self.account_manager.registered_hosts();
            if let Some(parsed) =
                forge_core::git::github::parse_github_repo_with_hosts(&origin.url, &hosts)
            {
                let token = self
                    .active_account
                    .as_ref()
                    .and_then(|a| self.account_manager.get_token(&a.id).ok().flatten());
                if self.ui_waker.is_some() {
                    let tx = self.bg_tx.clone();
                    let waker = self.ui_waker.clone();
                    std::thread::spawn(move || {
                        let comments = forge_core::git::github::list_pr_comments(
                            &parsed.host,
                            &parsed.owner,
                            &parsed.repo,
                            pr_number,
                            token.as_deref(),
                        )
                        .unwrap_or_default();
                        let _ = tx.send(BgTaskMsg::PrCommentsLoaded {
                            pr_number,
                            comments,
                        });
                        if let Some(w) = waker {
                            w();
                        }
                    });
                    return;
                }
                if let Ok(comments) = forge_core::git::github::list_pr_comments(
                    &parsed.host,
                    &parsed.owner,
                    &parsed.repo,
                    pr_number,
                    token.as_deref(),
                ) {
                    self.pr_comments = comments;
                }
            }
        }
    }

    pub fn post_pr_comment(&mut self, pr_number: u64) {
        let body = self.pr_comment_edit.text.trim().to_string();
        if body.is_empty() {
            return;
        }
        let Some(origin) = self
            .remote_infos
            .iter()
            .find(|r| r.name == "origin")
            .or_else(|| self.remote_infos.first())
        else {
            self.modal_error = Some(self.i18n.t(self.locale, "statusMsg.noGithubRemote").to_string());
            return;
        };
        let hosts = self.account_manager.registered_hosts();
        let Some(parsed) =
            forge_core::git::github::parse_github_repo_with_hosts(&origin.url, &hosts)
        else {
            self.modal_error = Some(self.i18n.t(self.locale, "statusMsg.parseGithubRemoteFailed").to_string());
            return;
        };
        let token = self
            .active_account
            .as_ref()
            .and_then(|a| self.account_manager.get_token(&a.id).ok().flatten());
        let reply_id = self.pr_comments.last().map(|c| c.id);
        let commit_id = self
            .pull_requests
            .iter()
            .find(|p| p.number == pr_number)
            .map(|_| self.commits.first().map(|c| c.info.sha.clone()).unwrap_or_default())
            .unwrap_or_default();
        let params = forge_core::git::github::CreateReviewCommentParams {
            body,
            commit_id,
            path: self
                .pr_comments
                .last()
                .map(|c| c.path.clone())
                .unwrap_or_else(|| "README.md".into()),
            line: self.pr_comments.last().and_then(|c| c.line).unwrap_or(1),
            side: Some("RIGHT".into()),
            in_reply_to: reply_id,
        };
        match forge_core::git::github::create_pr_comment(
            &parsed.host,
            &parsed.owner,
            &parsed.repo,
            pr_number,
            params,
            token.as_deref(),
        ) {
            Ok(cmt) => {
                self.pr_comments.push(cmt);
                set_text_edit(&mut self.pr_comment_edit, "");
                self.modal_error = None;
            }
            Err(e) => self.modal_error = Some(e),
        }
    }

    pub fn update_commit_autocomplete(&mut self, text_val: &str, target: &'static str) {
        // Detect trailing #digits for issue/PR references (emoji commit removed for parity)
        if let Some(hash_pos) = text_val.rfind('#') {
            let after = &text_val[hash_pos + 1..];
            if !after.contains(' ') && !after.contains('\n') && after.chars().all(|c| c.is_ascii_alphanumeric()) {
                self.autocomplete_kind = Some("issue");
                self.autocomplete_target = target;
                self.autocomplete_query = after.to_ascii_lowercase();
                self.open_dropdown = Some(DropdownId::CommitAutocomplete);
                return;
            }
        }
        if self.open_dropdown == Some(DropdownId::CommitAutocomplete) {
            self.open_dropdown = None;
        }
        self.autocomplete_kind = None;
    }

    pub fn spawn_startup_tasks(&mut self) {
        self.refresh_recent_repo_summaries_async();
        self.detect_editors_async();
        self.ensure_account_avatars();
        self.check_startup_update_async();
    }

    pub fn check_startup_update_async(&mut self) {
        let ch = UpdateChannel::parse(Some(&self.update_channel));
        let mode = self.target_package_mode;
        let token = self
            .active_account
            .as_ref()
            .and_then(|a| self.account_manager.get_token(&a.id).ok().flatten());
        let tx = self.bg_tx.clone();
        let waker = self.ui_waker.clone();
        std::thread::spawn(move || {
            let res = forge_core::updater::check_app_update(ch, mode, token.as_deref());
            let _ = tx.send(BgTaskMsg::StartupUpdateChecked(res));
            if let Some(w) = waker {
                w();
            }
        });
    }

    pub fn refresh_recent_repo_summaries_async(&mut self) {
        if self.prefs.recent_repos.is_empty() {
            return;
        }
        let repos = self.prefs.recent_repos.clone();
        let tx = self.bg_tx.clone();
        let waker = self.ui_waker.clone();
        std::thread::spawn(move || {
            let map = forge_core::git::batch_inspect_repo_summaries(&repos);
            let _ = tx.send(BgTaskMsg::RecentRepoSummaries(map));
            if let Some(w) = waker {
                w();
            }
        });
    }

    pub fn resolve_commit_avatar<'a>(&'a self, commit: &CommitInfo) -> Option<&'a rune::Pixels> {
        let a_lower = commit.author.trim().to_ascii_lowercase();
        let e_lower = commit.author_email.trim().to_ascii_lowercase();
        for acc in &self.account_overview.accounts {
            let acc_email = acc.email.as_deref().unwrap_or("").trim().to_ascii_lowercase();
            let acc_login = acc.login.trim().to_ascii_lowercase();
            let acc_name = acc.name.as_deref().unwrap_or("").trim().to_ascii_lowercase();
            let matched = (!e_lower.is_empty() && !acc_email.is_empty() && e_lower == acc_email)
                || (!a_lower.is_empty() && (a_lower == acc_login || (!acc_name.is_empty() && a_lower == acc_name)));
            if matched {
                if let Some(px) = self.account_avatars.get(&acc.id) {
                    return Some(px);
                }
                if let Some(url) = acc.avatar_url.as_deref().filter(|u| !u.trim().is_empty()) {
                    if let Some(px) = self.commit_avatars.get(url) {
                        return Some(px);
                    }
                }
            }
        }
        let url = commit.avatar_url.trim();
        if !url.is_empty() {
            return self.commit_avatars.get(url);
        }
        None
    }

    pub fn ensure_commit_avatars(&mut self) {
        let mut urls: Vec<String> = Vec::new();
        for row in self.commits.iter().take(60) {
            let c = &row.info;
            let a_lower = c.author.trim().to_ascii_lowercase();
            let e_lower = c.author_email.trim().to_ascii_lowercase();
            let mut chosen: Option<String> = None;
            for acc in &self.account_overview.accounts {
                let acc_email = acc.email.as_deref().unwrap_or("").trim().to_ascii_lowercase();
                let acc_login = acc.login.trim().to_ascii_lowercase();
                let acc_name = acc.name.as_deref().unwrap_or("").trim().to_ascii_lowercase();
                let matched = (!e_lower.is_empty() && !acc_email.is_empty() && e_lower == acc_email)
                    || (!a_lower.is_empty() && (a_lower == acc_login || (!acc_name.is_empty() && a_lower == acc_name)));
                if matched {
                    if self.account_avatars.contains_key(&acc.id) {
                        chosen = None;
                        break;
                    }
                    if let Some(u) = acc.avatar_url.as_deref().filter(|u| !u.trim().is_empty()) {
                        chosen = Some(u.to_string());
                        break;
                    }
                }
            }
            let url = chosen.unwrap_or_else(|| c.avatar_url.trim().to_string());
            if !url.is_empty()
                && !self.commit_avatars.contains_key(&url)
                && !self.commit_avatar_loading.contains(&url)
                && !urls.contains(&url)
            {
                urls.push(url);
                if urls.len() >= 25 {
                    break;
                }
            }
        }
        for url in urls {
            self.commit_avatar_loading.insert(url.clone());
            let tx = self.bg_tx.clone();
            let waker = self.ui_waker.clone();
            std::thread::spawn(move || {
                let px = fetch_avatar_bytes_http(&url)
                    .and_then(|bytes| decode_raster_bytes_pixels(&bytes, 64));
                let _ = tx.send(BgTaskMsg::CommitAvatarLoaded { url, pixels: px });
                if let Some(w) = waker {
                    w();
                }
            });
        }
    }

    pub fn ensure_account_avatars(&mut self) {
        for acc in &self.account_overview.accounts {
            let Some(url) = acc.avatar_url.as_ref().filter(|u| !u.trim().is_empty()) else {
                continue;
            };
            if self.account_avatars.contains_key(&acc.id) || self.avatar_loading.contains(&acc.id) {
                continue;
            }
            self.avatar_loading.insert(acc.id.clone());
            let tx = self.bg_tx.clone();
            let account_id = acc.id.clone();
            let url = url.clone();
            let waker = self.ui_waker.clone();
            std::thread::spawn(move || {
                let px = fetch_avatar_bytes_http(&url)
                    .and_then(|bytes| decode_raster_bytes_pixels(&bytes, 64));
                let _ = tx.send(BgTaskMsg::AvatarLoaded {
                    account_id,
                    pixels: px,
                });
                if let Some(w) = waker {
                    w();
                }
            });
        }
    }

    pub fn detect_editors_async(&mut self) {
        if self.editors_loading {
            return;
        }
        self.editors_loading = true;
        let tx = self.bg_tx.clone();
        let waker = self.ui_waker.clone();
        std::thread::spawn(move || {
            let list = forge_core::system::detect_available_editors();
            let _ = tx.send(BgTaskMsg::EditorsDetected(list));
            if let Some(w) = waker {
                w();
            }
        });
    }

    /// Resolves the configured external editor's friendly label, readiness, and localized tooltip.
    pub fn external_editor_status(&self, has_target: bool) -> ExternalEditorStatus {
        resolve_external_editor_status(
            &self.prefs.external_editor,
            &self.available_editors,
            has_target,
            &self.i18n,
            self.locale,
        )
    }

    /// Resolves whether AI is configured (endpoint + model + API key) and returns a localized tooltip.
    pub fn ai_config_status(&self) -> (bool, String) {
        resolve_ai_config_status(self.ai_config.as_ref(), &self.i18n, self.locale)
    }

    pub fn preview_branch_async(&mut self, branch: &str) {
        let branch = branch.trim();
        if branch.is_empty()
            || branch == self.current_branch
            || self.branch_preview_cache.contains_key(branch)
            || self.branch_preview_loading.as_deref() == Some(branch)
        {
            return;
        }
        let target = branch.to_string();
        self.branch_preview_loading = Some(target.clone());
        let tx = self.bg_tx.clone();
        let repo = self.repo_path.clone();
        let waker = self.ui_waker.clone();
        std::thread::spawn(move || {
            let preview = forge_core::git::preview_branch_switch(&repo, &target);
            let _ = tx.send(BgTaskMsg::BranchPreviewLoaded {
                branch: target,
                preview,
            });
            if let Some(w) = waker {
                w();
            }
        });
    }

    pub fn check_updates_async(&mut self) {
        if self.update_checking {
            return;
        }
        self.update_checking = true;
        self.modal_error = None;
        let ch = UpdateChannel::parse(Some(&self.update_channel));
        let mode = self.target_package_mode;
        let token = self
            .active_account
            .as_ref()
            .and_then(|a| self.account_manager.get_token(&a.id).ok().flatten());
        let tx = self.bg_tx.clone();
        let waker = self.ui_waker.clone();
        std::thread::spawn(move || {
            let res = forge_core::updater::check_app_update(ch, mode, token.as_deref());
            let _ = tx.send(BgTaskMsg::UpdateChecked(res));
            if let Some(w) = waker {
                w();
            }
        });
    }

    pub fn install_update_async(&mut self, mode_override: Option<TargetPackageMode>) {
        if self.update_installing {
            return;
        }
        self.update_installing = true;
        self.modal_error = None;
        let ch = UpdateChannel::parse(Some(&self.update_channel));
        let mode = mode_override.unwrap_or(self.target_package_mode);
        let token = self
            .active_account
            .as_ref()
            .and_then(|a| self.account_manager.get_token(&a.id).ok().flatten());
        let tx = self.bg_tx.clone();
        let waker = self.ui_waker.clone();
        std::thread::spawn(move || {
            let res = forge_core::updater::download_and_install_update(ch, mode, token.as_deref());
            let _ = tx.send(BgTaskMsg::UpdateInstalled(res));
            if let Some(w) = waker {
                w();
            }
        });
    }

    pub fn test_ai_connection_async(&mut self) {
        if self.ai_testing {
            return;
        }
        if let Err(e) = self.save_ai_settings() {
            self.ai_test_status = Some((false, e));
            return;
        }
        self.ai_testing = true;
        self.ai_test_status = None;
        let mgr = Arc::clone(&self.ai_manager);
        let tx = self.bg_tx.clone();
        let waker = self.ui_waker.clone();
        std::thread::spawn(move || {
            let res = mgr.test_connection();
            let _ = tx.send(BgTaskMsg::AiTested(res));
            if let Some(w) = waker {
                w();
            }
        });
    }

    pub fn check_account_health_async(&mut self, account_id: &str) {
        let id = account_id.to_string();
        self.account_health_map.insert(id.clone(), "checking".into());
        let mgr = self.account_manager.clone();
        let tx = self.bg_tx.clone();
        let waker = self.ui_waker.clone();
        std::thread::spawn(move || {
            let health = forge_core::git::check_account_health(&mgr, &id);
            let _ = tx.send(BgTaskMsg::AccountHealthChecked {
                account_id: id,
                health,
            });
            if let Some(w) = waker {
                w();
            }
        });
    }

    pub fn connect_provider_pat_async(
        &mut self,
        provider: HostingProvider,
        host: String,
        token: String,
        label: Option<String>,
        memory_only: bool,
    ) {
        if self.auth_busy {
            return;
        }
        self.auth_busy = true;
        self.modal_error = None;
        let mgr = self.account_manager.clone();
        let tx = self.bg_tx.clone();
        let waker = self.ui_waker.clone();
        std::thread::spawn(move || {
            let res = forge_core::git::providers::connect_provider_pat(
                &mgr,
                provider,
                &host,
                &token,
                label.as_deref(),
                memory_only,
            );
            let _ = tx.send(BgTaskMsg::ProviderAuthDone { res, memory_only });
            if let Some(w) = waker {
                w();
            }
        });
    }

    pub fn start_github_device_flow_async(&mut self, host: Option<String>, client_id: String) {
        if self.auth_busy {
            return;
        }
        self.auth_busy = true;
        self.modal_error = None;
        let host_key = host.clone().unwrap_or_else(|| "github.com".into());
        let tx = self.bg_tx.clone();
        let waker = self.ui_waker.clone();
        std::thread::spawn(move || {
            let res = forge_core::git::auth::start_device_flow(host.as_deref(), &client_id);
            let _ = tx.send(BgTaskMsg::OAuthDeviceStarted { host: host_key, res });
            if let Some(w) = waker {
                w();
            }
        });
    }

    pub fn scan_local_sessions_async(&mut self, host: String) {
        if self.scanning_local_sessions {
            return;
        }
        self.scanning_local_sessions = true;
        let tx = self.bg_tx.clone();
        let waker = self.ui_waker.clone();
        std::thread::spawn(move || {
            let sessions = forge_core::git::auth::detect_local_github_sessions(&host).unwrap_or_default();
            let _ = tx.send(BgTaskMsg::LocalSessionsDetected { sessions });
            if let Some(w) = waker {
                w();
            }
        });
    }

    pub fn import_local_session_async(
        &mut self,
        host: String,
        source: LocalSessionSource,
        label: Option<String>,
        memory_only: bool,
    ) {
        if self.auth_busy {
            return;
        }
        self.auth_busy = true;
        self.modal_error = None;
        let mgr = self.account_manager.clone();
        let tx = self.bg_tx.clone();
        let waker = self.ui_waker.clone();
        std::thread::spawn(move || {
            let res = forge_core::git::github::import_local_github_session(
                &mgr,
                &host,
                &source,
                label.as_deref(),
                memory_only,
            );
            let _ = tx.send(BgTaskMsg::ProviderAuthDone { res, memory_only });
            if let Some(w) = waker {
                w();
            }
        });
    }

    pub fn clone_repo_async(&mut self, url: String, target: String, account_id: Option<String>) {
        if self.clone_busy {
            return;
        }
        self.clone_busy = true;
        self.modal_error = None;
        let mgr = self.account_manager.clone();
        let tx = self.bg_tx.clone();
        let waker = self.ui_waker.clone();
        let target_clone = target.clone();
        std::thread::spawn(move || {
            let host = forge_core::git::providers::parse_hosting_repo(&url)
                .map(|p| p.host)
                .unwrap_or_else(|| "github.com".into());
            let creds = mgr
                .resolve_account(account_id.as_deref(), None, &host)
                .map(|(p, tok)| (p.login, tok));
            let cred_refs = creds.as_ref().map(|(u, t)| (u.as_str(), t.as_str()));
            let result = forge_core::git::clone_repository(&url, &target_clone, cred_refs)
                .map(|_| target_clone.clone());
            let _ = tx.send(BgTaskMsg::CloneFinished { target, result });
            if let Some(w) = waker {
                w();
            }
        });
    }

    pub fn publish_repo_async(
        &mut self,
        params: PublishRepoParams,
        account_id: Option<String>,
        host: Option<String>,
    ) {
        if self.publish_busy {
            return;
        }
        self.publish_busy = true;
        self.modal_error = None;
        let mgr = self.account_manager.clone();
        let repo = self.repo_path.clone();
        let tx = self.bg_tx.clone();
        let waker = self.ui_waker.clone();
        std::thread::spawn(move || {
            let result = forge_core::git::providers::publish_repository(
                &mgr,
                &repo,
                params,
                account_id.as_deref(),
                host.as_deref(),
            );
            let _ = tx.send(BgTaskMsg::PublishFinished { result });
            if let Some(w) = waker {
                w();
            }
        });
    }

    pub fn sync_fork_upstream(&mut self) {
        if self.sync_busy {
            return;
        }
        self.sync_busy = true;
        let repo = self.repo_path.clone();
        let branch = self.current_branch.clone();
        let tx = self.bg_tx.clone();
        let waker = self.ui_waker.clone();
        std::thread::spawn(move || {
            let result = forge_core::git::fetch(&repo, Some("upstream"), None)
                .and_then(|_| forge_core::git::merge_branch(&repo, &format!("upstream/{branch}"), None));
            let _ = tx.send(BgTaskMsg::SyncFinished {
                op: "sync_fork",
                result,
            });
            if let Some(w) = waker {
                w();
            }
        });
    }

    pub fn fetch_origin(&mut self) {
        if self.sync_busy {
            return;
        }
        self.sync_busy = true;
        let fetching = self.i18n.t(self.locale, "app.status.fetching").to_string();
        self.set_status(fetching, false);
        let done_msg = self.i18n.t(self.locale, "app.status.fetchDone").to_string();
        let repo = self.repo_path.clone();
        let tx = self.bg_tx.clone();
        let waker = self.ui_waker.clone();
        std::thread::spawn(move || {
            let result = forge_core::git::fetch(&repo, Some("origin"), None).map(|_| done_msg);
            let _ = tx.send(BgTaskMsg::SyncFinished { op: "fetch", result });
            if let Some(w) = waker {
                w();
            }
        });
    }

    pub fn pull_origin(&mut self) {
        if self.sync_busy {
            return;
        }
        self.sync_busy = true;
        let pulling = self.i18n.t(self.locale, "app.status.pulling").to_string();
        self.set_status(pulling, false);
        let done_msg = self.i18n.t(self.locale, "app.status.pullDone").to_string();
        let repo = self.repo_path.clone();
        let branch = self.current_branch.clone();
        let tx = self.bg_tx.clone();
        let waker = self.ui_waker.clone();
        std::thread::spawn(move || {
            let result =
                forge_core::git::pull(&repo, Some("origin"), Some(&branch), None, None).map(|_| done_msg);
            let _ = tx.send(BgTaskMsg::SyncFinished { op: "pull", result });
            if let Some(w) = waker {
                w();
            }
        });
    }

    pub fn push_origin(&mut self) {
        if self.sync_busy {
            return;
        }
        self.sync_busy = true;
        let pushing = self.i18n.t(self.locale, "app.status.pushing").to_string();
        self.set_status(pushing, false);
        let done_msg = self.i18n.t(self.locale, "app.status.pushDone").to_string();
        let repo = self.repo_path.clone();
        let branch = self.current_branch.clone();
        let tx = self.bg_tx.clone();
        let waker = self.ui_waker.clone();
        std::thread::spawn(move || {
            let result = forge_core::git::push(&repo, Some("origin"), Some(&branch), None).map(|_| done_msg);
            let _ = tx.send(BgTaskMsg::SyncFinished { op: "push", result });
            if let Some(w) = waker {
                w();
            }
        });
    }

    pub fn pull_rebase(&mut self) {
        if self.sync_busy {
            return;
        }
        self.sync_busy = true;
        let target = format!("origin/{}", self.current_branch);
        let done_msg = self.i18n.t(self.locale, "branchModal.rebasedStatus").to_string();
        let repo = self.repo_path.clone();
        let tx = self.bg_tx.clone();
        let waker = self.ui_waker.clone();
        std::thread::spawn(move || {
            let result = forge_core::git::rebase_branch(&repo, &target).map(|_| done_msg);
            let _ = tx.send(BgTaskMsg::SyncFinished {
                op: "pull_rebase",
                result,
            });
            if let Some(w) = waker {
                w();
            }
        });
    }

    pub fn force_push_lease(&mut self) {
        if self.sync_busy {
            return;
        }
        self.sync_busy = true;
        let branch = self.current_branch.clone();
        let done_msg = self.i18n.t(self.locale, "app.status.forcePushDone").to_string();
        let repo = self.repo_path.clone();
        let tx = self.bg_tx.clone();
        let waker = self.ui_waker.clone();
        std::thread::spawn(move || {
            let result =
                forge_core::git::force_push(&repo, Some("origin"), Some(&branch), None).map(|_| done_msg);
            let _ = tx.send(BgTaskMsg::SyncFinished {
                op: "force_push",
                result,
            });
            if let Some(w) = waker {
                w();
            }
        });
    }

    pub fn push_upstream(&mut self) {
        self.push_origin();
    }

    /// Number of unpushed local tags that `git push --follow-tags` on the current branch will push.
    pub fn effective_follow_tag_count(&self) -> usize {
        if self.remotes.is_empty() {
            return 0;
        }
        let verified_names: HashSet<&str> = self
            .unpushed_tags
            .iter()
            .map(|t| t.name.as_str())
            .collect();
        let mut names: HashSet<&str> = self
            .unpushed_tags
            .iter()
            .filter(|t| t.follows_branch_push())
            .map(|t| t.name.as_str())
            .collect();
        for pending in &self.pending_local_tags {
            if !verified_names.contains(pending.as_str()) {
                names.insert(pending.as_str());
            }
        }
        names.len()
    }

    /// Number of unpushed local tags that `--follow-tags` skips (lightweight or not on current branch).
    pub fn manual_unpushed_tag_count(&self) -> usize {
        if self.remotes.is_empty() {
            return 0;
        }
        self.unpushed_tags
            .iter()
            .filter(|t| !t.follows_branch_push())
            .count()
    }

    pub fn effective_unpushed_tag_count(&self) -> usize {
        if self.remotes.is_empty() {
            return 0;
        }
        let mut names: HashSet<&str> = self
            .unpushed_tags
            .iter()
            .map(|t| t.name.as_str())
            .collect();
        for pending in &self.pending_local_tags {
            names.insert(pending.as_str());
        }
        names.len()
    }

    pub fn open_push_tags_modal(&mut self) {
        self.open_dropdown = None;
        self.modal_error = None;
        self.push_tags_selected = self
            .unpushed_tags
            .iter()
            .map(|t| t.name.clone())
            .collect();
        for pending in &self.pending_local_tags {
            self.push_tags_selected.insert(pending.clone());
        }
        self.active_modal = Some(ModalKind::PushTags);
    }

    pub fn toggle_push_tag_selection(&mut self, tag: &str) {
        if self.push_tags_selected.contains(tag) {
            self.push_tags_selected.remove(tag);
        } else {
            self.push_tags_selected.insert(tag.to_string());
        }
    }

    pub fn push_selected_tags(&mut self) {
        if self.sync_busy {
            return;
        }
        let mut tags: Vec<String> = self
            .unpushed_tags
            .iter()
            .map(|t| t.name.clone())
            .filter(|n| self.push_tags_selected.contains(n))
            .collect();
        for pending in &self.pending_local_tags {
            if self.push_tags_selected.contains(pending) && !tags.contains(pending) {
                tags.push(pending.clone());
            }
        }
        if tags.is_empty() {
            self.modal_error = Some(self.i18n.t(self.locale, "hgModal.pushTagsNoneSelected").to_string());
            return;
        }
        self.active_modal = None;
        self.modal_error = None;
        self.sync_busy = true;
        let count_s = tags.len().to_string();
        let pushing = self.i18n.t_with(self.locale, "app.status.pushingTags", &[("count", &count_s)]);
        self.set_status(pushing, false);
        let done_msg = self.i18n.t_with(self.locale, "app.status.pushTagsDone", &[("count", &count_s)]);
        let repo = self.repo_path.clone();
        let tx = self.bg_tx.clone();
        let waker = self.ui_waker.clone();
        std::thread::spawn(move || {
            let result = forge_core::git::push_tags(&repo, Some("origin"), &tags, None).map(|_| done_msg);
            let _ = tx.send(BgTaskMsg::SyncFinished {
                op: "push_tags",
                result,
            });
            if let Some(w) = waker {
                w();
            }
        });
    }

    pub fn push_single_tag(&mut self, tag_name: &str) {
        if self.sync_busy {
            return;
        }
        let tag = tag_name.trim().to_string();
        if tag.is_empty() {
            return;
        }
        self.sync_busy = true;
        let pushing = self.i18n.t_with(self.locale, "app.status.pushingTag", &[("tag", &tag)]);
        self.set_status(pushing, false);
        let done_msg = self.i18n.t_with(self.locale, "app.status.pushTagDone", &[("tag", &tag)]);
        let repo = self.repo_path.clone();
        let tx = self.bg_tx.clone();
        let waker = self.ui_waker.clone();
        std::thread::spawn(move || {
            let result = forge_core::git::push_tags(&repo, Some("origin"), &[tag], None).map(|_| done_msg);
            let _ = tx.send(BgTaskMsg::SyncFinished {
                op: "push_tags",
                result,
            });
            if let Some(w) = waker {
                w();
            }
        });
    }

    pub fn mark_local_tag_pending(&mut self, tag: &str) {
        if self.remotes.is_empty() {
            return;
        }
        let trimmed = tag.trim();
        if !trimmed.is_empty() {
            self.pending_local_tags.insert(trimmed.to_string());
        }
    }

    pub fn unmark_local_tag_pending(&mut self, tag: &str) {
        let trimmed = tag.trim();
        self.pending_local_tags.remove(trimmed);
        self.unpushed_tags.retain(|t| t.name != trimmed);
    }

    pub fn check_unpushed_tags_async(&mut self) {
        if self.unpushed_tags_busy || self.repo_path.is_empty() || self.remotes.is_empty() {
            return;
        }
        if self.tags.is_empty() {
            self.unpushed_tags.clear();
            self.pending_local_tags.clear();
            self.warn_remaining_tags_after_push = false;
            return;
        }
        self.unpushed_tags_busy = true;
        let repo = self.repo_path.clone();
        let tx = self.bg_tx.clone();
        let waker = self.ui_waker.clone();
        std::thread::spawn(move || {
            let result = forge_core::git::list_unpushed_tags(&repo, None, None);
            let _ = tx.send(BgTaskMsg::UnpushedTagsLoaded {
                repo_path: repo,
                result,
            });
            if let Some(w) = waker {
                w();
            }
        });
    }

    pub fn repo_display_with_folder(&self, repo_path: &str) -> (String, Option<String>) {
        let folder = repo_path
            .trim_end_matches(['/', '\\'])
            .rsplit(['/', '\\'])
            .next()
            .filter(|s| !s.is_empty())
            .unwrap_or(repo_path)
            .to_string();
        if let Some(alias) = self.prefs.repo_aliases.get(repo_path) {
            let trimmed = alias.trim();
            if !trimmed.is_empty() {
                let folder_opt = if trimmed == folder { None } else { Some(folder) };
                return (trimmed.to_string(), folder_opt);
            }
        }
        (folder, None)
    }

    pub fn format_all_error_logs(&self) -> String {
        let mut out = format!("Forge Desktop v{}\n", env!("CARGO_PKG_VERSION"));
        if self.error_logs.is_empty() {
            return out;
        }
        let count_s = self.error_logs.len().to_string();
        out.push_str(&format!("{}\n", self.i18n.t_with(self.locale, "statusMsg.totalErrorLogs", &[("count", &count_s)])));
        out.push_str("----------------------------------------\n");
        for (idx, entry) in self.error_logs.iter().enumerate() {
            out.push_str(&format!("[{}] {}\n", idx + 1, entry));
        }
        out
    }

    pub fn refresh_check_runs_async(&mut self) {
        if self.ci_rate_limited || self.commits.is_empty() || self.remote_infos.is_empty() {
            return;
        }
        let origin = self
            .remote_infos
            .iter()
            .find(|r| r.name == "origin")
            .or_else(|| self.remote_infos.first());
        let Some(parsed) = origin.and_then(|r| forge_core::git::providers::parse_hosting_repo(&r.url))
        else {
            return;
        };
        let pushed_shas: Vec<String> = self
            .commits
            .iter()
            .filter(|c| c.info.is_pushed)
            .take(12)
            .map(|c| c.info.sha.clone())
            .filter(|sha| !self.check_runs_map.contains_key(sha))
            .collect();
        if pushed_shas.is_empty() {
            return;
        }
        self.ci_fetch_generation = self.ci_fetch_generation.wrapping_add(1);
        let fetch_gen = self.ci_fetch_generation;
        let repo_path = self.repo_path.clone();
        let mgr = self.account_manager.clone();
        let tx = self.bg_tx.clone();
        let waker = self.ui_waker.clone();

        std::thread::spawn(move || {
            for sha in pushed_shas {
                match forge_core::git::providers::get_provider_commit_check_runs(
                    &mgr,
                    &parsed.host,
                    &parsed.namespace,
                    &parsed.repo,
                    &sha,
                    Some(&repo_path),
                ) {
                    Ok(runs) => {
                        let summary = if runs.is_empty() {
                            None
                        } else {
                            let failed = runs.iter().find(|r| {
                                matches!(r.conclusion.as_deref(), Some("failure" | "timed_out"))
                            });
                            let pending = runs.iter().find(|r| r.status != "completed");
                            if let Some(f) = failed {
                                Some(CiStatusSummary {
                                    status: "completed".into(),
                                    conclusion: Some("failure".into()),
                                    html_url: f.html_url.clone(),
                                })
                            } else if let Some(p) = pending {
                                Some(CiStatusSummary {
                                    status: p.status.clone(),
                                    conclusion: p.conclusion.clone(),
                                    html_url: p.html_url.clone(),
                                })
                            } else {
                                Some(CiStatusSummary {
                                    status: "completed".into(),
                                    conclusion: Some("success".into()),
                                    html_url: runs.first().and_then(|r| r.html_url.clone()),
                                })
                            }
                        };
                        let _ = tx.send(BgTaskMsg::CommitCheckRunsLoaded {
                            generation: fetch_gen,
                            sha,
                            summary,
                            rate_limited: false,
                        });
                    }
                    Err(err) => {
                        let lower = err.to_ascii_lowercase();
                        let rl = lower.contains("rate limit") || lower.contains("403");
                        let _ = tx.send(BgTaskMsg::CommitCheckRunsLoaded {
                            generation: fetch_gen,
                            sha,
                            summary: None,
                            rate_limited: rl,
                        });
                        if rl {
                            break;
                        }
                    }
                }
            }
            if let Some(w) = waker {
                w();
            }
        });
    }

    pub fn handle_git_sync_error(&mut self, err: &str) {
        let lower = err.to_ascii_lowercase();
        self.modal_error = Some(err.to_string());
        if lower.contains("divergent") || lower.contains("need to specify how to reconcile") {
            self.modal_option = 0;
            self.active_modal = Some(ModalKind::DivergentBranches);
        } else if lower.contains("non-fast-forward") || lower.contains("fetch first") {
            self.active_modal = Some(ModalKind::PullFirst);
        } else if lower.contains("protected branch") || lower.contains("gh006") {
            self.active_modal = Some(ModalKind::ProtectedBranch);
        } else if lower.contains("exceeds github") || lower.contains("large file") || lower.contains("gh001") {
            self.active_modal = Some(ModalKind::LargeFile);
        } else if lower.contains("push protection") || lower.contains("gh013") || lower.contains("gh008") {
            self.active_modal = Some(ModalKind::SecretProtection);
        } else if lower.contains("workflow") && lower.contains("scope") {
            self.active_modal = Some(ModalKind::WorkflowScope);
        } else if lower.contains("saml") {
            self.active_modal = Some(ModalKind::SamlAuth);
        } else if lower.contains("publickey") || (lower.contains("ssh") && lower.contains("permission denied")) {
            self.active_modal = Some(ModalKind::SshRemoteSwitch);
        } else if lower.contains("does not support this repository's hash algorithm")
            || lower.contains("incompatible object format")
        {
            let msg = self.i18n.t(self.locale, "gitErrors.hashAlgorithmMismatch").to_string();
            self.modal_error = Some(msg.clone());
            self.set_status(msg, true);
        } else if lower.contains("conflict") || lower.contains("merge_head") {
            if let Some(cf) = self.files.iter().find(|f| f.is_conflict).map(|f| f.path.clone()) {
                self.open_conflict_editor(&cf);
            } else {
                self.active_modal = Some(ModalKind::ConflictEditor);
            }
        } else {
            self.set_status(err.to_string(), true);
        }
    }
}

pub fn parse_unified_diff(raw: &str) -> Vec<DiffLine> {
    let mut lines = Vec::new();
    let mut old_ln = 0usize;
    let mut new_ln = 0usize;
    for line in raw.lines() {
        if line.starts_with("@@") {
            if let Some(rest) = line.strip_prefix("@@ -") {
                let parts: Vec<&str> = rest.split_whitespace().collect();
                if let Some(old_part) = parts.first() {
                    old_ln = old_part
                        .split(',')
                        .next()
                        .and_then(|s| s.parse::<usize>().ok())
                        .unwrap_or(1);
                }
                if let Some(new_part) = parts.get(1).and_then(|s| s.strip_prefix('+')) {
                    new_ln = new_part
                        .split(',')
                        .next()
                        .and_then(|s| s.parse::<usize>().ok())
                        .unwrap_or(1);
                }
            }
            lines.push(DiffLine {
                kind: DiffLineKind::Header,
                old_line: None,
                new_line: None,
                content: line.to_string(),
            });
        } else if line.starts_with('+') && !line.starts_with("+++") {
            lines.push(DiffLine {
                kind: DiffLineKind::Added,
                old_line: None,
                new_line: Some(new_ln),
                content: line[1..].to_string(),
            });
            new_ln += 1;
        } else if line.starts_with('-') && !line.starts_with("---") {
            lines.push(DiffLine {
                kind: DiffLineKind::Removed,
                old_line: Some(old_ln),
                new_line: None,
                content: line[1..].to_string(),
            });
            old_ln += 1;
        } else if !line.starts_with("diff ")
            && !line.starts_with("index ")
            && !line.starts_with("---")
            && !line.starts_with("+++")
        {
            let content = line.strip_prefix(' ').unwrap_or(line).to_string();
            lines.push(DiffLine {
                kind: DiffLineKind::Context,
                old_line: Some(old_ln),
                new_line: Some(new_ln),
                content,
            });
            old_ln += 1;
            new_ln += 1;
        }
    }
    lines
}

pub fn load_commit_decoded_images(
    repo: &str,
    sha: &str,
    file_path: &str,
    old_path: Option<&str>,
) -> (Option<crate::utils::DecodedImage>, Option<crate::utils::DecodedImage>) {
    let Ok(raw_img) = forge_core::git::get_commit_image_bytes(repo, sha, file_path, old_path) else {
        return (None, None);
    };
    let ext = raw_img.extension;
    let old_img = raw_img
        .old_bytes
        .as_deref()
        .and_then(|b| crate::utils::decode_image_bytes(b, &ext));
    let new_img = raw_img
        .new_bytes
        .as_deref()
        .and_then(|b| crate::utils::decode_image_bytes(b, &ext));
    (old_img, new_img)
}

pub fn load_compare_decoded_images(
    repo: &str,
    base: &str,
    target: &str,
    file_path: &str,
    old_path: Option<&str>,
    three_dot: bool,
) -> (Option<crate::utils::DecodedImage>, Option<crate::utils::DecodedImage>) {
    let Ok(raw_img) =
        forge_core::git::get_compare_image_bytes(repo, base, target, file_path, old_path, three_dot)
    else {
        return (None, None);
    };
    let ext = raw_img.extension;
    let old_img = raw_img
        .old_bytes
        .as_deref()
        .and_then(|b| crate::utils::decode_image_bytes(b, &ext));
    let new_img = raw_img
        .new_bytes
        .as_deref()
        .and_then(|b| crate::utils::decode_image_bytes(b, &ext));
    (old_img, new_img)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExternalEditorStatus {
    pub label: String,
    pub is_ready: bool,
    pub tooltip: String,
}

pub fn resolve_external_editor_status(
    configured: &str,
    available: &[AvailableEditor],
    has_target: bool,
    i18n: &I18n,
    locale: Locale,
) -> ExternalEditorStatus {
    let raw = configured.trim();
    let is_system = raw.is_empty() || raw.eq_ignore_ascii_case("system") || raw.eq_ignore_ascii_case("default");

    let (label, is_installed, is_valid_custom) = if is_system {
        (i18n.t(locale, "app.tooltip.editorSystemDefault").to_string(), true, true)
    } else if let Some(ed) = available.iter().find(|e| e.id.eq_ignore_ascii_case(raw)) {
        (ed.label.clone(), ed.is_installed, true)
    } else {
        // Not matched against known presets: treat as custom command/path
        let valid = forge_core::system::validate_editor_command(raw).is_ok();
        let exists = valid && (
            if raw.contains('/') || raw.contains('\\') {
                std::path::Path::new(raw).is_file()
            } else {
                // If editor discovery hasn't finished yet, don't falsely disable known presets
                if available.is_empty() {
                    true
                } else {
                    forge_core::system::find_executable(raw).is_some()
                }
            }
        );
        let friendly = std::path::Path::new(raw)
            .file_name()
            .and_then(|n| n.to_str())
            .filter(|s| !s.is_empty())
            .unwrap_or(raw)
            .to_string();
        (friendly, exists, valid)
    };

    if !has_target {
        return ExternalEditorStatus {
            label,
            is_ready: false,
            tooltip: i18n.t(locale, "app.tooltip.noRepo").to_string(),
        };
    }

    if !is_valid_custom {
        return ExternalEditorStatus {
            label,
            is_ready: false,
            tooltip: i18n.t(locale, "app.tooltip.editorUnconfigured").to_string(),
        };
    }

    if !is_installed {
        return ExternalEditorStatus {
            tooltip: i18n.t_with(locale, "app.tooltip.editorNotInstalled", &[("editor", &label)]),
            label,
            is_ready: false,
        };
    }

    ExternalEditorStatus {
        tooltip: i18n.t_with(locale, "app.tooltip.editorOpen", &[("editor", &label)]),
        label,
        is_ready: true,
    }
}

pub fn resolve_ai_config_status(
    config: Option<&AiConfigPublic>,
    i18n: &I18n,
    locale: Locale,
) -> (bool, String) {
    if let Some(cfg) = config {
        let has_endpoint = !cfg.endpoint.trim().is_empty();
        let has_model = !cfg.model.trim().is_empty();
        if has_endpoint && has_model && cfg.has_api_key {
            let tip = i18n.t_with(locale, "app.tooltip.aiReady", &[("model", cfg.model.trim())]);
            return (true, tip);
        }
    }
    (false, i18n.t(locale, "app.tooltip.aiNotConfigured").to_string())
}

/// Canonical key representing the active History column order for memoization.
pub fn history_col_order_key(order: &[&str]) -> String {
    order.join(",")
}

#[cfg(test)]
mod status_tooltip_tests {
    use super::*;

    fn sample_editors() -> Vec<AvailableEditor> {
        vec![
            AvailableEditor {
                id: "system".into(),
                label: "Default Aplikasi Sistem".into(),
                path: None,
                is_installed: true,
                is_detected: true,
                supports_folders: true,
                is_cli: false,
            },
            AvailableEditor {
                id: "code".into(),
                label: "Visual Studio Code".into(),
                path: Some("code".into()),
                is_installed: true,
                is_detected: true,
                supports_folders: true,
                is_cli: false,
            },
            AvailableEditor {
                id: "cursor".into(),
                label: "Cursor".into(),
                path: None,
                is_installed: false,
                is_detected: false,
                supports_folders: true,
                is_cli: false,
            },
        ]
    }

    #[test]
    fn external_editor_status_system_default_is_ready() {
        let i18n = I18n::new();
        let st = resolve_external_editor_status("system", &sample_editors(), true, &i18n, Locale::En);
        assert!(st.is_ready);
        assert_eq!(st.label, "System Default");
        assert_eq!(st.tooltip, "Open in System Default");

        let st_id = resolve_external_editor_status("", &sample_editors(), true, &i18n, Locale::Id);
        assert!(st_id.is_ready);
        assert_eq!(st_id.label, "Default Sistem");
        assert_eq!(st_id.tooltip, "Buka di Default Sistem");
    }

    #[test]
    fn external_editor_status_installed_and_uninstalled_presets() {
        let i18n = I18n::new();
        let code = resolve_external_editor_status("code", &sample_editors(), true, &i18n, Locale::En);
        assert!(code.is_ready);
        assert_eq!(code.label, "Visual Studio Code");
        assert_eq!(code.tooltip, "Open in Visual Studio Code");

        let cursor = resolve_external_editor_status("cursor", &sample_editors(), true, &i18n, Locale::En);
        assert!(!cursor.is_ready);
        assert_eq!(cursor.label, "Cursor");
        assert!(cursor.tooltip.contains("not installed"));
    }

    #[test]
    fn external_editor_status_no_repo_and_invalid_custom() {
        let i18n = I18n::new();
        let no_repo = resolve_external_editor_status("code", &sample_editors(), false, &i18n, Locale::En);
        assert!(!no_repo.is_ready);
        assert_eq!(no_repo.tooltip, "Open a repository first");

        let bad = resolve_external_editor_status("code && calc", &sample_editors(), true, &i18n, Locale::En);
        assert!(!bad.is_ready);
    }

    #[test]
    fn ai_config_status_requires_endpoint_model_and_key() {
        let i18n = I18n::new();
        assert!(!resolve_ai_config_status(None, &i18n, Locale::En).0);

        let incomplete = AiConfigPublic {
            provider_kind: AiProviderKind::OpenaiCompatible,
            endpoint: "https://api.openai.com/v1".into(),
            model: "gpt-4o-mini".into(),
            system_prompt: String::new(),
            max_tokens: 1200,
            has_api_key: false,
            api_key_preview: String::new(),
            memory_only: false,
        };
        assert!(!resolve_ai_config_status(Some(&incomplete), &i18n, Locale::En).0);

        let ready = AiConfigPublic {
            has_api_key: true,
            ..incomplete
        };
        let (ok, tip) = resolve_ai_config_status(Some(&ready), &i18n, Locale::En);
        assert!(ok);
        assert!(tip.contains("gpt-4o-mini"));
    }

    #[test]
    fn history_col_order_key_changes_when_reordered() {
        let a = history_col_order_key(&["graph", "commit", "changes", "author", "date", "sha"]);
        let b = history_col_order_key(&["graph", "commit", "changes", "author", "sha", "date"]);
        assert_ne!(a, b);
    }
}

/// Computes a lightweight metadata fingerprint of local `.git` files (HEAD, index, refs, logs)
/// without spawning any `git` subprocess. Used for realtime auto-refresh detection.
pub fn compute_local_repo_fingerprint(repo: &str) -> Option<u64> {
    use std::hash::{Hash, Hasher};
    if repo.trim().is_empty() {
        return None;
    }
    let git_dir = std::path::Path::new(repo).join(".git");
    let resolved_git_dir = if git_dir.is_dir() {
        git_dir
    } else if git_dir.is_file() {
        let content = std::fs::read_to_string(&git_dir).ok()?;
        let rest = content.trim().strip_prefix("gitdir:")?.trim();
        let p = std::path::Path::new(rest);
        if p.is_absolute() {
            p.to_path_buf()
        } else {
            std::path::Path::new(repo).join(p)
        }
    } else {
        return None;
    };

    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    let hash_file = |h: &mut std::collections::hash_map::DefaultHasher, path: &std::path::Path| {
        path.hash(h);
        if let Ok(meta) = std::fs::metadata(path) {
            meta.len().hash(h);
            if let Ok(mod_t) = meta.modified() {
                if let Ok(dur) = mod_t.duration_since(std::time::UNIX_EPOCH) {
                    dur.as_nanos().hash(h);
                }
            }
        }
    };

    for rel in ["HEAD", "index", "packed-refs", "logs/HEAD"] {
        hash_file(&mut hasher, &resolved_git_dir.join(rel));
    }

    let hash_dir_shallow =
        |h: &mut std::collections::hash_map::DefaultHasher, dir: &std::path::Path| {
            if let Ok(entries) = std::fs::read_dir(dir) {
                let mut paths: Vec<std::path::PathBuf> =
                    entries.filter_map(|e| e.ok().map(|e| e.path())).collect();
                paths.sort();
                for p in paths {
                    hash_file(h, &p);
                }
            }
        };

    hash_dir_shallow(&mut hasher, &resolved_git_dir.join("refs/heads"));
    hash_dir_shallow(&mut hasher, &resolved_git_dir.join("refs/tags"));
    Some(hasher.finish())
}
