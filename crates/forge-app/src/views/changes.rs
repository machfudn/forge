use crate::components::context_menu::open_file_context_menu;
use crate::components::dropdown::dropdown_trigger;
use crate::components::{control_btn, danger_btn, primary_btn, secondary_btn, with_shadow};
use crate::state::{
    c, ChangesFilter, ConfirmAction, DropdownId, ForgeAppState, ModalKind,
};
use crate::utils::{set_text_edit, split_dir_and_file};
use forge_theme::ForgeTokens;
use rune::tok::type_;
use rune::{col, el, row, text, text_input, El, PointerPress, ScrollSpec};

pub fn changes_view(s: &ForgeAppState, t: ForgeTokens) -> El {
    let staged_count = s.files.iter().filter(|f| f.staged).count();
    let has_conflicts = s.files.iter().any(|f| f.is_conflict)
        || s.repo_status.as_ref().is_some_and(|st| st.has_conflicts);

    let mut file_panel = col()
        .key("changes-files-panel")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .fill(c(t.bg_panel))
        .border(t.panel_border_width, c(t.border));

    // Active Git operation banners (Merge / Rebase / Cherry-pick / Revert / Bisect)
    if let Some(st) = &s.repo_status {
        if st.in_merge || st.in_rebase || st.in_cherry_pick || st.in_revert || st.in_bisect {
            let (label_key, cont_kind) = if st.in_merge {
                ("changes.inMerge", "merge")
            } else if st.in_rebase {
                ("changes.inRebase", "rebase")
            } else if st.in_cherry_pick {
                ("changes.inCherryPick", "cherry")
            } else if st.in_revert {
                ("changes.inRevert", "revert")
            } else {
                ("changes.inBisect", "bisect")
            };

            let mut banner_btns = row().gap(6.0).items_center();
            if cont_kind == "bisect" {
                banner_btns = banner_btns
                    .child(secondary_btn("banner-bisect-open", s.i18n.t(s.locale, "changes.openBisectWizard"), t).on_press(|s: &mut ForgeAppState| s.active_modal = Some(ModalKind::BisectWizard)))
                    .child(danger_btn("banner-bisect-abort", s.i18n.t(s.locale, "changes.abortBisect"), t).on_press(|s: &mut ForgeAppState| {
                        let _ = forge_core::git::bisect_reset(&s.repo_path);
                        s.refresh_repo();
                    }));
            } else {
                let kind_c = cont_kind;
                let kind_a = cont_kind;
                banner_btns = banner_btns
                    .child(
                        primary_btn("banner-op-continue", s.i18n.t(s.locale, "changes.continueMerge"), has_conflicts, t)
                            .on_press(move |s: &mut ForgeAppState| {
                                let res = match kind_c {
                                    "merge" => forge_core::git::continue_merge(&s.repo_path),
                                    "rebase" => forge_core::git::continue_rebase(&s.repo_path),
                                    "cherry" => forge_core::git::continue_cherry_pick(&s.repo_path),
                                    _ => forge_core::git::continue_revert(&s.repo_path),
                                };
                                match res {
                                    Ok(m) => {
                                        s.refresh_repo();
                                        s.set_status(m, false);
                                    }
                                    Err(e) => s.handle_git_sync_error(&e),
                                }
                            }),
                    )
                    .child(
                        danger_btn("banner-op-abort", s.i18n.t(s.locale, "changes.abortMerge"), t)
                            .on_press(move |s: &mut ForgeAppState| {
                                let res = match kind_a {
                                    "merge" => forge_core::git::abort_merge(&s.repo_path),
                                    "rebase" => forge_core::git::abort_rebase(&s.repo_path),
                                    "cherry" => forge_core::git::abort_cherry_pick(&s.repo_path),
                                    _ => forge_core::git::abort_revert(&s.repo_path),
                                };
                                match res {
                                    Ok(()) => {
                                        s.refresh_repo();
                                        s.set_status("Aborted operation", false);
                                    }
                                    Err(e) => s.set_status(e, true),
                                }
                            }),
                    );
            }

            file_panel = file_panel.child(
                row()
                    .w_full()
                    .padding(8.0)
                    .justify_between()
                    .items_center()
                    .fill(c(t.warn_bg))
                    .border_sides([0.0, 0.0, 1.0, 0.0], c(t.warn_border))
                    .child(text(s.i18n.t(s.locale, label_key)).font(type_::BODY).color(c(t.warning)))
                    .child(banner_btns),
            );
        }
    }

    // File panel header: PERUBAHAN FILE (N) + bulk buttons
    let header_label = s.i18n.t_with(
        s.locale,
        "changes.headerTitle",
        &[("total", &s.files.len().to_string())],
    );
    let file_header = row()
        .w_full()
        .px(10.0)
        .py(8.0)
        .justify_between()
        .items_center()
        .border_sides([0.0, 0.0, t.panel_border_width, 0.0], c(t.border))
        .fill(c(t.bg_sidebar))
        .child(text(header_label.to_uppercase()).font(type_::LABEL).color(c(t.text)))
        .child(
            row()
                .gap(4.0)
                .items_center()
                .child(
                    secondary_btn("stage-all-btn", s.i18n.t(s.locale, "changes.stageAllBtn"), t)
                        .on_press(|s: &mut ForgeAppState| s.stage_all()),
                )
                .child(
                    secondary_btn("unstage-all-btn", s.i18n.t(s.locale, "changes.unstageAllBtn"), t)
                        .on_press(|s: &mut ForgeAppState| s.unstage_all()),
                ),
        );

    // Filter tabs: All | Staged | Unstaged
    let filter_tabs = row()
        .key("changes-filter-tabs")
        .w_full()
        .px(8.0)
        .py(6.0)
        .gap(4.0)
        .items_center()
        .border_sides([0.0, 0.0, 1.0, 0.0], c(t.border_muted))
        .fill(c(t.surface))
        .child(
            el().key("select-all-files-cb")
                .px(5.0)
                .py(2.0)
                .radius(t.radius_sm)
                .fill(c(t.bg_input))
                .border(1.0, c(t.border))
                .on_press(|s: &mut ForgeAppState| {
                    let all_staged = !s.files.is_empty() && s.files.iter().all(|f| f.staged);
                    if all_staged {
                        s.unstage_all();
                    } else {
                        s.stage_all();
                    }
                })
                .child(
                    text(if !s.files.is_empty() && s.files.iter().all(|f| f.staged) {
                        "☑"
                    } else if staged_count > 0 {
                        "◫"
                    } else {
                        "☐"
                    })
                    .font(type_::BODY)
                    .color(c(t.text)),
                ),
        )
        .child(
            control_btn(
                "filter-all",
                s.i18n.t(s.locale, "changes.filterAll"),
                s.changes_filter == ChangesFilter::All,
                t,
            )
            .on_press(|s: &mut ForgeAppState| s.changes_filter = ChangesFilter::All),
        )
        .child(
            control_btn(
                "filter-staged",
                s.i18n.t(s.locale, "changes.filterStaged"),
                s.changes_filter == ChangesFilter::Staged,
                t,
            )
            .on_press(|s: &mut ForgeAppState| s.changes_filter = ChangesFilter::Staged),
        )
        .child(
            control_btn(
                "filter-unstaged",
                s.i18n.t(s.locale, "changes.filterUnstaged"),
                s.changes_filter == ChangesFilter::Unstaged,
                t,
            )
            .on_press(|s: &mut ForgeAppState| s.changes_filter = ChangesFilter::Unstaged),
        );

    let mut files_list = col().w_full().gap(2.0).padding(6.0);
    let mut visible_count = 0usize;
    for (idx, file) in s.files.iter().enumerate() {
        let show = match s.changes_filter {
            ChangesFilter::All => true,
            ChangesFilter::Staged => file.staged,
            ChangesFilter::Unstaged => !file.staged,
        };
        if !show {
            continue;
        }
        visible_count += 1;

        let path_for_select = file.path.clone();
        let path_for_stage = file.path.clone();
        let path_for_ctx = file.path.clone();
        let path_for_conflict = file.path.clone();
        let staged_flag = file.staged;
        let conflict_flag = file.is_conflict;

        let is_selected = s.selected_file.as_deref() == Some(file.path.as_str());
        let (dir_part, file_part) = split_dir_and_file(&file.path);

        let (badge_bg, badge_fg) = match file.status.as_str() {
            "A" | "?" => (t.diff_add_bg, t.added),
            "D" => (t.diff_del_bg, t.deleted),
            "U" | "C" => (t.danger_bg, t.deleted),
            _ => (t.warn_bg, t.modified),
        };

        let mut right_controls = row().gap(4.0).items_center();
        if file.is_conflict {
            right_controls = right_controls.child(
                secondary_btn(format!("resolve-btn-{idx}"), s.i18n.t(s.locale, "changes.resolveConflictBtn"), t)
                    .on_press(move |s: &mut ForgeAppState| {
                        s.open_conflict_editor(&path_for_conflict);
                    }),
            );
        }
        right_controls = right_controls.child(
            el().px(5.0)
                .py(1.0)
                .radius(t.radius_sm)
                .fill(c(badge_bg))
                .border(1.0, c(t.border_muted))
                .child(text(file.status.clone()).font(type_::LABEL).color(c(badge_fg))),
        );

        let file_row = row()
            .key(format!("file-row-{idx}"))
            .w_full()
            .px(8.0)
            .py(5.0)
            .gap(8.0)
            .items_center()
            .justify_between()
            .radius(t.radius_sm)
            .fill(if is_selected { c(t.bg_selected) } else { c(t.surface) })
            .border(1.0, if is_selected { c(t.border) } else { c(t.border_muted) })
            .on_press(move |s: &mut ForgeAppState| {
                s.select_file(&path_for_select);
            })
            .on_secondary_press(move |s: &mut ForgeAppState, p: PointerPress, _tx| {
                open_file_context_menu(s, &path_for_ctx, staged_flag, conflict_flag, p.x, p.y);
            })
            .child(
                row()
                    .gap(6.0)
                    .items_center()
                    .grow(1.0)
                    .child(
                        el().key(format!("stage-btn-{idx}"))
                            .px(4.0)
                            .py(1.0)
                            .radius(t.radius_sm)
                            .fill(if file.staged { c(t.accent) } else { c(t.bg_input) })
                            .border(1.0, c(t.border))
                            .on_press(move |s: &mut ForgeAppState| {
                                s.toggle_stage(&path_for_stage);
                            })
                            .child(
                                text(if file.staged { "✓" } else { " " })
                                    .font(type_::LABEL)
                                    .color(if file.staged { c(t.on_accent) } else { c(t.text) }),
                            ),
                    )
                    .child(
                        row()
                            .gap(0.0)
                            .items_center()
                            .child(text(dir_part.to_string()).font(type_::BODY).color(c(t.text_muted)))
                            .child(text(file_part.to_string()).font(type_::BODY).color(c(t.text))),
                    ),
            )
            .child(right_controls);

        files_list = files_list.child(file_row);
    }

    if visible_count == 0 {
        files_list = files_list.child(
            el().w_full().padding(18.0).center().child(
                text(if s.files.is_empty() {
                    s.i18n.t(s.locale, "changes.emptyClean")
                } else {
                    s.i18n.t(s.locale, "changes.filterEmpty")
                })
                .font(type_::BODY)
                .color(c(t.text_muted)),
            ),
        );
    }

    file_panel = file_panel
        .child(file_header)
        .child(filter_tabs)
        .child(
            col()
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .scroll(ScrollSpec::default())
                .child(files_list),
        );

    // Commit Box Panel (matching screenshot 4)
    let summary_len = s.commit_summary_edit.text.chars().count();
    let over_72 = summary_len > 72;

    let mut commit_box = with_shadow(
        col()
            .key("changes-commit-panel")
            .w_full()
            .padding(10.0)
            .gap(8.0)
            .fill(c(t.bg_panel))
            .border(t.panel_border_width, c(t.border)),
        t,
        t.shadow_sm_offset,
    )
        .child(
            row()
                .w_full()
                .justify_between()
                .items_center()
                .child(text(s.i18n.t(s.locale, "changes.commitMessageTitle")).font(type_::TITLE).color(c(t.text)))
                .child(text(format!("{staged_count}/{}", s.files.len())).font(type_::LABEL).color(c(t.text_muted))),
        )
        .child(
            text(s.i18n.t(s.locale, "changes.commitMessageHint"))
                .font(type_::LABEL)
                .color(c(t.text_muted)),
        )
        .child(
            row()
                .w_full()
                .flex_wrap()
                .gap(4.0)
                .child(
                    control_btn(
                        "commit-desc-toggle",
                        s.i18n.t(s.locale, "changes.descToggle"),
                        s.show_description,
                        t,
                    )
                    .on_press(|s: &mut ForgeAppState| s.show_description = !s.show_description),
                )
                .child(
                    control_btn(
                        "ai-commit-btn",
                        s.i18n.t(s.locale, "ai.generateCommitBtn"),
                        false,
                        t,
                    )
                    .on_press(|s: &mut ForgeAppState| {
                        let staged: Vec<String> = s.files.iter().filter(|f| f.staged).map(|f| f.path.clone()).collect();
                        if let Ok(res) = s.ai_manager.run_task("commit_message", "", Some(&s.repo_path), None) {
                            let (sum, desc) = forge_core::ai::parse_commit_suggestion(&res.content);
                            if let Some(su) = sum {
                                set_text_edit(&mut s.commit_summary_edit, &su);
                            }
                            if let Some(de) = desc {
                                s.show_description = true;
                                set_text_edit(&mut s.commit_body_edit, &de);
                            }
                            let msg = s.i18n.t_with(s.locale, "ai.generatedCommit", &[("model", &res.model)]);
                            s.set_status(msg, false);
                        } else if !staged.is_empty() {
                            set_text_edit(&mut s.commit_summary_edit, &format!("update {} staged file(s)", staged.len()));
                            s.active_modal = Some(ModalKind::AiAssistant);
                        } else {
                            s.active_modal = Some(ModalKind::AiAssistant);
                        }
                    }),
                )
                .child(
                    control_btn(
                        "commit-coauthor-toggle",
                        s.i18n.t(s.locale, "changes.coAuthorToggle"),
                        s.show_co_author,
                        t,
                    )
                    .on_press(|s: &mut ForgeAppState| s.show_co_author = !s.show_co_author),
                )
                .child(
                    control_btn(
                        "commit-format-toggle",
                        s.i18n.t(s.locale, "changes.formatToggle"),
                        s.show_conventional_form,
                        t,
                    )
                    .on_press(|s: &mut ForgeAppState| s.show_conventional_form = !s.show_conventional_form),
                )
                .child(dropdown_trigger(
                    "commit-emoji-dd",
                    DropdownId::EmojiPicker,
                    "✨",
                    s.open_dropdown == Some(DropdownId::EmojiPicker),
                    t,
                    |s| s.toggle_dropdown(DropdownId::EmojiPicker),
                )),
        );

    if s.show_conventional_form {
        commit_box = commit_box.child(
            row()
                .w_full()
                .gap(6.0)
                .items_center()
                .child(dropdown_trigger(
                    "conv-type-dd",
                    DropdownId::ConventionalType,
                    &s.conventional_type,
                    s.open_dropdown == Some(DropdownId::ConventionalType),
                    t,
                    |s| s.toggle_dropdown(DropdownId::ConventionalType),
                ))
                .child(
                    el().grow(1.0)
                        .padding(6.0)
                        .radius(t.radius_sm)
                        .fill(c(t.bg_input))
                        .border(t.control_border_width, c(t.border))
                        .child(
                            text_input(&s.conventional_scope_edit, rune::TextStyle::new(12.0, 400.0))
                                .key("conv-scope-input")
                                .single_line()
                                .placeholder(s.i18n.t(s.locale, "changes.conventionalScopePlaceholder"), c(t.text_muted))
                                .on_edit(|s: &mut ForgeAppState| &mut s.conventional_scope_edit),
                        ),
                )
                .child(
                    control_btn("conv-breaking-btn", "!", s.conventional_breaking, t)
                        .on_press(|s: &mut ForgeAppState| s.conventional_breaking = !s.conventional_breaking),
                ),
        );
    }

    // Summary label + 0/72 counter + input
    commit_box = commit_box
        .child(
            row()
                .w_full()
                .justify_between()
                .items_center()
                .child(text(s.i18n.t(s.locale, "changes.summaryFieldLabel")).font(type_::LABEL).color(c(t.text)))
                .child(
                    text(format!("{summary_len}/72"))
                        .font(type_::LABEL)
                        .color(if over_72 { c(t.warning) } else { c(t.text_muted) }),
                ),
        )
        .child(
            el().w_full()
                .padding(7.0)
                .radius(t.radius_sm)
                .fill(c(t.bg_input))
                .border(t.control_border_width, if over_72 { c(t.warning) } else { c(t.border) })
                .child(
                    text_input(&s.commit_summary_edit, rune::TextStyle::new(13.0, 400.0))
                        .key("commit-summary-input")
                        .single_line()
                        .placeholder(s.i18n.t(s.locale, "changes.summaryPlaceholder"), c(t.text_muted))
                        .on_edit(|s: &mut ForgeAppState| &mut s.commit_summary_edit)
                        .on_submit(|s: &mut ForgeAppState, _tx| s.commit_staged()),
                ),
        );

    if s.show_description {
        commit_box = commit_box
            .child(
                row()
                    .w_full()
                    .justify_between()
                    .items_center()
                    .child(text(s.i18n.t(s.locale, "changes.descLabel")).font(type_::LABEL).color(c(t.text)))
                    .child(text(s.i18n.t(s.locale, "changes.descOptionalHint")).font(type_::LABEL).color(c(t.text_muted))),
            )
            .child(
                el().w_full()
                    .min_h(56.0)
                    .padding(7.0)
                    .radius(t.radius_sm)
                    .fill(c(t.bg_input))
                    .border(t.control_border_width, c(t.border))
                    .child(
                        text_input(&s.commit_body_edit, rune::TextStyle::new(12.0, 400.0))
                            .key("commit-body-input")
                            .return_inserts_newline(true)
                            .placeholder(s.i18n.t(s.locale, "changes.descPlaceholder"), c(t.text_muted))
                            .on_edit(|s: &mut ForgeAppState| &mut s.commit_body_edit),
                    ),
            );
    }

    if s.show_co_author {
        commit_box = commit_box.child(
            row()
                .w_full()
                .gap(6.0)
                .child(
                    el().grow(1.0)
                        .padding(6.0)
                        .radius(t.radius_sm)
                        .fill(c(t.bg_input))
                        .border(t.control_border_width, c(t.border))
                        .child(
                            text_input(&s.co_author_name_edit, rune::TextStyle::new(12.0, 400.0))
                                .key("coauthor-name-input")
                                .single_line()
                                .placeholder(s.i18n.t(s.locale, "changes.coAuthorNamePlaceholder"), c(t.text_muted))
                                .on_edit(|s: &mut ForgeAppState| &mut s.co_author_name_edit),
                        ),
                )
                .child(
                    el().grow(1.0)
                        .padding(6.0)
                        .radius(t.radius_sm)
                        .fill(c(t.bg_input))
                        .border(t.control_border_width, c(t.border))
                        .child(
                            text_input(&s.co_author_email_edit, rune::TextStyle::new(12.0, 400.0))
                                .key("coauthor-email-input")
                                .single_line()
                                .placeholder(s.i18n.t(s.locale, "changes.coAuthorEmailPlaceholder"), c(t.text_muted))
                                .on_edit(|s: &mut ForgeAppState| &mut s.co_author_email_edit),
                        ),
                ),
        );
    }

    let commit_disabled = (staged_count == 0 && !s.amend_mode) || has_conflicts;
    let commit_btn_label = if has_conflicts {
        s.i18n.t(s.locale, "changes.resolveConflictsFirst").to_string()
    } else if staged_count == 1 {
        s.i18n.t_with(s.locale, "changes.commitBtnOne", &[("count", "1")])
    } else {
        s.i18n.t_with(s.locale, "changes.commitBtnMany", &[("count", &staged_count.to_string())])
    };

    commit_box = commit_box
        .child(
            row()
                .w_full()
                .justify_between()
                .items_center()
                .child(
                    el().key("amend-commit-btn")
                        .px(4.0)
                        .py(2.0)
                        .on_press(|s: &mut ForgeAppState| s.amend_mode = !s.amend_mode)
                        .child(
                            row()
                                .gap(6.0)
                                .items_center()
                                .child(text(if s.amend_mode { "☑" } else { "☐" }).font(type_::BODY).color(c(t.text)))
                                .child(text(s.i18n.t(s.locale, "changes.amendLabel")).font(type_::BODY).color(c(t.text))),
                        ),
                )
                .child(
                    secondary_btn("undo-last-commit-btn", "↶", t)
                        .on_press(|s: &mut ForgeAppState| {
                            s.confirm_title = s.i18n.t(s.locale, "app.status.undoCommitTitle").into();
                            s.confirm_message = s.i18n.t(s.locale, "app.status.undoCommitMsg").into();
                            s.confirm_action = ConfirmAction::UndoLastCommit;
                            s.active_modal = Some(ModalKind::Confirm);
                        }),
                ),
        )
        .child(
            primary_btn("commit-staged-btn", commit_btn_label, commit_disabled, t)
                .w_full()
                .center()
                .on_press(|s: &mut ForgeAppState| s.commit_staged()),
        );

    let mut left_col = col()
        .key("changes-left-column")
        .w(360.0)
        .h_full()
        .min_h(0.0)
        .gap(8.0);

    if s.workspace_commit_above_files {
        left_col = left_col.child(commit_box).child(file_panel);
    } else {
        left_col = left_col.child(file_panel).child(commit_box);
    }

    let right_panel = crate::views::diff::diff_view(s, t);

    let mut workspace = row().w_full().grow(1.0).min_h(0.0).gap(8.0);
    if s.panel_order_reversed {
        if s.show_diff_panel {
            workspace = workspace.child(right_panel);
        }
        if s.show_file_panel || s.show_commit_panel {
            workspace = workspace.child(left_col);
        }
    } else {
        if s.show_file_panel || s.show_commit_panel {
            workspace = workspace.child(left_col);
        }
        if s.show_diff_panel {
            workspace = workspace.child(right_panel);
        }
    }
    workspace
}
