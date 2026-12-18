use crate::components::with_shadow;
use crate::state::{
    c, ConfirmAction, ContextMenuItem, ContextMenuState, ContextTarget, ForgeAppState, InspectTab,
    ModalKind,
};
use crate::utils::set_text_edit;
use forge_theme::ForgeTokens;
use rune::tok::type_;
use rune::{col, el, row, text, El};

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
    items.push(ContextMenuItem::Action {
        id: "file_open_editor".into(),
        label: s.i18n.t_with(s.locale, "ctx.common.openInEditor", &[("editor", &s.prefs.external_editor)]),
        shortcut: None,
        danger: false,
        disabled: false,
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
        ContextMenuItem::Separator,
        ContextMenuItem::Action {
            id: "commit_copy_sha".into(),
            label: format!("{} ({short_sha})", s.i18n.t(s.locale, "ctx.history.copySha")),
            shortcut: None,
            danger: false,
            disabled: is_pushed && false,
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

fn execute_context_action(s: &mut ForgeAppState, action_id: &str) {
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
            s.confirm_title = s.i18n.t(s.locale, "app.status.discardFileTitle").into();
            s.confirm_message = s.i18n.t_with(s.locale, "app.status.discardFileMsg", &[("path", &path)]);
            s.confirm_target = path;
            s.confirm_action = ConfirmAction::DiscardFile;
            s.active_modal = Some(ModalKind::Confirm);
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
            let _ = crate::platform::open_external(&full.to_string_lossy());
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
            s.history_github_tab = crate::state::HistoryGithubTab::CreateTag;
            s.modal_input_2 = sha.clone();
            set_text_edit(&mut s.modal_input_2_edit, &sha);
            s.active_modal = Some(ModalKind::HistoryGithub);
        }
        (ContextTarget::Commit(sha), "commit_compare_head") => {
            s.open_compare_modal(Some(&sha), Some("HEAD"));
        }
        (ContextTarget::Commit(sha), "commit_copy_sha") => {
            let msg = s.i18n.t_with(s.locale, "ctx.status.copiedSha", &[("sha", &sha)]);
            s.set_status(msg, false);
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
            el().w_full().px(8.0).py(4.0).child(
                text(s.context_menu.target_label.clone())
                    .font(type_::LABEL)
                    .color(c(t.text_muted)),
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
                if !disabled {
                    btn = btn.on_press(move |s: &mut ForgeAppState| execute_context_action(s, &id_owned));
                }
                list = list.child(btn.child(r));
            }
        }
    }

    let menu_box = with_shadow(
        el().key("context-menu")
            .absolute(x, y)
            .w(menu_w)
            .padding(6.0)
            .radius(t.radius_md)
            .fill(c(t.surface_elevated))
            .border(t.panel_border_width, c(t.border)),
        t,
        t.shadow_md_offset,
    )
        .on_press(|_s: &mut ForgeAppState| {})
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
                .h_full()
                .on_press(|s: &mut ForgeAppState| s.context_menu.open = false),
        )
        .child(menu_box)
}
