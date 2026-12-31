use crate::components::with_shadow;
use crate::state::{
    c, ConfirmAction, ContextMenuItem, ContextMenuState, ContextTarget, ForgeAppState, InspectTab,
    ModalKind,
};
use forge_theme::ForgeTokens;
use rune::tok::type_;
use rune::{col, el, row, text, Cursor, El};

pub fn open_file_context_menu(s: &mut ForgeAppState, path: &str, staged: bool, is_conflict: bool, x: f32, y: f32) {
    let mut items = Vec::new();
    if is_conflict {
        items.push(ContextMenuItem::Action {
            id: "file_conflict".into(),
            label: s.i18n.t(s.locale, "ctx.changes.openConflictEditor").into(),
            shortcut: None,
            danger: false,
            disabled: false,
        });
        items.push(ContextMenuItem::Separator);
    }
    items.push(ContextMenuItem::Action {
        id: if staged { "file_unstage".into() } else { "file_stage".into() },
        label: s.i18n.t(
            s.locale,
            if staged { "ctx.changes.unstage" } else { "ctx.changes.stage" },
        ).into(),
        shortcut: None,
        danger: false,
        disabled: false,
    });
    items.push(ContextMenuItem::Action {
        id: "file_discard".into(),
        label: s.i18n.t(s.locale, "ctx.changes.discardChanges").into(),
        shortcut: None,
        danger: true,
        disabled: false,
    });
    items.push(ContextMenuItem::Separator);
    items.push(ContextMenuItem::Action {
        id: "file_blame".into(),
        label: s.i18n.t(s.locale, "ctx.common.fileBlame").into(),
        shortcut: None,
        danger: false,
        disabled: false,
    });
    items.push(ContextMenuItem::Action {
        id: "file_history".into(),
        label: s.i18n.t(s.locale, "ctx.common.fileHistory").into(),
        shortcut: None,
        danger: false,
        disabled: false,
    });
    items.push(ContextMenuItem::Action {
        id: "file_gitignore".into(),
        label: s.i18n.t(s.locale, "ctx.changes.ignoreFile").into(),
        shortcut: None,
        danger: false,
        disabled: false,
    });
    items.push(ContextMenuItem::Separator);
    let ed_status = s.external_editor_status(!s.repo_path.is_empty());
    let ed_label = if ed_status.is_ready {
        s.i18n.t_with(s.locale, "ctx.common.openInEditor", &[("editor", &ed_status.label)])
    } else {
        format!(
            "{} ({})",
            s.i18n.t_with(s.locale, "ctx.common.openInEditor", &[("editor", &ed_status.label)]),
            s.i18n.t(s.locale, "app.tooltip.editorNotInstalledShort")
        )
    };
    items.push(ContextMenuItem::Action {
        id: "file_open_editor".into(),
        label: ed_label,
        shortcut: None,
        danger: false,
        disabled: !ed_status.is_ready,
    });

    s.context_menu = ContextMenuState {
        open: true,
        target_label: path.to_string(),
        target: ContextTarget::File(path.to_string()),
        x,
        y,
        items,
    };
}

pub fn open_diff_context_menu(s: &mut ForgeAppState, path: &str, x: f32, y: f32) {
    let ed_status = s.external_editor_status(!s.repo_path.is_empty());
    let ed_label = if ed_status.is_ready {
        s.i18n.t_with(s.locale, "ctx.common.openInEditor", &[("editor", &ed_status.label)])
    } else {
        format!(
            "{} ({})",
            s.i18n.t_with(s.locale, "ctx.common.openInEditor", &[("editor", &ed_status.label)]),
            s.i18n.t(s.locale, "app.tooltip.editorNotInstalledShort")
        )
    };
    let items = vec![
        ContextMenuItem::Action {
            id: "diff_toggle_wrap".into(),
            label: s.i18n.t(
                s.locale,
                if s.diff_wrap { "ctx.diff.unwrapLines" } else { "ctx.diff.wrapLines" },
            ).into(),
            shortcut: None,
            danger: false,
            disabled: false,
        },
        ContextMenuItem::Action {
            id: "diff_toggle_ws".into(),
            label: s.i18n.t(
                s.locale,
                if s.ignore_whitespace { "ctx.diff.showWhitespace" } else { "ctx.diff.ignoreWhitespace" },
            ).into(),
            shortcut: None,
            danger: false,
            disabled: false,
        },
        ContextMenuItem::Separator,
        ContextMenuItem::Action {
            id: "file_copy_path".into(),
            label: s.i18n.t(s.locale, "ctx.common.copyFilePath").into(),
            shortcut: None,
            danger: false,
            disabled: false,
        },
        ContextMenuItem::Action {
            id: "file_copy_rel_path".into(),
            label: s.i18n.t(s.locale, "ctx.common.copyRelativePath").into(),
            shortcut: None,
            danger: false,
            disabled: false,
        },
        ContextMenuItem::Action {
            id: "file_reveal".into(),
            label: s.i18n.t(s.locale, "ctx.common.revealInFileManager").into(),
            shortcut: None,
            danger: false,
            disabled: false,
        },
        ContextMenuItem::Action {
            id: "file_open_editor".into(),
            label: ed_label,
            shortcut: None,
            danger: false,
            disabled: !ed_status.is_ready,
        },
        ContextMenuItem::Separator,
        ContextMenuItem::Action {
            id: "file_gitignore".into(),
            label: s.i18n.t(s.locale, "ctx.diff.addToGitignore").into(),
            shortcut: None,
            danger: false,
            disabled: false,
        },
    ];
    s.context_menu = ContextMenuState {
        open: true,
        target_label: path.to_string(),
        target: ContextTarget::File(path.to_string()),
        x,
        y,
        items,
    };
}

pub fn open_repo_header_context_menu(s: &mut ForgeAppState, x: f32, y: f32) {
    let items = vec![
        ContextMenuItem::Action {
            id: "repo_open".into(),
            label: s.i18n.t(s.locale, "app.menu.openRepo").into(),
            shortcut: Some("Ctrl+O".into()),
            danger: false,
            disabled: false,
        },
        ContextMenuItem::Action {
            id: "repo_remotes".into(),
            label: s.i18n.t(s.locale, "app.menu.manageRemotes").into(),
            shortcut: None,
            danger: false,
            disabled: false,
        },
        ContextMenuItem::Separator,
        ContextMenuItem::Action {
            id: "repo_reveal".into(),
            label: s.i18n.t(s.locale, "app.openInFileManager").into(),
            shortcut: None,
            danger: false,
            disabled: false,
        },
        ContextMenuItem::Action {
            id: "repo_refresh".into(),
            label: s.i18n.t(s.locale, "app.refreshRepo").into(),
            shortcut: None,
            danger: false,
            disabled: false,
        },
    ];
    s.context_menu = ContextMenuState {
        open: true,
        target_label: s.repo_name.clone(),
        target: ContextTarget::Repo,
        x,
        y,
        items,
    };
}

pub fn open_branch_header_context_menu(s: &mut ForgeAppState, x: f32, y: f32) {
    let branch = s.current_branch.clone();
    let items = vec![
        ContextMenuItem::Action {
            id: "branch_open".into(),
            label: s.i18n.t(s.locale, "branchModal.title").into(),
            shortcut: None,
            danger: false,
            disabled: false,
        },
        ContextMenuItem::Action {
            id: "branch_rename".into(),
            label: s.i18n.t(s.locale, "branchModal.renameBtn").into(),
            shortcut: None,
            danger: false,
            disabled: false,
        },
        ContextMenuItem::Action {
            id: "branch_compare".into(),
            label: s.i18n.t(s.locale, "branchModal.compareBtn").into(),
            shortcut: None,
            danger: false,
            disabled: false,
        },
        ContextMenuItem::Separator,
        ContextMenuItem::Action {
            id: "branch_push".into(),
            label: s.i18n.t(s.locale, "app.push").into(),
            shortcut: None,
            danger: false,
            disabled: false,
        },
    ];
    s.context_menu = ContextMenuState {
        open: true,
        target_label: branch.clone(),
        target: ContextTarget::Branch(branch),
        x,
        y,
        items,
    };
}

pub fn open_tag_context_menu(s: &mut ForgeAppState, tag_name: &str, x: f32, y: f32) {
    let has_remote = !s.remotes.is_empty();
    let is_unpushed = s.unpushed_tags.iter().any(|t| t.name == tag_name)
        || s.pending_local_tags.contains(tag_name);
    let mut items = vec![
        ContextMenuItem::Action {
            id: "tag_copy_name".into(),
            label: s.i18n.t(s.locale, "ctx.tag.copyName").into(),
            shortcut: None,
            danger: false,
            disabled: false,
        },
    ];
    if has_remote {
        items.push(ContextMenuItem::Action {
            id: "tag_push".into(),
            label: s.i18n.t(s.locale, "ctx.tag.pushTag").into(),
            shortcut: None,
            danger: false,
            disabled: !is_unpushed && !s.unpushed_tags.is_empty(),
        });
    }
    items.extend([
        ContextMenuItem::Action {
            id: "tag_rename".into(),
            label: s.i18n.t(s.locale, "ctx.tag.renameTag").into(),
            shortcut: None,
            danger: false,
            disabled: false,
        },
        ContextMenuItem::Action {
            id: "tag_delete".into(),
            label: s
                .i18n
                .t_with(s.locale, "ctx.tag.deleteTag", &[("tag", tag_name)]),
            shortcut: None,
            danger: true,
            disabled: false,
        },
    ]);
    s.context_menu = ContextMenuState {
        open: true,
        target_label: tag_name.to_string(),
        target: ContextTarget::Branch(format!("tag:{tag_name}")),
        x,
        y,
        items,
    };
}

pub fn open_commit_context_menu(s: &mut ForgeAppState, sha: &str, short_sha: &str, is_pushed: bool, x: f32, y: f32) {
    let items = vec![
        ContextMenuItem::Action {
            id: "commit_cherry_pick".into(),
            label: s.i18n.t(s.locale, "ctx.history.cherryPick").into(),
            shortcut: None,
            danger: false,
            disabled: false,
        },
        ContextMenuItem::Action {
            id: "commit_reword".into(),
            label: s.i18n.t(s.locale, "rewordModal.title").into(),
            shortcut: None,
            danger: false,
            disabled: is_pushed,
        },
        ContextMenuItem::Action {
            id: "commit_squash".into(),
            label: s.i18n.t(s.locale, "hgModal.titleSquash").into(),
            shortcut: None,
            danger: false,
            disabled: is_pushed,
        },
        ContextMenuItem::Action {
            id: "commit_revert".into(),
            label: s.i18n.t(s.locale, "ctx.history.revertCommit").into(),
            shortcut: None,
            danger: false,
            disabled: false,
        },
        ContextMenuItem::Action {
            id: "commit_reset_soft".into(),
            label: s.i18n.t(s.locale, "ctx.history.resetHere").into(),
            shortcut: None,
            danger: true,
            disabled: false,
        },
        ContextMenuItem::Separator,
        ContextMenuItem::Action {
            id: "commit_create_tag".into(),
            label: s.i18n.t(s.locale, "ctx.history.createTag").into(),
            shortcut: None,
            danger: false,
            disabled: false,
        },
        ContextMenuItem::Action {
            id: "commit_compare_head".into(),
            label: s.i18n.t(s.locale, "ctx.history.compareWithHead").into(),
            shortcut: None,
            danger: false,
            disabled: false,
        },
        ContextMenuItem::Action {
            id: "commit_ai_explain".into(),
            label: format!("✦ {}", s.i18n.t(s.locale, "ai.explainCommitBtn")),
            shortcut: None,
            danger: false,
            disabled: false,
        },
        ContextMenuItem::Separator,
        ContextMenuItem::Action {
            id: "commit_copy_sha".into(),
            label: format!("{} ({short_sha})", s.i18n.t(s.locale, "ctx.history.copySha")),
            shortcut: None,
            danger: false,
            disabled: false,
        },
    ];
    s.context_menu = ContextMenuState {
        open: true,
        target_label: short_sha.to_string(),
        target: ContextTarget::Commit(sha.to_string()),
        x,
        y,
        items,
    };
}

fn execute_context_action(s: &mut ForgeAppState, action_id: &str, tx: &mut rune::Tx) {
    let target = s.context_menu.target.clone();
    s.context_menu.open = false;

    match (target, action_id) {
        (ContextTarget::File(path), "file_stage") | (ContextTarget::File(path), "file_unstage") => {
            s.toggle_stage(&path);
        }
        (ContextTarget::File(path), "file_conflict") => {
            s.open_conflict_editor(&path);
        }
        (ContextTarget::File(path), "file_discard") => {
            if s.prefs.confirm_discard {
                s.confirm_title = s.i18n.t(s.locale, "app.status.discardFileTitle").into();
                s.confirm_message = s.i18n.t_with(s.locale, "app.status.discardFileMsg", &[("path", &path)]);
                s.confirm_target = path;
                s.confirm_action = ConfirmAction::DiscardFile;
                s.active_modal = Some(ModalKind::Confirm);
            } else {
                match forge_core::git::discard_changes(&s.repo_path, &path) {
                    Ok(_) => {
                        s.refresh_repo();
                        let msg = s.i18n.t_with(s.locale, "statusMsg.discardedFile", &[("path", &path)]);
                        s.set_status(msg, false);
                    }
                    Err(e) => s.set_status(e, true),
                }
            }
        }
        (ContextTarget::File(path), "file_blame") => {
            s.open_inspect_modal(&path, InspectTab::Blame);
        }
        (ContextTarget::File(path), "file_history") => {
            s.open_inspect_modal(&path, InspectTab::FileHistory);
        }
        (ContextTarget::File(path), "file_gitignore") => {
            match forge_core::git::add_to_gitignore(&s.repo_path, &path) {
                Ok(_) => {
                    s.refresh_repo();
                    let msg = s.i18n.t_with(s.locale, "app.status.addedGitignore", &[("path", &path)]);
                    s.set_status(msg, false);
                }
                Err(e) => s.set_status(e, true),
            }
        }
        (ContextTarget::File(path), "file_open_editor") => {
            let full = std::path::Path::new(&s.repo_path).join(&path);
            let ed = s.prefs.external_editor.trim().to_string();
            let ed_opt = if ed.is_empty() || ed == "system" { None } else { Some(ed.as_str()) };
            if let Err(e) = forge_core::system::open_in_editor(&full.to_string_lossy(), ed_opt) {
                s.set_status(e, true);
            }
        }
        (ContextTarget::File(path), "file_copy_path") => {
            let full = std::path::Path::new(&s.repo_path).join(&path);
            tx.copy(full.to_string_lossy().to_string());
            let full_str = full.display().to_string();
            let msg = s.i18n.t_with(s.locale, "statusMsg.copiedValue", &[("value", &full_str)]);
            s.set_status(msg, false);
        }
        (ContextTarget::File(path), "file_copy_rel_path") => {
            tx.copy(path.clone());
            let msg = s.i18n.t_with(s.locale, "statusMsg.copiedValue", &[("value", &path)]);
            s.set_status(msg, false);
        }
        (ContextTarget::File(path), "file_reveal") => {
            let full = std::path::Path::new(&s.repo_path).join(&path);
            if let Err(e) = forge_core::system::open_in_file_manager(&full.to_string_lossy()) {
                s.set_status(e, true);
            }
        }
        (ContextTarget::File(_), "diff_toggle_wrap") => {
            s.diff_wrap = !s.diff_wrap;
        }
        (ContextTarget::File(path), "diff_toggle_ws") => {
            s.ignore_whitespace = !s.ignore_whitespace;
            s.load_file_diff(&path);
        }
        (ContextTarget::Commit(sha), "commit_cherry_pick") => {
            match forge_core::git::cherry_pick(&s.repo_path, &sha) {
                Ok(_) => {
                    s.refresh_repo();
                    let msg = s.i18n.t(s.locale, "app.status.cherryPickDone").to_string();
                    s.set_status(msg, false);
                }
                Err(e) => s.handle_git_sync_error(&e),
            }
        }
        (ContextTarget::Commit(sha), "commit_revert") => {
            match forge_core::git::revert_commit(&s.repo_path, &sha) {
                Ok(_) => {
                    s.refresh_repo();
                    let msg = s.i18n.t(s.locale, "app.status.revertDone").to_string();
                    s.set_status(msg, false);
                }
                Err(e) => s.handle_git_sync_error(&e),
            }
        }
        (ContextTarget::Commit(sha), "commit_reset_soft") => {
            s.confirm_title = s.i18n.t(s.locale, "app.status.resetTitle").into();
            s.confirm_message = s.i18n.t_with(s.locale, "app.status.resetMsg", &[("sha", &sha)]);
            s.confirm_target = sha;
            s.confirm_action = ConfirmAction::ResetSoft;
            s.active_modal = Some(ModalKind::Confirm);
        }
        (ContextTarget::Commit(sha), "commit_create_tag") => {
            s.open_create_tag_modal(Some(&sha));
        }
        (ContextTarget::Commit(sha), "commit_reword") => {
            let sum = s
                .commits
                .iter()
                .find(|c| c.info.sha == sha)
                .map(|c| c.info.summary.clone())
                .unwrap_or_default();
            s.open_reword_modal(&sha, &sum);
        }
        (ContextTarget::Commit(sha), "commit_squash") => {
            let idx = s
                .commits
                .iter()
                .position(|c| c.info.sha == sha)
                .unwrap_or(1);
            let sum = s
                .commits
                .get(idx)
                .map(|c| c.info.summary.clone())
                .unwrap_or_default();
            s.open_squash_modal(idx + 1, &sum);
        }
        (ContextTarget::Commit(sha), "commit_ai_explain") => {
            s.ai_task = "explain_commit".into();
            s.ai_response.clear();
            let msg = s
                .commits
                .iter()
                .find(|c| c.info.sha == sha)
                .map(|c| format!("Explain commit {}: {}", c.info.short_sha, c.info.summary))
                .unwrap_or(sha);
            crate::utils::set_text_edit(&mut s.modal_input_1_edit, &msg);
            s.active_modal = Some(ModalKind::AiAssistant);
        }
        (ContextTarget::Commit(sha), "commit_compare_head") => {
            s.open_compare_modal(Some(&sha), Some("HEAD"));
        }
        (ContextTarget::Commit(sha), "commit_copy_sha") => {
            tx.copy(sha.clone());
            let msg = s.i18n.t_with(s.locale, "ctx.status.copiedSha", &[("sha", &sha)]);
            s.set_status(msg, false);
        }
        (ContextTarget::Repo, "repo_open") => {
            s.open_open_repo_modal();
        }
        (ContextTarget::Repo, "repo_remotes") => {
            s.open_remotes_modal();
        }
        (ContextTarget::Repo, "repo_reveal") => {
            if let Err(e) = forge_core::system::open_in_file_manager(&s.repo_path) {
                s.set_status(e, true);
            }
        }
        (ContextTarget::Repo, "repo_refresh") => {
            s.refresh_repo();
        }
        (ContextTarget::Branch(b), "tag_copy_name") => {
            if let Some(tag) = b.strip_prefix("tag:") {
                tx.copy(tag.to_string());
                let msg = s.i18n.t_with(s.locale, "ctx.status.copiedTag", &[("tag", tag)]);
                s.set_status(msg, false);
            }
        }
        (ContextTarget::Branch(b), "tag_push") => {
            if let Some(tag) = b.strip_prefix("tag:") {
                s.push_single_tag(tag);
            }
        }
        (ContextTarget::Branch(b), "tag_rename") => {
            if let Some(tag) = b.strip_prefix("tag:") {
                s.open_rename_tag_modal(tag);
            }
        }
        (ContextTarget::Branch(b), "tag_delete") => {
            if let Some(tag) = b.strip_prefix("tag:") {
                s.confirm_title = s.i18n.t(s.locale, "app.status.deleteTagTitle").into();
                s.confirm_message = s.i18n.t_with(s.locale, "app.status.deleteTagMsg", &[("name", tag)]);
                s.confirm_target = tag.to_string();
                s.confirm_action = ConfirmAction::DeleteTag;
                s.active_modal = Some(ModalKind::Confirm);
            }
        }
        (ContextTarget::Branch(_), "branch_open") => {
            s.active_modal = Some(ModalKind::Branch);
        }
        (ContextTarget::Branch(b), "branch_rename") => {
            s.branch_rename_target = Some(b.clone());
            crate::utils::set_text_edit(&mut s.modal_input_2_edit, &b);
            s.active_modal = Some(ModalKind::Branch);
        }
        (ContextTarget::Branch(b), "branch_compare") => {
            s.open_compare_modal(Some(&b), Some("HEAD"));
        }
        (ContextTarget::Branch(_), "branch_push") => {
            s.push_origin();
        }
        _ => {}
    }
}

pub fn context_menu_overlay(s: &ForgeAppState, t: ForgeTokens) -> El {
    let menu_w = 240.0;
    let est_h = (s.context_menu.items.len() as f32) * 30.0 + 24.0;
    let x = s.context_menu.x.min((s.window_size[0] - menu_w - 8.0).max(8.0)).max(8.0);
    let y = s.context_menu.y.min((s.window_size[1] - est_h - 8.0).max(8.0)).max(8.0);

    let mut list = col().w_full().gap(2.0);
    if !s.context_menu.target_label.is_empty() {
        list = list.child(
            el().w_full().min_w(0.0).px(8.0).py(4.0).child(
                text(s.context_menu.target_label.clone())
                    .font(type_::LABEL)
                    .color(c(t.text_muted))
                    .truncate(),
            ),
        );
    }

    for (idx, item) in s.context_menu.items.iter().enumerate() {
        match item {
            ContextMenuItem::Separator => {
                list = list.child(el().w_full().h(1.0).my(2.0).fill(c(t.border_muted)));
            }
            ContextMenuItem::Action {
                id,
                label,
                shortcut,
                danger,
                disabled,
            } => {
                let id_owned = id.clone();
                let mut r = row()
                    .w_full()
                    .justify_between()
                    .items_center()
                    .child(
                        text(label.clone()).font(type_::BODY).color(if *disabled {
                            c(t.text_muted)
                        } else if *danger {
                            c(t.deleted)
                        } else {
                            c(t.text)
                        }),
                    );
                if let Some(sc) = shortcut {
                    r = r.child(text(sc.clone()).font(type_::LABEL).color(c(t.text_muted)));
                }
                let mut btn = el()
                    .key(format!("ctx-item-{idx}"))
                    .w_full()
                    .px(8.0)
                    .py(6.0)
                    .radius(t.radius_sm)
                    .fill(c(t.surface_elevated));
                if *disabled {
                    btn = btn.disabled(true).opacity(0.45).cursor(Cursor::NotAllowed);
                } else {
                    btn = btn
                        .hover_fill(if *danger { c(t.danger_bg) } else { c(t.bg_hover) })
                        .cursor(Cursor::Pointer)
                        .on_press(move |s: &mut ForgeAppState, tx: &mut rune::Tx| {
                            execute_context_action(s, &id_owned, tx)
                        });
                }
                list = list.child(btn.child(r));
            }
        }
    }

    let menu_box = with_shadow(
        el().key("context-menu")
            .role("menu")
            .modal(true, |s: &mut ForgeAppState| s.context_menu.open = false)
            .absolute(x, y)
            .w(menu_w)
            .padding(6.0)
            .radius(t.radius_md)
            .fill(c(t.surface_elevated))
            .border(t.panel_border_width, c(t.border)),
        t,
        t.shadow_md_offset,
    )
        .child(list);

    el().key("context-menu-overlay")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .on_escape(|s: &mut ForgeAppState, _tx| s.context_menu.open = false)
        .child(
            el().key("context-menu-backdrop")
                .absolute(0.0, 0.0)
                .w_full()
                .h_full(),
        )
        .child(menu_box)
}
