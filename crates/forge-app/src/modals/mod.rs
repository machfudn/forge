pub mod ai;
pub mod branch;
pub mod conflict;
pub mod history_ops;
pub mod inspect;
pub mod settings;
pub mod sync;
pub mod workspace;

use crate::components::modal::modal_frame;
use crate::state::{c, ConfirmAction, ForgeAppState, ModalKind};
use forge_theme::ForgeTokens;
use rune::tok::type_;
use rune::{text, El};

pub fn modal_overlay(kind: ModalKind, s: &ForgeAppState, win_size: (f32, f32), t: ForgeTokens) -> El {
    match kind {
        ModalKind::OpenRepo => workspace::open_repo_modal(s, t),
        ModalKind::CloneRepo => workspace::clone_repo_modal(s, t),
        ModalKind::InitRepo => workspace::init_repo_modal(s, t),
        ModalKind::PublishRepo => workspace::publish_repo_modal(s, t),
        ModalKind::Remotes => workspace::remotes_modal(s, t),
        ModalKind::Accounts => workspace::accounts_modal(s, t),
        ModalKind::Diagnostics => workspace::diagnostics_modal(s, t),
        ModalKind::AppLogs => workspace::app_logs_modal(s, t),
        ModalKind::Branch => branch::branch_modal(s, win_size, t),
        ModalKind::BranchSwitchCarry => branch::branch_switch_carry_modal(s, t),
        ModalKind::DivergentBranches => branch::divergent_branches_modal(s, t),
        ModalKind::ProtectedBranch => branch::protected_branch_modal(s, t),
        ModalKind::PullFirst => sync::pull_first_modal(s, t),
        ModalKind::PullMessage => sync::pull_message_modal(s, t),
        ModalKind::SamlAuth => sync::saml_auth_modal(s, t),
        ModalKind::SshRemoteSwitch => sync::ssh_remote_switch_modal(s, t),
        ModalKind::WorkflowScope => sync::workflow_scope_modal(s, t),
        ModalKind::ConflictEditor => conflict::conflict_editor_modal(s, t),
        ModalKind::Compare => conflict::compare_modal(s, t),
        ModalKind::BisectWizard => conflict::bisect_wizard_modal(s, t),
        ModalKind::WorkspaceTools => workspace::workspace_tools_modal(s, t),
        ModalKind::Worktree => workspace::worktree_modal(s, t),
        ModalKind::StashPrompt => workspace::stash_prompt_modal(s, t),
        ModalKind::LargeFile => workspace::large_file_modal(s, t),
        ModalKind::SecretProtection => workspace::secret_protection_modal(s, t),
        ModalKind::CreateTag => history_ops::create_tag_modal(s, t),
        ModalKind::RenameTag => history_ops::rename_tag_modal(s, t),
        ModalKind::PushTags => history_ops::push_tags_modal(s, t),
        ModalKind::SquashCommits => history_ops::squash_commits_modal(s, t),
        ModalKind::InteractiveRebase => history_ops::interactive_rebase_modal(s, t),
        ModalKind::RewordCommit => history_ops::reword_commit_modal(s, t),
        ModalKind::PullRequests => inspect::pull_requests_modal(s, t),
        ModalKind::AiAssistant => ai::ai_assistant_modal(s, t),
        ModalKind::FileInspect => inspect::file_inspect_modal(s, t),
        ModalKind::Settings => settings::settings_modal(s, t),
        ModalKind::Confirm => confirm_modal(s, t),
    }
}

fn confirm_modal(s: &ForgeAppState, t: ForgeTokens) -> El {
    let title = if s.confirm_title.is_empty() {
        s.i18n.t(s.locale, "common.confirmContinue").to_string()
    } else {
        s.confirm_title.clone()
    };
    let msg = if s.confirm_message.is_empty() {
        s.i18n.t(s.locale, "uiText.confirmDefault").to_string()
    } else {
        s.confirm_message.clone()
    };

    modal_frame(
        "confirm",
        title,
        None,
        460.0,
        300.0,
        text(msg).font(type_::BODY).color(c(t.text)),
        s.modal_error.as_deref(),
        Some(s.i18n.t(s.locale, "common.confirmContinue")),
        Some(Box::new(|s: &mut ForgeAppState| {
            if s.confirm_action == ConfirmAction::ForcePush {
                s.confirm_action = ConfirmAction::None;
                s.active_modal = None;
                s.force_push_lease();
                return;
            }
            let target = s.confirm_target.clone();
            let res: Result<String, String> = match s.confirm_action {
                ConfirmAction::DeleteBranch => forge_core::git::delete_branch(&s.repo_path, &target, true),
                ConfirmAction::DeleteRemoteBranch => {
                    forge_core::git::delete_branch(&s.repo_path, &target, true)
                }
                ConfirmAction::DiscardFile => forge_core::git::discard_changes(&s.repo_path, &target)
                    .map(|_| s.i18n.t_with(s.locale, "statusMsg.discardedFile", &[("path", &target)])),
                ConfirmAction::DiscardAll => forge_core::git::discard_all_changes(&s.repo_path)
                    .map(|_| s.i18n.t(s.locale, "statusMsg.discardedAll").to_string()),
                ConfirmAction::DiscardSelected => {
                    let paths: Vec<String> = if s.selected_files_checked.is_empty() {
                        s.files.iter().filter(|f| f.staged).map(|f| f.path.clone()).collect()
                    } else {
                        s.selected_files_checked.iter().cloned().collect()
                    };
                    let mut count = 0usize;
                    let mut last_err = None;
                    for p in paths {
                        match forge_core::git::discard_changes(&s.repo_path, &p) {
                            Ok(_) => count += 1,
                            Err(e) => last_err = Some(e),
                        }
                    }
                    s.selected_files_checked.clear();
                    if let Some(e) = last_err {
                        Err(e)
                    } else {
                        let count_s = count.to_string();
                        Ok(s.i18n.t_with(s.locale, "statusMsg.discardedSelected", &[("count", &count_s)]))
                    }
                }
                ConfirmAction::UndoLastCommit => forge_core::git::undo_last_commit(&s.repo_path),
                ConfirmAction::ResetSoft => {
                    forge_core::git::reset_to_commit(&s.repo_path, &target, false)
                }
                ConfirmAction::HardResetReflog => {
                    forge_core::git::reset_to_commit(&s.repo_path, &target, true)
                }
                ConfirmAction::DropStash => {
                    forge_core::git::stash_drop(&s.repo_path, Some(&target))
                }
                ConfirmAction::DeleteTag => forge_core::git::delete_tag(&s.repo_path, &target),
                ConfirmAction::RevertCommit => {
                    forge_core::git::revert_commit(&s.repo_path, &target)
                }
                _ => Ok(s.i18n.t(s.locale, "statusMsg.confirmed").to_string()),
            };
            match res {
                Ok(m) => {
                    if matches!(s.confirm_action, ConfirmAction::DeleteTag) {
                        s.unmark_local_tag_pending(&target);
                    }
                    s.confirm_action = ConfirmAction::None;
                    s.active_modal = None;
                    s.refresh_repo();
                    s.set_status(m, false);
                }
                Err(e) => s.modal_error = Some(e),
            }
        })),
        Some(s.i18n.t(s.locale, "common.cancel")),
        t,
    )
}
