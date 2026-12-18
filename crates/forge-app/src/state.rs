use crate::components::commit_graph::{compute_commit_graph, GraphRowLayout};
use crate::utils::{app_data_dir, load_prefs, save_prefs, set_text_edit, AppPrefs};
use forge_core::ai::{AiConfigPublic, AiManager, AiProviderKind, SaveAiConfigInput};
use forge_core::diagnostics::DiagnosticReport;
use forge_core::git::github::{IssueInfo, PullRequestInfo};
use forge_core::git::history::BlameLine;
use forge_core::git::time_machine::ReflogEntry;
use forge_core::git::{
    AccountManager, AccountOverview, AccountProfile, AheadBehind, BranchInfo,
    BranchSwitchPreview, CommitDetail, CommitInfo, CompareSummary, ConflictFileData,
    InteractiveRebasePlan, RemoteInfo, RepoConfig, RepoQuickSummary, RepoStatus, SubmoduleInfo,
    WorktreeInfo,
};
use forge_core::terminal::TerminalManager;
use forge_core::updater::AppUpdateInfo;
use forge_i18n::{I18n, Locale};
use forge_theme::{ForgeTokens, Skin, ThemeMode};
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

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

    pub fn label(self) -> &'static str {
        match self {
            Self::Comfortable => "Comfortable (34px)",
            Self::Compact => "Compact (28px)",
            Self::Dense => "Dense (24px)",
        }
    }

    pub fn next(self) -> Self {
        match self {
            Self::Comfortable => Self::Compact,
            Self::Compact => Self::Dense,
            Self::Dense => Self::Comfortable,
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
    EmojiPicker,
    TerminalShell,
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
    SquashCommits,
    InteractiveRebase,
    RewordCommit,
    PullRequests,
    AiAssistant,
    Settings,
    Confirm,
}

impl ModalKind {
    pub const ALL: [Self; 34] = [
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
            Self::Accounts => "wsModal.titleAuth",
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
            Self::SquashCommits => "hgModal.titleSquash",
            Self::InteractiveRebase => "interactiveRebase.title",
            Self::RewordCommit => "hgModal.titleReword",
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
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum WorkspaceModalTab {
    #[default]
    Open,
    Clone,
    Init,
    Remotes,
    Accounts,
    Diagnostics,
    Logs,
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
pub enum HistoryGithubTab {
    #[default]
    PullRequests,
    Issues,
    CreateTag,
    Squash,
    InteractiveRebase,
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

#[derive(Debug, Clone)]
pub struct TransitionState {
    pub sidebar_progress: f32,
    pub terminal_progress: f32,
    pub overlay_progress: f32,
    pub view_progress: f32,
    pub last_view: ActiveView,
}

impl Default for TransitionState {
    fn default() -> Self {
        Self {
            sidebar_progress: 0.0,
            terminal_progress: 0.0,
            overlay_progress: 0.0,
            view_progress: 1.0,
            last_view: ActiveView::Changes,
        }
    }
}

impl TransitionState {
    pub fn ease_out_cubic(t: f32) -> f32 {
        let t = t.clamp(0.0, 1.0);
        1.0 - (1.0 - t).powi(3)
    }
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
    pub remotes: Vec<String>,
    pub remote_infos: Vec<RemoteInfo>,
    pub ahead: usize,
    pub behind: usize,
    pub ahead_behind: AheadBehind,
    pub provider: String,
    pub roadmap: crate::views::roadmap_panels::RoadmapPanelsState,
    pub window_size: [f32; 2],

    // Preferences & theme
    pub prefs: AppPrefs,
    pub skin: Skin,
    pub theme_mode: ThemeMode,
    pub locale: Locale,
    pub i18n: I18n,

    // Navigation & layout
    pub sidebar_open: bool,
    pub active_view: ActiveView,
    pub panel_order_reversed: bool,
    pub workspace_commit_above_files: bool,
    pub workspace_divider_pct: f32,
    pub workspace_vertical_pct: f32,
    pub history_detail_pct: f32,
    pub history_files_w: f32,
    pub commit_panel_height: f32,
    pub show_file_panel: bool,
    pub show_commit_panel: bool,
    pub show_diff_panel: bool,
    pub transitions: TransitionState,
    pub pending_init_repo: Option<String>,
    pub repo_hooks: Option<forge_core::git::GitHooksInfo>,
    pub hosting_web_url: Option<String>,

    // Changes & Commit Box
    pub files: Vec<FileChange>,
    pub changes_filter: ChangesFilter,
    pub selected_file: Option<String>,
    pub selected_files_checked: HashSet<String>,
    pub commit_prefix: String,
    pub commit_summary: String,
    pub commit_summary_edit: rune::TextEdit,
    pub commit_body: String,
    pub commit_body_edit: rune::TextEdit,
    pub show_description: bool,
    pub show_co_author: bool,
    pub co_author_name_edit: rune::TextEdit,
    pub co_author_email_edit: rune::TextEdit,
    pub show_conventional_form: bool,
    pub conventional_type: String,
    pub conventional_scope_edit: rune::TextEdit,
    pub conventional_breaking: bool,
    pub use_emoji_commit: bool,
    pub amend_mode: bool,

    // Diff View
    pub diff_mode: DiffMode,
    pub ignore_whitespace: bool,
    pub show_rendered_markdown: bool,
    pub is_image_diff: bool,
    pub image_diff_mode: ImageDiffMode,
    pub diff_wrap: bool,
    pub diff_full_loaded: bool,
    pub diff_insertions: usize,
    pub diff_deletions: usize,
    pub selected_hunk: Option<usize>,
    pub selected_diff_lines: HashSet<usize>,
    pub diff_lines: Vec<DiffLine>,

    // History View
    pub commits: Vec<HistoryRow>,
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

    // Terminal Drawer
    pub terminal_open: bool,
    pub terminal_maximized: bool,
    pub terminal_shell: String,
    pub terminal_input: String,
    pub terminal_input_edit: rune::TextEdit,
    pub terminal_lines: Vec<String>,
    pub terminal_manager: Arc<TerminalManager>,

    // Overlays: Dropdowns, Popovers, Context Menu, Command Palette
    pub open_dropdown: Option<DropdownId>,
    pub dropdown_anchors: HashMap<DropdownId, AnchorRect>,
    pub dropdown_menu_sizes: HashMap<DropdownId, [f32; 2]>,
    pub dropdown_search_edit: rune::TextEdit,
    pub dropdown_highlight: usize,
    pub sync_popover_open: bool,
    pub command_palette_open: bool,
    pub command_query: String,
    pub command_query_edit: rune::TextEdit,
    pub command_palette_highlight: usize,
    pub context_menu: ContextMenuState,
    pub autocomplete_kind: Option<&'static str>,
    pub autocomplete_target: &'static str,
    pub autocomplete_query: String,

    // Active Modal & Modal-specific State
    pub active_modal: Option<ModalKind>,
    pub modal_tab: usize,
    pub modal_input_1: String,
    pub modal_input_1_edit: rune::TextEdit,
    pub modal_input_2: String,
    pub modal_input_2_edit: rune::TextEdit,
    pub modal_input_3_edit: rune::TextEdit,
    pub modal_option: usize,
    pub modal_bool_1: bool,
    pub modal_error: Option<String>,

    // Branch & Carry modal state
    pub branch_modal_tab: BranchModalTab,
    pub branch_search_edit: rune::TextEdit,
    pub branch_rename_target: Option<String>,
    pub branch_rename_remote: bool,
    pub branch_delete_remote: bool,
    pub branch_hovered: Option<String>,
    pub branch_divergence_map: HashMap<String, AheadBehind>,
    pub branch_switch_target: String,
    pub branch_switch_preview: Option<BranchSwitchPreview>,
    pub branch_carry_conflict: bool,
    pub branch_carry_stash_ref: Option<String>,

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
    pub workspace_tab: WorkspaceModalTab,
    pub init_object_format: String, // "sha1" | "sha256"
    pub init_gitignore: String,
    pub init_auto_commit: bool,
    pub init_remote_url_edit: rune::TextEdit,
    pub init_commit_msg_edit: rune::TextEdit,
    pub publish_private: bool,
    pub publish_desc_edit: rune::TextEdit,
    pub active_alias_repo: Option<String>,
    pub repo_summaries: HashMap<String, RepoQuickSummary>,
    pub history_github_tab: HistoryGithubTab,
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
    pub ai_manager: AiManager,
    pub ai_config: Option<AiConfigPublic>,
    pub ai_task: String,
    pub ai_response: String,
    pub ai_provider_kind: AiProviderKind,
    pub ai_endpoint_edit: rune::TextEdit,
    pub ai_model_edit: rune::TextEdit,
    pub ai_apikey_edit: rune::TextEdit,
    pub settings_tab: SettingsTab,
    pub repo_config: RepoConfig,
    pub global_config: RepoConfig,
    pub settings_name_edit: rune::TextEdit,
    pub settings_email_edit: rune::TextEdit,
    pub settings_global_name_edit: rune::TextEdit,
    pub settings_global_email_edit: rune::TextEdit,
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
}

impl Default for ForgeAppState {
    fn default() -> Self {
        let data_dir = app_data_dir();
        Self {
            repo_name: "forge-desktop".into(),
            repo_path: ".".into(),
            current_branch: "main".into(),
            repo_status: None,
            branches: Vec::new(),
            branch_infos: Vec::new(),
            stashes: Vec::new(),
            tags: Vec::new(),
            remotes: Vec::new(),
            remote_infos: Vec::new(),
            ahead: 0,
            behind: 0,
            ahead_behind: AheadBehind::default(),
            provider: "github".into(),
            roadmap: crate::views::roadmap_panels::RoadmapPanelsState::default(),
            window_size: [1280.0, 800.0],

            prefs: AppPrefs::default(),
            skin: Skin::Neobrutalism,
            theme_mode: ThemeMode::Light,
            locale: Locale::En,
            i18n: I18n::new(),

            sidebar_open: false,
            active_view: ActiveView::Changes,
            panel_order_reversed: false,
            workspace_commit_above_files: false,
            workspace_divider_pct: 0.34,
            workspace_vertical_pct: 0.56,
            history_detail_pct: 0.38,
            history_files_w: 240.0,
            commit_panel_height: 250.0,
            show_file_panel: true,
            show_commit_panel: true,
            show_diff_panel: true,
            transitions: TransitionState::default(),
            pending_init_repo: None,
            repo_hooks: None,
            hosting_web_url: None,

            files: Vec::new(),
            changes_filter: ChangesFilter::All,
            selected_file: None,
            selected_files_checked: HashSet::new(),
            commit_prefix: String::new(),
            commit_summary: String::new(),
            commit_summary_edit: rune::TextEdit::default(),
            commit_body: String::new(),
            commit_body_edit: rune::TextEdit::default(),
            show_description: true,
            show_co_author: false,
            co_author_name_edit: rune::TextEdit::default(),
            co_author_email_edit: rune::TextEdit::default(),
            show_conventional_form: false,
            conventional_type: "feat".into(),
            conventional_scope_edit: rune::TextEdit::default(),
            conventional_breaking: false,
            use_emoji_commit: false,
            amend_mode: false,

            diff_mode: DiffMode::Unified,
            ignore_whitespace: false,
            show_rendered_markdown: false,
            is_image_diff: false,
            image_diff_mode: ImageDiffMode::TwoUp,
            diff_wrap: true,
            diff_full_loaded: false,
            diff_insertions: 0,
            diff_deletions: 0,
            selected_hunk: None,
            selected_diff_lines: HashSet::new(),
            diff_lines: Vec::new(),

            commits: Vec::new(),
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

            terminal_open: false,
            terminal_maximized: false,
            terminal_shell: if cfg!(windows) { "powershell".into() } else { "bash".into() },
            terminal_input: String::new(),
            terminal_input_edit: rune::TextEdit::default(),
            terminal_lines: Vec::new(),
            terminal_manager: Arc::new(TerminalManager::new()),

            open_dropdown: None,
            dropdown_anchors: HashMap::new(),
            dropdown_menu_sizes: HashMap::new(),
            dropdown_search_edit: rune::TextEdit::default(),
            dropdown_highlight: 0,
            sync_popover_open: false,
            command_palette_open: false,
            command_query: String::new(),
            command_query_edit: rune::TextEdit::default(),
            command_palette_highlight: 0,
            context_menu: ContextMenuState::default(),
            autocomplete_kind: None,
            autocomplete_target: "summary",
            autocomplete_query: String::new(),

            active_modal: None,
            modal_tab: 0,
            modal_input_1: String::new(),
            modal_input_1_edit: rune::TextEdit::default(),
            modal_input_2: String::new(),
            modal_input_2_edit: rune::TextEdit::default(),
            modal_input_3_edit: rune::TextEdit::default(),
            modal_option: 0,
            modal_bool_1: false,
            modal_error: None,

            branch_modal_tab: BranchModalTab::All,
            branch_search_edit: rune::TextEdit::default(),
            branch_rename_target: None,
            branch_rename_remote: false,
            branch_delete_remote: false,
            branch_hovered: None,
            branch_divergence_map: HashMap::new(),
            branch_switch_target: String::new(),
            branch_switch_preview: None,
            branch_carry_conflict: false,
            branch_carry_stash_ref: None,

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

            workspace_tab: WorkspaceModalTab::Open,
            init_object_format: "sha1".into(),
            init_gitignore: "None".into(),
            init_auto_commit: false,
            init_remote_url_edit: rune::TextEdit::default(),
            init_commit_msg_edit: rune::TextEdit::default(),
            publish_private: true,
            publish_desc_edit: rune::TextEdit::default(),
            active_alias_repo: None,
            repo_summaries: HashMap::new(),
            history_github_tab: HistoryGithubTab::PullRequests,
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
            ai_manager: AiManager::new(data_dir.clone()),
            ai_config: None,
            ai_task: "commit_message".into(),
            ai_response: String::new(),
            ai_provider_kind: AiProviderKind::OpenaiCompatible,
            ai_endpoint_edit: rune::TextEdit::default(),
            ai_model_edit: rune::TextEdit::default(),
            ai_apikey_edit: rune::TextEdit::default(),
            settings_tab: SettingsTab::Git,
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
            auth_pat_edit: rune::TextEdit::default(),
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
        }
    }
}

impl ForgeAppState {
    pub fn startup() -> Self {
        let mut state = Self::default();
        let prefs = load_prefs();
        state.skin = prefs.skin;
        state.theme_mode = prefs.theme_mode;
        state.locale = prefs.locale;
        state.panel_order_reversed = prefs.panel_order_reversed;
        state.workspace_commit_above_files = prefs.workspace_commit_above_files;
        state.workspace_divider_pct = prefs.workspace_divider_pct.clamp(0.20, 0.70);
        state.workspace_vertical_pct = prefs.workspace_vertical_pct.clamp(0.25, 0.80);
        state.history_detail_pct = prefs.history_detail_pct.clamp(0.20, 0.75);
        state.history_files_w = prefs.history_files_w.clamp(140.0, 480.0);
        state.update_channel = prefs.update_channel.clone();
        state.prefs = prefs;
        state.runtime_info = Some(forge_core::updater::get_app_runtime_info());
        state.ai_config = state.ai_manager.get_config().ok();
        if let Some(cfg) = &state.ai_config {
            state.ai_provider_kind = cfg.provider_kind;
            set_text_edit(&mut state.ai_endpoint_edit, &cfg.endpoint);
            set_text_edit(&mut state.ai_model_edit, &cfg.model);
        }
        state.try_open_startup_repo(".");
        state.refresh_recent_repo_summaries();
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
        self.prefs.update_channel = self.update_channel.clone();
        save_prefs(&self.prefs);
    }

    pub fn refresh_recent_repo_summaries(&mut self) {
        if !self.prefs.recent_repos.is_empty() {
            self.repo_summaries =
                forge_core::git::batch_inspect_repo_summaries(&self.prefs.recent_repos);
        }
    }

    pub fn set_status(&mut self, msg: impl Into<String>, is_error: bool) {
        let msg = msg.into();
        if is_error {
            self.error_logs.insert(0, msg.clone());
            if self.error_logs.len() > 100 {
                self.error_logs.truncate(100);
            }
        }
        self.status_message = msg;
        self.status_is_error = is_error;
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
            self.refresh_repo();
            self.refresh_recent_repo_summaries();
            self.set_status(format!("Opened {}", self.repo_name), false);
        } else {
            self.repo_status = None;
            self.repo_hooks = None;
            self.hosting_web_url = None;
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
            self.status_message = "Ready (no repository opened)".into();
            self.status_is_error = false;
        }
    }

    pub fn refresh_repo(&mut self) {
        let repo = self.repo_path.clone();
        if let Ok(status) = forge_core::git::inspect(&repo) {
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

        if let Ok(branches) = forge_core::git::list_branches(&repo) {
            self.branches = branches
                .iter()
                .filter(|b| !b.is_remote)
                .map(|b| b.name.clone())
                .collect();
            self.branch_infos = branches;
        }

        if let Ok(stashes) = forge_core::git::list_stashes(&repo) {
            self.stashes = stashes;
        }

        if let Ok(tags) = forge_core::git::list_tags(&repo) {
            self.tags = tags;
        }

        if let Ok(remotes) = forge_core::git::list_remotes(&repo) {
            if let Some(origin) = remotes.iter().find(|r| r.name == "origin").or_else(|| remotes.first()) {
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
            } else {
                self.provider = "local".into();
                self.hosting_web_url = None;
            }
            self.remotes = remotes.iter().map(|r| r.name.clone()).collect();
            self.remote_infos = remotes;
        }

        self.repo_hooks = forge_core::git::detect_git_hooks(&repo).ok();

        if let Ok(ab) = forge_core::git::get_ahead_behind(&repo, &self.current_branch) {
            self.ahead = ab.ahead;
            self.behind = ab.behind;
            self.ahead_behind = ab;
        }

        let selected_filter = if self.history_all_branches {
            None
        } else if !self.history_selected_branches.is_empty() {
            Some(self.history_selected_branches.clone())
        } else {
            None
        };
        if let Ok(history) = forge_core::git::get_history_with_options(
            &repo,
            self.history_limit,
            self.history_all_branches,
            selected_filter,
        ) {
            let graph_rows = compute_commit_graph(&history);
            self.commits = history
                .into_iter()
                .zip(graph_rows)
                .map(|(info, graph)| HistoryRow { info, graph })
                .collect();
        }

        self.account_overview = self.account_manager.list_overview(Some(&repo));
        self.active_account = self
            .account_overview
            .active_repo_account_id
            .as_deref()
            .and_then(|id| self.account_overview.accounts.iter().find(|a| a.id == id).cloned())
            .or_else(|| self.account_overview.accounts.first().cloned());

        if let Some(sel) = self.selected_file.clone() {
            if self.files.iter().any(|f| f.path == sel) {
                self.load_file_diff(&sel);
            } else if let Some(first) = self.files.first().map(|f| f.path.clone()) {
                self.select_file(&first);
            } else {
                self.selected_file = None;
                self.diff_lines.clear();
            }
        } else if let Some(first) = self.files.first().map(|f| f.path.clone()) {
            self.select_file(&first);
        }
    }

    pub fn select_file(&mut self, path: &str) {
        self.selected_file = Some(path.to_string());
        self.selected_hunk = None;
        self.selected_diff_lines.clear();
        self.diff_full_loaded = false;
        let lower = path.to_lowercase();
        self.is_image_diff = lower.ends_with(".png")
            || lower.ends_with(".jpg")
            || lower.ends_with(".jpeg")
            || lower.ends_with(".gif")
            || lower.ends_with(".webp")
            || lower.ends_with(".svg")
            || lower.ends_with(".bmp")
            || lower.ends_with(".ico");
        self.load_file_diff(path);
    }

    pub fn load_file_diff(&mut self, path: &str) {
        let staged = self
            .files
            .iter()
            .find(|f| f.path == path)
            .map(|f| f.staged)
            .unwrap_or(false);
        match forge_core::git::get_file_diff(&self.repo_path, path, staged, self.ignore_whitespace) {
            Ok(raw) => {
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
            }
            Err(e) => {
                self.diff_lines.clear();
                self.diff_insertions = 0;
                self.diff_deletions = 0;
                self.set_status(format!("Diff error: {e}"), true);
            }
        }
    }

    pub fn select_commit(&mut self, sha: &str) {
        self.selected_commit_sha = Some(sha.to_string());
        self.selected_commit_file = None;
        self.commit_file_diff.clear();
        match forge_core::git::get_commit_detail(&self.repo_path, sha) {
            Ok(detail) => {
                self.commit_files = detail.files.iter().map(|f| f.path.clone()).collect();
                if let Some(first) = self.commit_files.first().cloned() {
                    self.selected_commit_file = Some(first.clone());
                    if let Ok(raw) = forge_core::git::get_commit_file_diff(
                        &self.repo_path,
                        sha,
                        &first,
                        None,
                        self.ignore_whitespace,
                    ) {
                        self.commit_file_diff = parse_unified_diff(&raw);
                    }
                }
                self.commit_detail = Some(detail);
            }
            Err(e) => {
                self.commit_files.clear();
                self.commit_detail = None;
                self.set_status(format!("Commit detail error: {e}"), true);
            }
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
                self.set_status(format!("Switched to branch {branch}"), false);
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
                    self.set_status(format!("Switch branch failed: {e}"), true);
                }
            }
        }
    }

    pub fn open_branch_switch_carry(&mut self, target: &str, err: Option<String>) {
        self.branch_switch_target = target.to_string();
        self.modal_input_1 = target.to_string();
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

    pub fn toggle_dropdown(&mut self, id: DropdownId) {
        if self.open_dropdown == Some(id) {
            self.open_dropdown = None;
            self.sync_popover_open = false;
        } else {
            self.open_dropdown = Some(id);
            self.sync_popover_open = id == DropdownId::SyncMenu;
            self.dropdown_highlight = 0;
            set_text_edit(&mut self.dropdown_search_edit, "");
        }
    }

    pub fn close_overlays(&mut self) -> bool {
        if self.command_palette_open {
            self.command_palette_open = false;
            return true;
        }
        if self.active_modal.is_some() {
            self.active_modal = None;
            self.modal_error = None;
            return true;
        }
        if self.context_menu.open {
            self.context_menu.open = false;
            return true;
        }
        if self.open_dropdown.is_some() || self.sync_popover_open {
            self.open_dropdown = None;
            self.sync_popover_open = false;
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
            self.set_status("Select a hunk header first", false);
            return;
        };
        let Some((header, lines)) = self.extract_hunk_at(h_idx) else {
            return;
        };
        match self.roadmap.stage_hunk(&self.repo_path, &file, &header, &lines) {
            Ok(()) => {
                self.refresh_repo();
                self.load_file_diff(&file);
                self.set_status(format!("Staged hunk #{h_idx}"), false);
            }
            Err(e) => self.set_status(format!("Stage hunk failed: {e}"), true),
        }
    }

    pub fn unstage_selected_hunk(&mut self) {
        let (Some(file), Some(h_idx)) = (self.selected_file.clone(), self.selected_hunk) else {
            self.set_status("Select a hunk header first", false);
            return;
        };
        let Some((header, lines)) = self.extract_hunk_at(h_idx) else {
            return;
        };
        match self.roadmap.unstage_hunk(&self.repo_path, &file, &header, &lines) {
            Ok(()) => {
                self.refresh_repo();
                self.load_file_diff(&file);
                self.set_status(format!("Unstaged hunk #{h_idx}"), false);
            }
            Err(e) => self.set_status(format!("Unstage hunk failed: {e}"), true),
        }
    }

    pub fn discard_selected_hunk(&mut self) {
        let (Some(file), Some(h_idx)) = (self.selected_file.clone(), self.selected_hunk) else {
            self.set_status("Select a hunk header first", false);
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
                self.set_status(format!("Discarded hunk #{h_idx}"), false);
            }
            Err(e) => self.set_status(format!("Discard hunk failed: {e}"), true),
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
        let res = if is_staged {
            self.roadmap.unstage_hunk(&self.repo_path, &file, &header, &single)
        } else {
            self.roadmap.stage_hunk(&self.repo_path, &file, &header, &single)
        };
        match res {
            Ok(()) => {
                self.refresh_repo();
                self.load_file_diff(&file);
                self.set_status(
                    format!("{} line #{line_idx}", if is_staged { "Unstaged" } else { "Staged" }),
                    false,
                );
            }
            Err(e) => self.set_status(format!("Line patch failed: {e}"), true),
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
                self.set_status(
                    if is_staged {
                        format!("Unstaged {path}")
                    } else {
                        format!("Staged {path}")
                    },
                    false,
                );
            }
            Err(e) => self.set_status(format!("Stage error: {e}"), true),
        }
    }

    pub fn stage_all(&mut self) {
        match forge_core::git::stage_all(&self.repo_path) {
            Ok(()) => {
                self.refresh_repo();
                self.set_status("Staged all changes", false);
            }
            Err(e) => self.set_status(format!("Stage all error: {e}"), true),
        }
    }

    pub fn unstage_all(&mut self) {
        match forge_core::git::unstage_all(&self.repo_path) {
            Ok(()) => {
                self.refresh_repo();
                self.set_status("Unstaged all changes", false);
            }
            Err(e) => self.set_status(format!("Unstage all error: {e}"), true),
        }
    }

    pub fn commit_staged(&mut self) {
        let staged_count = self.files.iter().filter(|f| f.staged).count();
        if staged_count == 0 && !self.amend_mode {
            self.set_status("No staged files to commit", true);
            return;
        }
        let summary_raw = if !self.commit_summary_edit.text.trim().is_empty() {
            self.commit_summary_edit.text.trim().to_string()
        } else {
            self.commit_summary.trim().to_string()
        };
        if summary_raw.is_empty() && !self.amend_mode {
            let msg = self.i18n.t(self.locale, "app.status.commitSummaryRequired").to_string();
            self.set_status(msg, true);
            return;
        }

        let emoji = if self.use_emoji_commit {
            match self.conventional_type.as_str() {
                "feat" => "✨ ",
                "fix" => "🐛 ",
                "refactor" => "♻️ ",
                "docs" => "📝 ",
                "chore" => "🔧 ",
                _ => "🚀 ",
            }
        } else {
            ""
        };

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
            format!("{emoji}{prefix}{summary_raw}")
        };

        let mut body_parts = Vec::new();
        let body_text = if !self.commit_body_edit.text.trim().is_empty() {
            self.commit_body_edit.text.trim().to_string()
        } else {
            self.commit_body.trim().to_string()
        };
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
                self.commit_summary.clear();
                set_text_edit(&mut self.commit_summary_edit, "");
                self.commit_body.clear();
                set_text_edit(&mut self.commit_body_edit, "");
                self.amend_mode = false;
                self.refresh_repo();
                self.set_status(format!("Committed {staged_count} file(s)"), false);
            }
            Err(e) => self.set_status(format!("Commit error: {e}"), true),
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
        let (tx, rx) = std::sync::mpsc::channel();
        match self.terminal_manager.exec_command("main", cmd, &self.repo_path, Some(tx)) {
            Ok(res) => {
                self.terminal_lines.push(format!("\x1b[36m$ {cmd}\x1b[0m"));
                for ev in rx.try_iter() {
                    if let forge_core::terminal::TerminalEvent::Output(out) = ev {
                        for line in out.text.lines() {
                            self.terminal_lines.push(line.to_string());
                        }
                    }
                }
                if self.terminal_lines.len() > 400 {
                    let drain = self.terminal_lines.len() - 400;
                    self.terminal_lines.drain(..drain);
                }
                self.set_status(format!("Terminal exited with {}", res.exit_code), res.exit_code != 0);
            }
            Err(e) => {
                self.terminal_lines.push(format!("\x1b[31merror: {e}\x1b[0m"));
                self.set_status(e, true);
            }
        }
    }

    pub fn open_settings_modal(&mut self, tab: SettingsTab) {
        self.settings_tab = tab;
        self.open_dropdown = None;
        self.repo_config = forge_core::git::get_repo_config(&self.repo_path).unwrap_or(RepoConfig {
            user_name: String::new(),
            user_email: String::new(),
            object_format: "sha1".into(),
        });
        self.global_config = forge_core::git::get_global_config().unwrap_or(RepoConfig {
            user_name: String::new(),
            user_email: String::new(),
            object_format: "sha1".into(),
        });
        set_text_edit(&mut self.settings_name_edit, &self.repo_config.user_name);
        set_text_edit(&mut self.settings_email_edit, &self.repo_config.user_email);
        set_text_edit(&mut self.settings_global_name_edit, &self.global_config.user_name);
        set_text_edit(&mut self.settings_global_email_edit, &self.global_config.user_email);
        if let Ok(cfg) = self.ai_manager.get_config() {
            self.ai_provider_kind = cfg.provider_kind;
            set_text_edit(&mut self.ai_endpoint_edit, &cfg.endpoint);
            set_text_edit(&mut self.ai_model_edit, &cfg.model);
            self.ai_config = Some(cfg);
        }
        self.modal_error = None;
        self.active_modal = Some(ModalKind::Settings);
    }

    pub fn save_ai_settings(&mut self) -> Result<String, String> {
        let input = SaveAiConfigInput {
            provider_kind: self.ai_provider_kind,
            endpoint: self.ai_endpoint_edit.text.trim().to_string(),
            model: self.ai_model_edit.text.trim().to_string(),
            system_prompt: String::new(),
            max_tokens: 1024,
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
        self.run_compare();
        self.active_modal = Some(ModalKind::Compare);
    }

    pub fn run_compare(&mut self) {
        match forge_core::git::compare_revisions(
            &self.repo_path,
            &self.compare_base,
            &self.compare_target,
            self.compare_three_dot,
        ) {
            Ok(summary) => {
                self.compare_selected_file = summary.files.first().map(|f| f.path.clone());
                if let Some(fp) = &self.compare_selected_file {
                    if let Ok(raw) = forge_core::git::get_compare_file_diff(
                        &self.repo_path,
                        &self.compare_base,
                        &self.compare_target,
                        fp,
                        None,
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
        self.blame_lines = forge_core::git::get_file_blame(&self.repo_path, path, None).unwrap_or_default();
        self.file_history_commits =
            forge_core::git::get_file_history(&self.repo_path, path, 50).unwrap_or_default();
        self.active_modal = Some(ModalKind::FileInspect);
    }

    pub fn open_tools_modal(&mut self, tab: ToolsModalTab) {
        self.tools_tab = tab;
        self.open_dropdown = None;
        self.reflog_entries = forge_core::git::time_machine::list_reflog(std::path::Path::new(&self.repo_path), 50).unwrap_or_default();
        self.submodules = forge_core::git::list_submodules(&self.repo_path).unwrap_or_default();
        self.worktrees = forge_core::git::list_worktrees(&self.repo_path).unwrap_or_default();
        self.active_modal = Some(ModalKind::WorkspaceTools);
    }

    pub fn open_open_repo_modal(&mut self) {
        self.open_dropdown = None;
        self.modal_error = None;
        set_text_edit(&mut self.modal_input_1_edit, "");
        self.active_alias_repo = None;
        self.refresh_recent_repo_summaries();
        self.active_modal = Some(ModalKind::OpenRepo);
    }

    pub fn open_clone_modal(&mut self) {
        self.open_dropdown = None;
        self.modal_error = None;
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
        set_text_edit(&mut self.modal_input_1_edit, &self.repo_name);
        set_text_edit(&mut self.publish_desc_edit, "");
        self.publish_private = true;
        self.active_modal = Some(ModalKind::PublishRepo);
    }

    pub fn open_remotes_modal(&mut self) {
        self.open_dropdown = None;
        self.modal_error = None;
        set_text_edit(&mut self.modal_input_1_edit, "origin");
        set_text_edit(&mut self.modal_input_2_edit, "");
        self.active_modal = Some(ModalKind::Remotes);
    }

    pub fn open_accounts_modal(&mut self) {
        self.open_dropdown = None;
        self.modal_error = None;
        set_text_edit(&mut self.auth_host_edit, "github.com");
        set_text_edit(&mut self.auth_pat_edit, "");
        set_text_edit(&mut self.auth_label_edit, "");
        self.account_overview = self.account_manager.list_overview(Some(&self.repo_path));
        self.active_modal = Some(ModalKind::Accounts);
    }

    pub fn open_diagnostics_modal(&mut self) {
        self.open_dropdown = None;
        self.modal_error = None;
        self.diagnostics = Some(forge_core::diagnostics::generate_report(Some(&self.repo_path)));
        self.active_modal = Some(ModalKind::Diagnostics);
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
        self.pr_tab = tab;
        self.selected_pr_number = None;
        self.pr_comments.clear();
        if let Some(origin) = self.remote_infos.iter().find(|r| r.name == "origin").or_else(|| self.remote_infos.first()) {
            let hosts = self.account_manager.registered_hosts();
            if let Some(parsed) = forge_core::git::github::parse_github_repo_with_hosts(&origin.url, &hosts) {
                let token = self
                    .active_account
                    .as_ref()
                    .and_then(|a| self.account_manager.get_token(&a.id).ok().flatten());
                if let Ok(prs) = forge_core::git::github::list_pull_requests(&parsed.host, &parsed.owner, &parsed.repo, token.as_deref()) {
                    self.pull_requests = prs;
                }
                if let Ok(iss) = forge_core::git::github::list_issues(&parsed.host, &parsed.owner, &parsed.repo, token.as_deref()) {
                    self.issues = iss;
                }
            }
        }
        self.active_modal = Some(ModalKind::PullRequests);
    }

    pub fn update_commit_autocomplete(&mut self, text_val: &str, target: &'static str) {
        // Detect trailing :query for emoji or #digits for issue
        if let Some(colon_pos) = text_val.rfind(':') {
            let after = &text_val[colon_pos + 1..];
            if !after.contains(' ') && !after.contains('\n') && after.len() <= 20 {
                self.autocomplete_kind = Some("emoji");
                self.autocomplete_target = target;
                self.autocomplete_query = after.to_ascii_lowercase();
                self.open_dropdown = Some(DropdownId::CommitAutocomplete);
                return;
            }
        }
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

    pub fn sync_fork_upstream(&mut self) {
        match forge_core::git::fetch(&self.repo_path, Some("upstream"), None) {
            Ok(_) => {
                let upstream_ref = format!("upstream/{}", self.current_branch);
                match forge_core::git::merge_branch(&self.repo_path, &upstream_ref, None) {
                    Ok(m) => {
                        self.refresh_repo();
                        self.set_status(m, false);
                    }
                    Err(e) => self.handle_git_sync_error(&e),
                }
            }
            Err(e) => self.handle_git_sync_error(&e),
        }
    }

    pub fn fetch_origin(&mut self) {
        let fetching = self.i18n.t(self.locale, "app.status.fetching").to_string();
        self.set_status(fetching, false);
        match forge_core::git::fetch(&self.repo_path, Some("origin"), None) {
            Ok(_) => {
                self.refresh_repo();
                let done = self.i18n.t(self.locale, "app.status.fetchDone").to_string();
                self.set_status(done, false);
            }
            Err(e) => self.handle_git_sync_error(&e),
        }
    }

    pub fn pull_origin(&mut self) {
        let pulling = self.i18n.t(self.locale, "app.status.pulling").to_string();
        self.set_status(pulling, false);
        let branch = self.current_branch.clone();
        match forge_core::git::pull(&self.repo_path, Some("origin"), Some(&branch), None, None) {
            Ok(_) => {
                self.refresh_repo();
                let done = self.i18n.t(self.locale, "app.status.pullDone").to_string();
                self.set_status(done, false);
            }
            Err(e) => self.handle_git_sync_error(&e),
        }
    }

    pub fn push_origin(&mut self) {
        let pushing = self.i18n.t(self.locale, "app.status.pushing").to_string();
        self.set_status(pushing, false);
        let branch = self.current_branch.clone();
        match forge_core::git::push(&self.repo_path, Some("origin"), Some(&branch), None) {
            Ok(_) => {
                self.refresh_repo();
                let done = self.i18n.t(self.locale, "app.status.pushDone").to_string();
                self.set_status(done, false);
            }
            Err(e) => self.handle_git_sync_error(&e),
        }
    }

    pub fn pull_rebase(&mut self) {
        let target = format!("origin/{}", self.current_branch);
        match forge_core::git::rebase_branch(&self.repo_path, &target) {
            Ok(_) => {
                self.refresh_repo();
                let done = self.i18n.t(self.locale, "branchModal.rebasedStatus").to_string();
                self.set_status(done, false);
            }
            Err(e) => self.handle_git_sync_error(&e),
        }
    }

    pub fn force_push_lease(&mut self) {
        let branch = self.current_branch.clone();
        match forge_core::git::force_push(&self.repo_path, Some("origin"), Some(&branch), None) {
            Ok(_) => {
                self.refresh_repo();
                let done = self.i18n.t(self.locale, "app.status.forcePushDone").to_string();
                self.set_status(done, false);
            }
            Err(e) => self.handle_git_sync_error(&e),
        }
    }

    pub fn push_upstream(&mut self) {
        self.push_origin();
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
