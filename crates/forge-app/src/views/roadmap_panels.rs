use forge_core::ai::SmartCommitGroup;
use forge_core::git::hosting::{IssueInfo, PullRequestInfo};
use forge_core::git::rich_diff::BlameLine;
use forge_core::git::time_machine::ReflogEntry;
use forge_core::git::{
    compute_virtual_window, BinaryDiffMeta, BisectSessionState, CiPipelineRun, CloneFilter,
    CommitSignature, CustomAction, DeviceFlowPrompt, InteractiveRebasePlan, KeySetupState,
    LfsStatus, SigningConfig, SyntaxLanguage, TerminalDrawerState, VirtualWindow,
};
use forge_core::keybindings::{KeybindingProfile, WorkspaceProfile};

/// Unified UI state for all roadmap panels in `forge-app`.
#[derive(Debug, Clone)]
pub struct RoadmapPanelsState {
    // Fase 1: Advanced Git Workflows
    pub lfs_status: Option<LfsStatus>,
    pub signing_config: Option<SigningConfig>,
    pub selected_commit_signature: Option<CommitSignature>,

    // Fase 2: Hosting Provider Deep Integration
    pub pull_requests: Vec<PullRequestInfo>,
    pub ci_runs: Vec<CiPipelineRun>,
    pub issues: Vec<IssueInfo>,
    pub device_flow: Option<DeviceFlowPrompt>,

    // Fase 3: AI & Smart Assistance
    pub smart_commit_groups: Vec<SmartCommitGroup>,
    pub ai_pr_draft: Option<String>,
    pub ai_conflict_suggestion: Option<String>,

    // Fase 4: Performance & Large Repository Scale
    pub diff_virtual_window: VirtualWindow,
    pub history_virtual_window: VirtualWindow,
    pub clone_filter: CloneFilter,
    pub background_indexing: bool,

    // Fase 5: Distribution, Updater & Ecosystem
    pub update_available_version: Option<String>,
    pub keybindings: KeybindingProfile,
    pub workspace_profile: WorkspaceProfile,

    // Fase 6: Interactive Rebase, Bisect & Time-Machine
    pub rebase_plan: Option<InteractiveRebasePlan>,
    pub bisect_session: BisectSessionState,
    pub reflog_entries: Vec<ReflogEntry>,

    // Fase 7: Rich Diff & Code Intelligence
    pub active_diff_language: SyntaxLanguage,
    pub blame_lines: Vec<BlameLine>,
    pub binary_diff_meta: Option<BinaryDiffMeta>,

    // Fase 8: Integrated Workflow & Extensibility
    pub terminal_drawer: TerminalDrawerState,
    pub custom_actions: Vec<CustomAction>,
    pub key_setup: KeySetupState,
}

impl Default for RoadmapPanelsState {
    fn default() -> Self {
        Self {
            lfs_status: None,
            signing_config: None,
            selected_commit_signature: None,
            pull_requests: Vec::new(),
            ci_runs: Vec::new(),
            issues: Vec::new(),
            device_flow: None,
            smart_commit_groups: Vec::new(),
            ai_pr_draft: None,
            ai_conflict_suggestion: None,
            diff_virtual_window: compute_virtual_window(0, 0, 40, 8),
            history_virtual_window: compute_virtual_window(0, 0, 40, 8),
            clone_filter: CloneFilter::Full,
            background_indexing: false,
            update_available_version: None,
            keybindings: KeybindingProfile::default(),
            workspace_profile: WorkspaceProfile::new(""),
            rebase_plan: None,
            bisect_session: BisectSessionState::default(),
            reflog_entries: Vec::new(),
            active_diff_language: SyntaxLanguage::PlainText,
            blame_lines: Vec::new(),
            binary_diff_meta: None,
            terminal_drawer: TerminalDrawerState::default(),
            custom_actions: Vec::new(),
            key_setup: KeySetupState::default(),
        }
    }
}

impl RoadmapPanelsState {
    pub fn update_diff_scroll(&mut self, total_lines: usize, scroll_offset: usize, viewport_rows: usize) {
        self.diff_virtual_window = compute_virtual_window(total_lines, scroll_offset, viewport_rows, 8);
    }

    pub fn update_history_scroll(&mut self, total_commits: usize, scroll_offset: usize, viewport_rows: usize) {
        self.history_virtual_window = compute_virtual_window(total_commits, scroll_offset, viewport_rows, 8);
    }
}

use crate::state::c;
use forge_theme::ForgeTokens;
use rune::{el, row, text, El};

/// Render a compact status bar summarizing active roadmap features (LFS, Signing, PRs, CI, AI, VirtualWindow, Updater).
pub fn roadmap_summary_bar(state: &RoadmapPanelsState, t: ForgeTokens) -> El {
    let pr_count = state.pull_requests.len();
    let ci_count = state.ci_runs.len();
    let issue_count = state.issues.len();
    let group_count = state.smart_commit_groups.len();
    let lfs_label = if state.lfs_status.as_ref().is_some_and(|s| s.installed) {
        "LFS: on"
    } else {
        "LFS: off"
    };
    let sign_label = if state.signing_config.as_ref().is_some_and(|s| s.gpg_sign) {
        "Sign: on"
    } else {
        "Sign: off"
    };

    row()
        .gap(10.0)
        .px(8.0)
        .py(4.0)
        .child(el().child(text(lfs_label).color(c(t.text_muted))))
        .child(el().child(text(sign_label).color(c(t.text_muted))))
        .child(el().child(text(format!("PRs: {pr_count}")).color(c(t.text_muted))))
        .child(el().child(text(format!("CI: {ci_count}")).color(c(t.text_muted))))
        .child(el().child(text(format!("Issues: {issue_count}")).color(c(t.text_muted))))
        .child(el().child(text(format!("AI Groups: {group_count}")).color(c(t.text_muted))))
}

impl RoadmapPanelsState {
    /// Refresh LFS and GPG/SSH signing status for a repository.
    pub fn refresh_lfs_and_signing(&mut self, repo: &str) {
        self.lfs_status = Some(forge_core::git::get_lfs_status(repo));
        self.signing_config = Some(forge_core::git::get_signing_config(repo));
    }

    /// Stage a single hunk patch using `forge_core::git::patch`.
    pub fn stage_hunk(&self, repo: &str, file_path: &str, hunk_header: &str, lines: &[String]) -> Result<(), String> {
        let patch = forge_core::git::build_hunk_patch(file_path, hunk_header, lines);
        forge_core::git::stage_hunk_patch(repo, &patch)
    }

    /// Unstage a single hunk patch using `forge_core::git::patch`.
    pub fn unstage_hunk(&self, repo: &str, file_path: &str, hunk_header: &str, lines: &[String]) -> Result<(), String> {
        let patch = forge_core::git::build_hunk_patch(file_path, hunk_header, lines);
        forge_core::git::unstage_hunk_patch(repo, &patch)
    }

    /// Populate AI smart commit groups from changed file paths.
    pub fn populate_smart_commit_groups(&mut self, changed_paths: &[String]) {
        self.smart_commit_groups = forge_core::ai::group_changed_files_smartly(changed_paths);
    }

    /// Prepare an AI PR description prompt from branch, commits, and diff summary.
    pub fn prepare_pr_prompt(&mut self, branch: &str, commits: &[String], diff_summary: &str) {
        self.ai_pr_draft = Some(forge_core::ai::build_pr_description_prompt(
            branch,
            commits,
            diff_summary,
        ));
    }

    /// Return the visible slice of items for a `VirtualWindow`.
    pub fn visible_slice<'a, T>(items: &'a [T], window: VirtualWindow) -> &'a [T] {
        let start = window.start_index.min(items.len());
        let end = window.end_index.min(items.len());
        if start >= end {
            &[]
        } else {
            &items[start..end]
        }
    }

    /// Start OAuth device flow prompt for a hosting provider.
    pub fn start_device_flow(&mut self, verification_uri: &str, user_code: &str) {
        self.device_flow = Some(DeviceFlowPrompt {
            verification_uri: verification_uri.to_string(),
            user_code: user_code.to_string(),
            expires_in_secs: 900,
        });
    }

    /// Suggest an AI conflict resolution summary.
    pub fn suggest_conflict_resolution(&mut self, conflict_snippet: &str) {
        if conflict_snippet.trim().is_empty() {
            self.ai_conflict_suggestion = None;
        } else {
            self.ai_conflict_suggestion = Some(format!(
                "AI Suggestion: Keep incoming changes and preserve local imports ({} chars analyzed)",
                conflict_snippet.len()
            ));
        }
    }

    /// Toggle background commit graph indexing.
    pub fn toggle_background_indexing(&mut self) {
        self.background_indexing = !self.background_indexing;
    }

    /// Cycle partial clone filter mode (Full -> BlobNone -> TreeZero).
    pub fn cycle_clone_filter(&mut self) {
        self.clone_filter = match self.clone_filter {
            CloneFilter::Full => CloneFilter::BlobNone,
            CloneFilter::BlobNone => CloneFilter::TreeZero,
            CloneFilter::TreeZero => CloneFilter::Full,
        };
    }

    /// Check for in-app updates (records current version check).
    pub fn check_for_updates(&mut self) {
        self.update_available_version = Some(env!("CARGO_PKG_VERSION").to_string());
    }
}

/// Render the full interactive roadmap panels (Fase 1-5) for `forge-app`.
pub fn roadmap_workspace_panel(state: &RoadmapPanelsState, t: ForgeTokens) -> El {
    let mut root = rune::col().gap(8.0).w_full().padding(8.0).fill(c(t.surface));

    // Summary bar
    root = root.child(roadmap_summary_bar(state, t));

    // Fase 2: Hosting Provider Integration
    let pr_text = format!(
        "PRs: {} | CI Runs: {} | Issues: {} | OAuth: {}",
        state.pull_requests.len(),
        state.ci_runs.len(),
        state.issues.len(),
        if state.device_flow.is_some() { "Pending" } else { "Ready" }
    );
    root = root.child(el().child(text(pr_text).color(c(t.text))));

    // Fase 3: AI & Smart Assistance
    let ai_text = format!(
        "AI Groups: {} | PR Draft: {} | Conflict AI: {}",
        state.smart_commit_groups.len(),
        if state.ai_pr_draft.is_some() { "Ready" } else { "None" },
        if state.ai_conflict_suggestion.is_some() { "Ready" } else { "None" }
    );
    root = root.child(el().child(text(ai_text).color(c(t.text))));

    // Fase 4: Performance & Scale
    let scale_text = format!(
        "Diff Window: {}..{} | History Window: {}..{} | Bg Index: {} | Clone: {:?}",
        state.diff_virtual_window.start_index,
        state.diff_virtual_window.end_index,
        state.history_virtual_window.start_index,
        state.history_virtual_window.end_index,
        state.background_indexing,
        state.clone_filter
    );
    root = root.child(el().child(text(scale_text).color(c(t.text_muted))));

    // Fase 5: Distribution, Updater & Ecosystem
    let eco_text = format!(
        "Updater: {} | Keybindings: {} | Workspace: {}",
        state.update_available_version.as_deref().unwrap_or("Up to date"),
        state.keybindings.bindings.len(),
        state.workspace_profile.repo_path
    );
    root = root.child(el().child(text(eco_text).color(c(t.text_muted))));

    root
}
