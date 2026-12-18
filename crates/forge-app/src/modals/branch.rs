use crate::components::icons::{icon, Icon};
use crate::components::modal::modal_frame;
use crate::components::option_card::option_card;
use crate::components::{
    badge_pill, checkbox_row, control_btn, danger_btn, input_box, primary_btn, round_pill,
    secondary_btn,
};
use crate::state::{c, BranchModalTab, ConfirmAction, ForgeAppState, ModalKind};
use crate::utils::set_text_edit;
use forge_theme::ForgeTokens;
use rune::tok::type_;
use rune::{col, el, row, text, text_input, Cursor, El, ScrollSpec};

pub fn branch_modal(s: &ForgeAppState, t: ForgeTokens) -> El {
    let query = s.branch_search_edit.text.trim().to_ascii_lowercase();
    let local_count = s.branch_infos.iter().filter(|b| !b.is_remote).count();
    let remote_count = s.branch_infos.iter().filter(|b| b.is_remote).count();
    let all_count = s.branch_infos.len();

    let tabs = row()
        .w_full()
        .gap(6.0)
        .child(
            control_btn(
                "branch-tab-all",
                s.i18n.t_with(s.locale, "branchModal.tabAll", &[("count", &all_count.to_string())]),
                s.branch_modal_tab == BranchModalTab::All,
                t,
            )
            .on_press(|s: &mut ForgeAppState| s.branch_modal_tab = BranchModalTab::All),
        )
        .child(
            control_btn(
                "branch-tab-local",
                s.i18n.t_with(s.locale, "branchModal.tabLocal", &[("count", &local_count.to_string())]),
                s.branch_modal_tab == BranchModalTab::Local,
                t,
            )
            .on_press(|s: &mut ForgeAppState| s.branch_modal_tab = BranchModalTab::Local),
        )
        .child(
            control_btn(
                "branch-tab-remote",
                s.i18n.t_with(s.locale, "branchModal.tabRemote", &[("count", &remote_count.to_string())]),
                s.branch_modal_tab == BranchModalTab::Remote,
                t,
            )
            .on_press(|s: &mut ForgeAppState| s.branch_modal_tab = BranchModalTab::Remote),
        );

    let search_bar = row()
        .w_full()
        .gap(8.0)
        .items_center()
        .child(
            input_box(
                text_input(&s.branch_search_edit, rune::TextStyle::new(13.0, 400.0))
                    .key("branch-search-input")
                    .single_line()
                    .placeholder(s.i18n.t(s.locale, "branchModal.filterPlaceholder"), c(t.text_muted))
                    .on_edit(|s: &mut ForgeAppState| &mut s.branch_search_edit),
                false,
                t,
            )
            .grow(1.0),
        )
        .child(
            secondary_btn("branch-fetch-all-btn", s.i18n.t(s.locale, "branchModal.fetchAllBtn"), t)
                .on_press(|s: &mut ForgeAppState| s.fetch_origin()),
        );

    let recent_chips: Vec<String> = s
        .prefs
        .recent_branches
        .iter()
        .filter(|b| *b != &s.current_branch && s.branches.contains(b))
        .take(5)
        .cloned()
        .collect();

    let mut chips_row = row().w_full().flex_wrap().gap(6.0).items_center();
    if !recent_chips.is_empty() && query.is_empty() {
        chips_row = chips_row.child(
            text("Recent:")
                .font(type_::LABEL)
                .color(c(t.text_muted)),
        );
        for (ci, rb) in recent_chips.iter().enumerate() {
            let rb_owned = rb.clone();
            chips_row = chips_row.child(
                el().key(format!("branch-recent-chip-{ci}"))
                    .px(8.0)
                    .py(3.0)
                    .radius(t.radius_sm)
                    .fill(c(t.surface_elevated))
                    .hover_fill(c(t.bg_selected))
                    .border(1.0, c(t.border))
                    .cursor(Cursor::Pointer)
                    .on_press(move |s: &mut ForgeAppState| {
                        s.active_modal = None;
                        s.switch_branch(&rb_owned);
                    })
                    .child(text(rb.clone()).font(type_::LABEL).color(c(t.text))),
            );
        }
    }

    let mut list = col().w_full().gap(4.0);
    // Sort pinned branches first (preserving order)
    let mut ordered: Vec<_> = s.branch_infos.iter().enumerate().collect();
    ordered.sort_by_key(|(_, b)| {
        let is_cur = b.is_current || b.name == s.current_branch;
        let is_pin = s.prefs.pinned_branches.contains(&b.name);
        if is_cur { 0 } else if is_pin { 1 } else { 2 }
    });

    for (idx, b) in ordered {
        let show_tab = match s.branch_modal_tab {
            BranchModalTab::All => true,
            BranchModalTab::Local => !b.is_remote,
            BranchModalTab::Remote => b.is_remote,
        };
        if !show_tab {
            continue;
        }
        if !query.is_empty() && !b.name.to_ascii_lowercase().contains(&query) {
            continue;
        }
        let is_cur = b.is_current || b.name == s.current_branch;
        let is_pinned = s.prefs.pinned_branches.contains(&b.name);
        let b_name = b.name.clone();
        let b_pin = b.name.clone();
        let b_del = b.name.clone();
        let b_merge = b.name.clone();
        let b_rename = b.name.clone();
        let b_cmp = b.name.clone();

        let mut badges = row().gap(4.0).items_center();
        if is_cur {
            badges = badges.child(badge_pill(
                s.i18n.t(s.locale, "branchModal.activeTag"),
                t.accent_soft,
                t.text_accent,
                t.accent,
                t,
            ));
        } else if b.is_remote {
            badges = badges.child(badge_pill(
                s.i18n.t(s.locale, "branchModal.remoteBadge"),
                t.bg_subtle,
                t.text_muted,
                t.border_muted,
                t,
            ));
        }
        if let Some(ab) = s.branch_divergence_map.get(&b.name) {
            if ab.ahead > 0 || ab.behind > 0 {
                badges = badges.child(round_pill(
                    format!("↑{} ↓{}", ab.ahead, ab.behind),
                    t.warn_bg,
                    t.warning,
                    t,
                ));
            }
        }

        let mut actions = row().gap(4.0).items_center();
        if !b.is_remote {
            actions = actions.child(
                el().key(format!("branch-pin-{idx}"))
                    .size(24.0, 24.0)
                    .center()
                    .radius(t.radius_sm)
                    .fill(if is_pinned { c(t.bg_selected) } else { c(t.surface) })
                    .hover_fill(c(t.bg_hover))
                    .border(1.0, if is_pinned { c(t.accent) } else { c(t.border_muted) })
                    .cursor(Cursor::Pointer)
                    .on_press(move |s: &mut ForgeAppState| {
                        if let Some(pos) = s.prefs.pinned_branches.iter().position(|x| x == &b_pin) {
                            s.prefs.pinned_branches.remove(pos);
                        } else {
                            s.prefs.pinned_branches.push(b_pin.clone());
                        }
                        s.persist_prefs();
                    })
                    .child(icon(Icon::Pin, 12.0, if is_pinned { t.text_accent } else { t.text_muted })),
            );
        }
        if !is_cur {
            actions = actions
                .child(
                    secondary_btn(format!("branch-merge-{idx}"), s.i18n.t(s.locale, "branchModal.mergeBtn"), t)
                        .on_press(move |s: &mut ForgeAppState| {
                            match forge_core::git::merge_branch(&s.repo_path, &b_merge, None) {
                                Ok(msg) => {
                                    s.active_modal = None;
                                    s.refresh_repo();
                                    s.set_status(msg, false);
                                }
                                Err(e) => s.handle_git_sync_error(&e),
                            }
                        }),
                )
                .child(
                    secondary_btn(format!("branch-cmp-{idx}"), s.i18n.t(s.locale, "branchModal.compareBtn"), t)
                        .on_press(move |s: &mut ForgeAppState| {
                            let cur = s.current_branch.clone();
                            s.open_compare_modal(Some(&cur), Some(&b_cmp));
                        }),
                );
        }
        if !b.is_remote {
            actions = actions.child(
                secondary_btn(format!("branch-ren-{idx}"), s.i18n.t(s.locale, "branchModal.renameBtn"), t)
                    .on_press(move |s: &mut ForgeAppState| {
                        s.branch_rename_target = Some(b_rename.clone());
                        set_text_edit(&mut s.modal_input_2_edit, &b_rename);
                    }),
            );
        }
        if !is_cur && !b.is_remote {
            actions = actions.child(
                danger_btn(format!("modal-branch-del-{idx}"), s.i18n.t(s.locale, "branchModal.deleteBtn"), t)
                    .on_press(move |s: &mut ForgeAppState| {
                        s.confirm_title = s.i18n.t(s.locale, "branchModal.deleteTitle").into();
                        s.confirm_message = s.i18n.t_with(s.locale, "branchModal.deleteMsg", &[("name", &b_del)]);
                        s.confirm_target = b_del.clone();
                        s.confirm_action = ConfirmAction::DeleteBranch;
                        s.active_modal = Some(ModalKind::Confirm);
                    }),
            );
        }

        list = list.child(
            row()
                .key(format!("modal-branch-item-{idx}"))
                .w_full()
                .padding(8.0)
                .justify_between()
                .items_center()
                .radius(t.radius_sm)
                .fill(if is_cur { c(t.bg_selected) } else { c(t.surface_elevated) })
                .hover_fill(c(t.bg_hover))
                .border(1.0, if is_cur { c(t.accent) } else { c(t.border_muted) })
                .cursor(Cursor::Pointer)
                .on_press(move |s: &mut ForgeAppState| {
                    if !s.prefs.recent_branches.contains(&b_name) {
                        s.prefs.recent_branches.insert(0, b_name.clone());
                        s.prefs.recent_branches.truncate(10);
                        s.persist_prefs();
                    }
                    s.active_modal = None;
                    s.switch_branch(&b_name);
                })
                .child(
                    row()
                        .gap(8.0)
                        .items_center()
                        .child(icon(Icon::Branch, 13.0, if is_cur { t.text_accent } else { t.text_muted }))
                        .child(text(b.name.clone()).font(type_::BODY).color(c(t.text)))
                        .child(badges),
                )
                .child(actions),
        );
    }

    let mut body = col()
        .w_full()
        .gap(10.0)
        .child(tabs)
        .child(search_bar);
    if !recent_chips.is_empty() && query.is_empty() {
        body = body.child(chips_row);
    }
    body = body.child(
        col()
            .w_full()
            .max_h(250.0)
            .scroll(ScrollSpec::default())
            .child(list),
    );

    if let Some(old_name) = &s.branch_rename_target {
        let old_owned = old_name.clone();
        body = body.child(
            col()
                .w_full()
                .gap(8.0)
                .padding(10.0)
                .radius(t.radius_sm)
                .fill(c(t.bg_subtle))
                .border(1.0, c(t.border))
                .child(
                    row()
                        .w_full()
                        .gap(8.0)
                        .items_center()
                        .child(
                            text(s.i18n.t_with(
                                s.locale,
                                "branchModal.renameLabel",
                                &[("name", &old_owned)],
                            ))
                            .font(type_::BODY)
                            .color(c(t.text)),
                        )
                        .child(
                            input_box(
                                text_input(&s.modal_input_2_edit, rune::TextStyle::new(13.0, 400.0))
                                    .key("branch-rename-input")
                                    .single_line()
                                    .on_edit(|s: &mut ForgeAppState| &mut s.modal_input_2_edit),
                                false,
                                t,
                            )
                            .grow(1.0),
                        )
                        .child(
                            primary_btn("branch-rename-save", s.i18n.t(s.locale, "common.save"), false, t)
                                .on_press(move |s: &mut ForgeAppState| {
                                    let new_name = s.modal_input_2_edit.text.trim().to_string();
                                    if !new_name.is_empty() {
                                        match forge_core::git::rename_branch(&s.repo_path, &old_owned, &new_name) {
                                            Ok(_) => {
                                                s.branch_rename_target = None;
                                                s.refresh_repo();
                                                let msg = s.i18n.t_with(
                                                    s.locale,
                                                    "branchModal.renamedStatus",
                                                    &[("name", &new_name)],
                                                );
                                                s.set_status(msg, false);
                                            }
                                            Err(e) => s.modal_error = Some(e),
                                        }
                                    }
                                }),
                        ),
                )
                .child(checkbox_row(
                    "branch-rename-remote-cb",
                    s.i18n.t(s.locale, "branchModal.alsoRenameRemote"),
                    s.branch_rename_remote,
                    t,
                    |s| s.branch_rename_remote = !s.branch_rename_remote,
                )),
        );
    }

    // Create new branch row
    body = body.child(
        row()
            .w_full()
            .gap(8.0)
            .items_center()
            .pt(6.0)
            .border_sides([1.0, 0.0, 0.0, 0.0], c(t.border_muted))
            .child(
                el().grow(1.0)
                    .padding(7.0)
                    .radius(t.radius_sm)
                    .fill(c(t.bg_input))
                    .border(t.control_border_width, c(t.border))
                    .child(
                        text_input(&s.modal_input_1_edit, rune::TextStyle::new(13.0, 400.0))
                            .key("modal-input-1")
                            .single_line()
                            .placeholder(s.i18n.t(s.locale, "branchModal.newNamePlaceholder"), c(t.text_muted))
                            .on_edit(|s: &mut ForgeAppState| &mut s.modal_input_1_edit),
                    ),
            )
            .child(
                primary_btn("branch-create-btn", s.i18n.t(s.locale, "branchModal.createBtn"), false, t)
                    .on_press(|s: &mut ForgeAppState| {
                        let name = s.modal_input_1_edit.text.trim().to_string();
                        if name.is_empty() {
                            s.modal_error = Some(s.i18n.t(s.locale, "branchModal.emptyNameError").into());
                            return;
                        }
                        match forge_core::git::create_branch(&s.repo_path, &name) {
                            Ok(_) => {
                                let _ = forge_core::git::switch_branch(&s.repo_path, &name, None);
                                set_text_edit(&mut s.modal_input_1_edit, "");
                                s.active_modal = None;
                                s.refresh_repo();
                                let msg = s.i18n.t_with(s.locale, "branchModal.createdStatus", &[("name", &name)]);
                                s.set_status(msg, false);
                            }
                            Err(e) => s.modal_error = Some(e),
                        }
                    }),
            ),
    );

    modal_frame(
        "branch",
        s.i18n.t(s.locale, "branchModal.title"),
        None,
        620.0,
        620.0,
        body,
        s.modal_error.as_deref(),
        None,
        None,
        Some(s.i18n.t(s.locale, "common.close")),
        t,
    )
}

pub fn branch_switch_carry_modal(s: &ForgeAppState, t: ForgeTokens) -> El {
    let target = if s.branch_switch_target.is_empty() {
        "target-branch".to_string()
    } else {
        s.branch_switch_target.clone()
    };
    let source = s.current_branch.clone();

    if s.branch_carry_conflict {
        let count = s.files.iter().filter(|f| f.is_conflict).count().max(1);
        let title = s.i18n.t_with(s.locale, "branchSwitch.conflictTitle", &[("target", &target)]);
        let desc = s.i18n.t_with(
            s.locale,
            "branchSwitch.conflictDesc",
            &[("count", &count.to_string()), ("source", &source)],
        );
        let mut body = col()
            .w_full()
            .gap(10.0)
            .child(text(desc).font(type_::BODY).color(c(t.text)));
        if let Some(st_ref) = &s.branch_carry_stash_ref {
            body = body.child(
                el().w_full()
                    .padding(8.0)
                    .fill(c(t.warn_bg))
                    .border(1.0, c(t.warn_border))
                    .child(text(s.i18n.t_with(s.locale, "branchSwitch.conflictStashNote", &[("ref", st_ref)])).font(type_::BODY).color(c(t.warning))),
            );
        }
        body = body.child(
            row()
                .w_full()
                .gap(8.0)
                .child(
                    secondary_btn(
                        "carry-rollback-btn",
                        s.i18n.t_with(s.locale, "branchSwitch.rollbackBtn", &[("source", &source)]),
                        t,
                    )
                    .on_press(move |s: &mut ForgeAppState| {
                        let st_ref = s.branch_carry_stash_ref.clone();
                        match forge_core::git::rollback_branch_switch(&s.repo_path, &source, st_ref.as_deref()) {
                            Ok(_) => {
                                s.branch_carry_conflict = false;
                                s.active_modal = None;
                                s.refresh_repo();
                                let msg = s.i18n.t_with(s.locale, "branchSwitch.rolledBack", &[("source", &source)]);
                                s.set_status(msg, false);
                            }
                            Err(e) => s.modal_error = Some(e),
                        }
                    }),
                )
                .child(
                    primary_btn(
                        "carry-resolve-btn",
                        s.i18n.t(s.locale, "branchSwitch.resolveInEditorBtn"),
                        false,
                        t,
                    )
                    .on_press(|s: &mut ForgeAppState| {
                        s.branch_carry_conflict = false;
                        if let Some(cf) = s.files.iter().find(|f| f.is_conflict).map(|f| f.path.clone()) {
                            s.open_conflict_editor(&cf);
                        } else {
                            s.active_modal = Some(ModalKind::ConflictEditor);
                        }
                    }),
                ),
        );

        return modal_frame(
            "branch-carry-conflict",
            title,
            None,
            520.0,
            420.0,
            body,
            s.modal_error.as_deref(),
            None,
            None,
            Some(s.i18n.t(s.locale, "common.close")),
            t,
        );
    }

    let title = s.i18n.t_with(s.locale, "branchSwitch.title", &[("target", &target)]);
    let subtitle = s.i18n.t_with(
        s.locale,
        "branchSwitch.subtitle",
        &[("source", &source), ("target", &target)],
    );

    let mut body = col().w_full().gap(8.0);
    if let Some(prev) = &s.branch_switch_preview {
        if !prev.overlapping_files.is_empty() {
            body = body.child(
                el().w_full()
                    .padding(8.0)
                    .fill(c(t.warn_bg))
                    .border(1.0, c(t.warn_border))
                    .child(
                        text(s.i18n.t_with(
                            s.locale,
                            "branchSwitch.overlappingWarning",
                            &[("count", &prev.overlapping_files.len().to_string())],
                        ))
                        .font(type_::BODY)
                        .color(c(t.warning)),
                    ),
            );
        }
    }

    let has_overlap = s
        .branch_switch_preview
        .as_ref()
        .is_some_and(|p| !p.overlapping_files.is_empty());

    let opts = [
        (
            "carryBoth",
            "carryBothDesc",
            Some((s.i18n.t(s.locale, "branchSwitch.badgeRecommended"), false)),
        ),
        (
            "carryFilesOnly",
            "carryFilesOnlyDesc",
            if has_overlap {
                Some((s.i18n.t(s.locale, "branchSwitch.badgeConflictRisk"), true))
            } else {
                None
            },
        ),
        ("carryCommitsOnly", "carryCommitsOnlyDesc", None),
        ("carryNeitherDirty", "carryNeitherDescDirty", None),
    ];

    for (idx, (tk, dk, badge)) in opts.iter().enumerate() {
        let key_t = format!("branchSwitch.{tk}");
        let key_d = format!("branchSwitch.{dk}");
        let card_title = s.i18n.t(s.locale, &key_t).to_string();
        let card_desc = s.i18n.t_with(
            s.locale,
            &key_d,
            &[("source", &source), ("target", &target)],
        );
        body = body.child(option_card(
            format!("modal-opt-card-{idx}"),
            &card_title,
            &card_desc,
            *badge,
            s.modal_option == idx,
            t,
            move |s: &mut ForgeAppState| s.modal_option = idx,
        ));
    }

    let target_exec = target.clone();
    modal_frame(
        "branch-switch-carry",
        title,
        Some(subtitle),
        560.0,
        580.0,
        body,
        s.modal_error.as_deref(),
        Some(s.i18n.t(s.locale, "common.confirmContinue")),
        Some(Box::new(move |s: &mut ForgeAppState| {
            let mode = match s.modal_option {
                0 => "both",
                1 => "files",
                2 => "commits",
                _ => "none",
            };
            match forge_core::git::switch_branch_with_carry(&s.repo_path, &target_exec, mode) {
                Ok(outcome) => {
                    if outcome.has_conflicts {
                        s.branch_carry_conflict = true;
                        s.branch_carry_stash_ref = outcome.stash_ref;
                        s.refresh_repo();
                    } else {
                        s.active_modal = None;
                        s.refresh_repo();
                        let msg = s.i18n.t_with(s.locale, "branchSwitch.switched", &[("name", &target_exec)]);
                        s.set_status(msg, false);
                    }
                }
                Err(e) => s.modal_error = Some(e),
            }
        })),
        Some(s.i18n.t(s.locale, "common.cancel")),
        t,
    )
}

pub fn divergent_branches_modal(s: &ForgeAppState, t: ForgeTokens) -> El {
    let branch = s.current_branch.clone();
    let title = s.i18n.t(s.locale, "divergentModal.title");
    let subtitle = s.i18n.t_with(s.locale, "divergentModal.subtitle", &[("branch", &branch)]);

    let body = col()
        .w_full()
        .gap(10.0)
        .child(text(s.i18n.t(s.locale, "divergentModal.explanation")).font(type_::BODY).color(c(t.text_muted)))
        .child(option_card(
            "modal-opt-card-0",
            s.i18n.t(s.locale, "divergentModal.rebaseLabel"),
            s.i18n.t(s.locale, "divergentModal.rebaseDesc"),
            Some((s.i18n.t(s.locale, "divergentModal.rebaseTag"), false)),
            s.modal_option == 0,
            t,
            |s| s.modal_option = 0,
        ))
        .child(option_card(
            "modal-opt-card-1",
            s.i18n.t(s.locale, "divergentModal.mergeLabel"),
            s.i18n.t(s.locale, "divergentModal.mergeDesc"),
            Some((s.i18n.t(s.locale, "divergentModal.mergeTag"), false)),
            s.modal_option == 1,
            t,
            |s| s.modal_option = 1,
        ));

    let primary = if s.modal_option == 0 {
        s.i18n.t(s.locale, "divergentModal.pullRebaseBtn")
    } else {
        s.i18n.t(s.locale, "divergentModal.pullMergeBtn")
    };

    modal_frame(
        "divergent-branches",
        title,
        Some(subtitle),
        520.0,
        480.0,
        body,
        s.modal_error.as_deref(),
        Some(primary),
        Some(Box::new(|s: &mut ForgeAppState| {
            let upstream = format!("origin/{}", s.current_branch);
            let res = if s.modal_option == 0 {
                forge_core::git::rebase_branch(&s.repo_path, &upstream)
            } else {
                forge_core::git::merge_branch(&s.repo_path, &upstream, None)
            };
            match res {
                Ok(m) => {
                    s.active_modal = None;
                    s.refresh_repo();
                    s.set_status(m, false);
                }
                Err(e) => s.handle_git_sync_error(&e),
            }
        })),
        Some(s.i18n.t(s.locale, "common.cancel")),
        t,
    )
}

pub fn protected_branch_modal(s: &ForgeAppState, t: ForgeTokens) -> El {
    let branch = s.current_branch.clone();
    let subtitle = s.i18n.t_with(s.locale, "protectedBranchModal.subtitle", &[("branch", &branch)]);

    let body = col()
        .w_full()
        .gap(10.0)
        .child(text(s.i18n.t(s.locale, "protectedBranchModal.explanation")).font(type_::BODY).color(c(t.text_muted)))
        .child(text(s.i18n.t(s.locale, "protectedBranchModal.newBranchLabel")).font(type_::LABEL).color(c(t.text)))
        .child(
            el().w_full()
                .padding(7.0)
                .fill(c(t.bg_input))
                .border(t.control_border_width, c(t.border))
                .child(
                    text_input(&s.modal_input_1_edit, rune::TextStyle::new(13.0, 400.0))
                        .key("modal-input-1")
                        .single_line()
                        .placeholder(s.i18n.t(s.locale, "protectedBranchModal.newBranchPlaceholder"), c(t.text_muted))
                        .on_edit(|s: &mut ForgeAppState| &mut s.modal_input_1_edit),
                ),
        );

    modal_frame(
        "protected-branch",
        s.i18n.t(s.locale, "protectedBranchModal.title"),
        Some(subtitle),
        500.0,
        420.0,
        body,
        s.modal_error.as_deref(),
        Some(s.i18n.t(s.locale, "protectedBranchModal.createAndPushBtn")),
        Some(Box::new(|s: &mut ForgeAppState| {
            let new_branch = s.modal_input_1_edit.text.trim().to_string();
            if new_branch.is_empty() {
                s.modal_error = Some(s.i18n.t(s.locale, "branchModal.emptyNameError").into());
                return;
            }
            if let Err(e) = forge_core::git::create_branch(&s.repo_path, &new_branch) {
                s.modal_error = Some(e);
                return;
            }
            if let Err(e) = forge_core::git::switch_branch(&s.repo_path, &new_branch, None) {
                s.modal_error = Some(e);
                return;
            }
            match forge_core::git::push(&s.repo_path, Some("origin"), Some(&new_branch), None) {
                Ok(_) => {
                    s.active_modal = None;
                    s.refresh_repo();
                    let msg = s.i18n.t(s.locale, "app.status.pushDone").to_string();
                    s.set_status(msg, false);
                }
                Err(e) => s.modal_error = Some(e),
            }
        })),
        Some(s.i18n.t(s.locale, "common.cancel")),
        t,
    )
}
