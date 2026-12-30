use crate::components::context_menu::open_file_context_menu;
use crate::components::dropdown::dropdown_trigger;
use crate::components::icons::{icon, Icon};
use crate::components::{
    badge_pill, checkbox_row, control_btn, control_btn_icon_disabled, danger_btn, file_status_badge,
    forge_multiline_input, forge_text_input, icon_btn, input_box, multiline_input_box_keyed,
    primary_btn, secondary_btn, with_shadow,
};
use crate::state::{
    c, ChangesFilter, ConfirmAction, DropdownId, ForgeAppState, ModalKind,
};
use crate::utils::split_dir_and_file;
use forge_theme::ForgeTokens;
use rune::tok::type_;
use rune::{col, el, row, text, Cursor, Drag, El, Phase, PointerPress, ScrollSpec, Tx};

pub fn changes_view(s: &ForgeAppState, win_size: (f32, f32), t: ForgeTokens) -> El {
    let staged_count = s.files.iter().filter(|f| f.staged).count();
    let has_conflicts = s.files.iter().any(|f| f.is_conflict)
        || s.repo_status.as_ref().is_some_and(|st| st.has_conflicts);

    let mut file_panel = col()
        .key("changes-files-panel")
        .w_full()
        .grow(if s.show_commit_panel {
            s.workspace_vertical_pct.clamp(0.25, 0.80)
        } else {
            1.0
        })
        .min_h(120.0)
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
                    .child(
                        secondary_btn("banner-bisect-open", s.i18n.t(s.locale, "changes.openBisectWizard"), t)
                            .on_press(|s: &mut ForgeAppState| s.active_modal = Some(ModalKind::BisectWizard)),
                    )
                    .child(
                        danger_btn("banner-bisect-abort", s.i18n.t(s.locale, "changes.abortBisect"), t)
                            .on_press(|s: &mut ForgeAppState| {
                                let _ = forge_core::git::bisect_reset(&s.repo_path);
                                s.refresh_repo();
                            }),
                    );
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
                                        let msg = s.i18n.t(s.locale, "statusMsg.abortedOperation").to_string();
                                        s.set_status(msg, false);
                                    }
                                    Err(e) => s.set_status(e, true),
                                }
                            }),
                    );
            }

            file_panel = file_panel.child(
                row()
                    .w_full()
                    .min_w(0.0)
                    .gap(8.0)
                    .padding(8.0)
                    .justify_between()
                    .items_center()
                    .fill(c(t.warn_bg))
                    .border_sides([0.0, 0.0, 1.0, 0.0], c(t.warn_border))
                    .child(
                        text(s.i18n.t(s.locale, label_key))
                            .font(type_::BODY)
                            .color(c(t.warning))
                            .grow(1.0)
                            .min_w(0.0)
                            .wrap(),
                    )
                    .child(banner_btns),
            );
        }
    }

    // File panel header
    let header_label = if staged_count > 0 {
        s.i18n.t_with(
            s.locale,
            "changes.headerTitleStaged",
            &[
                ("total", &s.files.len().to_string()),
                ("staged", &staged_count.to_string()),
            ],
        )
    } else {
        s.i18n.t_with(
            s.locale,
            "changes.headerTitle",
            &[("total", &s.files.len().to_string())],
        )
    };
    let file_header = row()
        .w_full()
        .min_w(0.0)
        .flex_wrap()
        .px(10.0)
        .py(7.0)
        .gap(6.0)
        .justify_between()
        .items_center()
        .border_sides([0.0, 0.0, t.panel_border_width, 0.0], c(t.border))
        .fill(c(t.bg_sidebar))
        .child(text(header_label.to_uppercase()).font(type_::LABEL).color(c(t.text)))
        .child(
            row()
                .flex_wrap()
                .gap(4.0)
                .items_center()
                .child(
                    secondary_btn("stage-all-btn", s.i18n.t(s.locale, "changes.stageAllBtn"), t)
                        .on_press(|s: &mut ForgeAppState| s.stage_all()),
                )
                .child(
                    secondary_btn("unstage-all-btn", s.i18n.t(s.locale, "changes.unstageAllBtn"), t)
                        .on_press(|s: &mut ForgeAppState| s.unstage_all()),
                )
                .child(
                    icon_btn(
                        "swap-panels-btn",
                        Icon::Swap,
                        s.i18n.t(s.locale, "uiText.swapPanelPosition"),
                        s.panel_order_reversed,
                        false,
                        t,
                    )
                    .on_press(|s: &mut ForgeAppState| {
                        s.panel_order_reversed = !s.panel_order_reversed;
                        s.persist_prefs();
                    }),
                ),
        );

    // Filter tabs: select-all checkbox + All | Staged | Unstaged + Discard Selected
    let all_staged = !s.files.is_empty() && s.files.iter().all(|f| f.staged);
    let mut filter_tabs = row()
        .key("changes-filter-tabs")
        .w_full()
        .min_w(0.0)
        .flex_wrap()
        .px(8.0)
        .py(6.0)
        .gap(4.0)
        .items_center()
        .border_sides([0.0, 0.0, 1.0, 0.0], c(t.border_muted))
        .fill(c(t.surface))
        .child(
            el().key("select-all-files-cb")
                .size(20.0, 20.0)
                .center()
                .radius(t.radius_sm)
                .fill(if all_staged { c(t.accent) } else { c(t.bg_input) })
                .hover_fill(c(t.bg_hover))
                .border(t.control_border_width, c(t.border))
                .cursor(Cursor::Pointer)
                .on_press(|s: &mut ForgeAppState| {
                    let all = !s.files.is_empty() && s.files.iter().all(|f| f.staged);
                    if all {
                        s.unstage_all();
                    } else {
                        s.stage_all();
                    }
                })
                .child(if all_staged {
                    icon(Icon::Check, 12.0, t.on_accent)
                } else if staged_count > 0 {
                    icon(Icon::Minus, 12.0, t.text)
                } else {
                    el().size(12.0, 12.0)
                }),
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

    if staged_count > 0 {
        filter_tabs = filter_tabs.child(
            danger_btn(
                "discard-selected-btn",
                format!("{} ({staged_count})", s.i18n.t(s.locale, "changes.discardSelected")),
                t,
            )
            .on_press(|s: &mut ForgeAppState| {
                let staged_paths: Vec<String> = s
                    .files
                    .iter()
                    .filter(|f| f.staged)
                    .map(|f| f.path.clone())
                    .collect();
                if s.prefs.confirm_discard {
                    s.selected_files_checked = staged_paths.iter().cloned().collect();
                    s.confirm_title = s.i18n.t(s.locale, "app.status.discardFileTitle").into();
                    let count_s = staged_paths.len().to_string();
                    s.confirm_message = s.i18n.t_with(
                        s.locale,
                        "uiText.confirmDiscardStaged",
                        &[("count", &count_s)],
                    );
                    s.confirm_action = ConfirmAction::DiscardSelected;
                    s.active_modal = Some(ModalKind::Confirm);
                } else {
                    let mut count = 0usize;
                    let mut last_err = None;
                    for p in staged_paths {
                        match forge_core::git::discard_changes(&s.repo_path, &p) {
                            Ok(_) => count += 1,
                            Err(e) => last_err = Some(e),
                        }
                    }
                    s.refresh_repo();
                    if let Some(e) = last_err {
                        s.set_status(e, true);
                    } else {
                        let count_s = count.to_string();
                        let msg = s.i18n.t_with(s.locale, "statusMsg.discardedSelected", &[("count", &count_s)]);
                        s.set_status(msg, false);
                    }
                }
            }),
        );
    }

    let file_search_bar = row()
        .w_full()
        .min_w(0.0)
        .px(8.0)
        .py(5.0)
        .gap(6.0)
        .items_center()
        .border_sides([0.0, 0.0, 1.0, 0.0], c(t.border_muted))
        .fill(c(t.surface))
        .child(
            input_box(
                row()
                    .w_full()
                    .min_w(0.0)
                    .items_center()
                    .pl(8.0)
                    .gap(4.0)
                    .child(icon(Icon::Search, 12.0, t.text_muted))
                    .child(
                        forge_text_input(
                            &s.changes_file_search_edit,
                            "changes-file-search-input",
                            s.i18n.t(s.locale, "changes.fileSearchPlaceholder"),
                            12.0,
                            t,
                        )
                        .on_edit(|s: &mut ForgeAppState| &mut s.changes_file_search_edit)
                        .grow(1.0),
                    ),
                false,
                t,
            )
            .grow(1.0),
        );

    let file_query = s.changes_file_search_edit.text.trim().to_ascii_lowercase();
    let memo_key = (
        s.files_revision,
        s.files.len(),
        s.changes_filter as u8,
        file_query.clone(),
        s.selected_file.clone(),
        s.selected_files_checked.len(),
        s.skin as u8,
        s.theme_mode as u8,
        s.locale as u8,
    );
    let files_list = rune::memo("changes-files-list", memo_key, || {
        let mut files_list = col().w_full().min_w(0.0).gap(2.0).padding(6.0);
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
            if !file_query.is_empty() && !file.path.to_ascii_lowercase().contains(&file_query) {
                continue;
            }
            visible_count += 1;

            let path_for_select = file.path.clone();
            let path_for_stage = file.path.clone();
            let path_for_discard = file.path.clone();
            let path_for_ctx = file.path.clone();
            let path_for_conflict = file.path.clone();
            let staged_flag = file.staged;
            let conflict_flag = file.is_conflict;

            let is_selected = s.selected_file.as_deref() == Some(file.path.as_str());
            let (dir_part, file_part) = split_dir_and_file(&file.path);

            let mut right_controls = row().gap(4.0).items_center().shrink_by(0.0);
            if file.is_conflict {
                right_controls = right_controls.child(
                    secondary_btn(
                        format!("resolve-btn-{idx}"),
                        s.i18n.t(s.locale, "changes.resolveConflictBtn"),
                        t,
                    )
                    .on_press(move |s: &mut ForgeAppState| {
                        s.open_conflict_editor(&path_for_conflict);
                    }),
                );
            }
            right_controls = right_controls
                .child(
                    el().key(format!("discard-file-btn-{idx}"))
                        .size(20.0, 20.0)
                        .center()
                        .radius(t.radius_sm)
                        .hover_fill(c(t.danger_bg))
                        .cursor(Cursor::Pointer)
                        .on_press(move |s: &mut ForgeAppState| {
                            if s.prefs.confirm_discard {
                                s.confirm_title = s.i18n.t(s.locale, "app.status.discardFileTitle").into();
                                s.confirm_message = s.i18n.t_with(
                                    s.locale,
                                    "app.status.discardFileMsg",
                                    &[("path", &path_for_discard)],
                                );
                                s.confirm_target = path_for_discard.clone();
                                s.confirm_action = ConfirmAction::DiscardFile;
                                s.active_modal = Some(ModalKind::Confirm);
                            } else {
                                match forge_core::git::discard_changes(&s.repo_path, &path_for_discard) {
                                    Ok(_) => {
                                        s.refresh_repo();
                                        let msg = s.i18n.t_with(s.locale, "statusMsg.discardedFile", &[("path", &path_for_discard)]);
                                        s.set_status(msg, false);
                                    }
                                    Err(e) => s.set_status(e, true),
                                }
                            }
                        })
                        .child(icon(Icon::Undo, 11.0, t.text_muted)),
                )
                .child(
                    el().key(format!("file-status-badge-{idx}"))
                        .child(file_status_badge(&file.status, file.is_conflict, t)),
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
                .hover_fill(if is_selected { c(t.bg_selected) } else { c(t.bg_hover) })
                .border(1.0, if is_selected { c(t.accent) } else { c(t.border_muted) })
                .cursor(Cursor::Pointer)
                .on_press(move |s: &mut ForgeAppState| {
                    s.select_file(&path_for_select);
                })
                .on_secondary_press(move |s: &mut ForgeAppState, p: PointerPress, _tx| {
                    open_file_context_menu(s, &path_for_ctx, staged_flag, conflict_flag, p.x, p.y);
                })
                .child(
                    row()
                        .min_w(0.0)
                        .gap(8.0)
                        .items_center()
                        .grow(1.0)
                        .child(
                            el().key(format!("stage-btn-{idx}"))
                                .size(16.0, 16.0)
                                .center()
                                .radius(t.radius_sm)
                                .fill(if file.staged { c(t.accent) } else { c(t.bg_input) })
                                .border(1.0, c(t.border))
                                .cursor(Cursor::Pointer)
                                .on_press(move |s: &mut ForgeAppState| {
                                    s.toggle_stage(&path_for_stage);
                                })
                                .child(if file.staged {
                                    icon(Icon::Check, 11.0, t.on_accent)
                                } else {
                                    el().size(11.0, 11.0)
                                }),
                        )
                        .child(
                            row()
                                .min_w(0.0)
                                .shrink()
                                .clip_soft(0.0)
                                .gap(0.0)
                                .items_center()
                                .child(text(dir_part.to_string()).font(type_::BODY).color(c(t.text_muted)).min_w(0.0).shrink().truncate())
                                .child(text(file_part.to_string()).font(type_::BODY).color(c(t.text)).min_w(0.0).shrink().truncate()),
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
        files_list
    });

    file_panel = file_panel
        .child(file_header)
        .child(filter_tabs)
        .child(file_search_bar)
        .child(
            col()
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .scroll(ScrollSpec::default())
                .child(files_list),
        );

    // Commit Box Panel
    let conv_prefix = if s.show_conventional_form && !s.conventional_type.is_empty() {
        let scope = s.conventional_scope_edit.text.trim();
        let bang = if s.conventional_breaking { "!" } else { "" };
        if scope.is_empty() {
            format!("{}{bang}: ", s.conventional_type)
        } else {
            format!("{}({scope}){bang}: ", s.conventional_type)
        }
    } else {
        String::new()
    };
    let summary_len = conv_prefix.chars().count() + s.commit_summary_edit.text.chars().count();
    let over_72 = summary_len > 72;

    let mut title_meta = row().gap(6.0).items_center().min_w(0.0).shrink();
    if let Some(hooks) = &s.repo_hooks {
        if !hooks.hook_names.is_empty() {
            title_meta = title_meta.child(
                el().max_w(180.0).min_w(0.0).shrink().child(badge_pill(
                    s.i18n.t_with(
                        s.locale,
                        "changes.hooksActive",
                        &[("hooks", &hooks.hook_names.join(", "))],
                    ),
                    t.accent_soft,
                    t.text_accent,
                    t.accent,
                    t,
                )),
            );
        } else if hooks.has_pre_commit || hooks.has_commit_msg || hooks.has_husky {
            title_meta = title_meta.child(badge_pill(
                if hooks.has_husky { "husky" } else { "hooks" },
                t.accent_soft,
                t.text_accent,
                t.accent,
                t,
            ));
        }
    }
    title_meta = title_meta.child(
        text(format!("{staged_count}/{}", s.files.len()))
            .font(type_::LABEL)
            .color(c(t.text_muted))
            .nowrap(),
    );

    let mut commit_box = with_shadow(
        col()
            .key("changes-commit-panel")
            .w_full()
            .grow(if s.show_file_panel {
                (1.0 - s.workspace_vertical_pct).clamp(0.20, 0.75)
            } else {
                1.0
            })
            .min_h(190.0)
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
                .min_w(0.0)
                .gap(8.0)
                .justify_between()
                .items_center()
                .child(
                    col()
                        .grow(1.0)
                        .min_w(0.0)
                        .shrink()
                        .gap(1.0)
                        .child(text(s.i18n.t(s.locale, "changes.commitMessageTitle")).font(type_::TITLE).color(c(t.text)))
                        .child(
                            text(s.i18n.t(s.locale, "changes.commitMessageHint"))
                                .font(type_::LABEL)
                                .color(c(t.text_muted))
                                .w_full()
                                .min_w(0.0)
                                .wrap(),
                        ),
                )
                .child(title_meta),
        )
        .child(
            row()
                .w_full()
                .flex_wrap()
                .gap(4.0)
                .items_center()
                .child(
                    control_btn(
                        "commit-desc-toggle",
                        s.i18n.t(s.locale, "changes.descToggle"),
                        s.show_description,
                        t,
                    )
                    .on_press(|s: &mut ForgeAppState| s.show_description = !s.show_description),
                )
                .child({
                    let ai_configured = s
                        .ai_config
                        .as_ref()
                        .is_some_and(|c| !c.endpoint.trim().is_empty() && !c.model.trim().is_empty());
                    let ai_disabled = !ai_configured || s.ai_loading;
                    let ai_tip = if !ai_configured {
                        s.i18n.t(s.locale, "ai.configureHint")
                    } else {
                        s.i18n.t(s.locale, "ai.generateCommitTitle")
                    };
                    let mut btn = control_btn_icon_disabled(
                        "ai-commit-btn",
                        Icon::Sparkles,
                        if s.ai_loading {
                            s.i18n.t(s.locale, "uiText.aiGeneratingShort")
                        } else {
                            s.i18n.t(s.locale, "ai.generateCommitBtn")
                        },
                        s.ai_loading,
                        ai_disabled,
                        t,
                    )
                    .help(ai_tip);
                    if !ai_disabled {
                        btn = btn.on_press(|s: &mut ForgeAppState| {
                            let waker = s.ui_waker.clone();
                            s.start_ai_task_async("commit_message", "", true, waker);
                        });
                    }
                    btn
                })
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
                ),
        );

    let mut commit_fields = col()
        .w_full()
        .min_w(0.0)
        .grow(1.0)
        .min_h(0.0)
        .gap(8.0)
        .pr(2.0)
        .scroll(ScrollSpec::default());

    if s.show_conventional_form {
        commit_fields = commit_fields
            .child(
                row()
                    .w_full()
                    .gap(6.0)
                    .items_center()
                    .child(dropdown_trigger(
                        "conv-type-dd",
                        DropdownId::ConventionalType,
                        if s.conventional_type.is_empty() {
                            s.i18n.t(s.locale, "changes.conventionalTypeNone")
                        } else {
                            &s.conventional_type
                        },
                        s.open_dropdown == Some(DropdownId::ConventionalType),
                        t,
                        |s| s.toggle_dropdown(DropdownId::ConventionalType),
                    ))
                    .child(
                        input_box(
                            forge_text_input(
                                &s.conventional_scope_edit,
                                "conv-scope-input",
                                s.i18n.t(s.locale, "changes.conventionalScopePlaceholder"),
                                12.0,
                                t,
                            )
                            .on_edit(|s: &mut ForgeAppState| &mut s.conventional_scope_edit),
                            false,
                            t,
                        )
                        .grow(1.0),
                    )
                    .child(
                        control_btn("conv-breaking-btn", "!", s.conventional_breaking, t)
                            .on_press(|s: &mut ForgeAppState| s.conventional_breaking = !s.conventional_breaking),
                    ),
            );
        if !conv_prefix.is_empty() {
            let preview_text = format!(
                "{}: {}{}",
                s.i18n.t(s.locale, "changes.conventionalLivePreview"),
                conv_prefix,
                if s.commit_summary_edit.text.trim().is_empty() {
                    s.i18n.t(s.locale, "changes.summaryPlaceholder")
                } else {
                    s.commit_summary_edit.text.trim()
                }
            );
            commit_fields = commit_fields.child(
                el().key("conv-live-preview")
                    .w_full()
                    .px(8.0)
                    .py(4.0)
                    .radius(t.radius_sm)
                    .fill(c(t.bg_subtle))
                    .border(1.0, c(t.border_muted))
                    .child(text(preview_text).font(type_::LABEL).color(c(t.text_muted)).truncate()),
            );
        }
    }

    commit_fields = commit_fields
        .child(
            row()
                .w_full()
                .min_w(0.0)
                .gap(8.0)
                .justify_between()
                .items_center()
                .child(
                    text(s.i18n.t(s.locale, "changes.summaryFieldLabel"))
                        .font(type_::LABEL)
                        .color(c(t.text))
                        .min_w(0.0)
                        .shrink()
                        .truncate(),
                )
                .child(
                    text(format!("{summary_len}/72"))
                        .font(type_::LABEL)
                        .color(if over_72 { c(t.warning) } else { c(t.text_muted) })
                        .nowrap(),
                ),
        )
        .child(
            input_box(
                forge_text_input(
                    &s.commit_summary_edit,
                    "commit-summary-input",
                    s.i18n.t(s.locale, "changes.summaryPlaceholder"),
                    13.0,
                    t,
                )
                .on_edit(|s: &mut ForgeAppState| &mut s.commit_summary_edit),
                over_72,
                t,
            )
            .on_key_up(|s: &mut ForgeAppState, _e, _tx| {
                let txt = s.commit_summary_edit.text.clone();
                s.update_commit_autocomplete(&txt, "summary");
                false
            })
            .on_drawn_layout(|s: &mut ForgeAppState, r| {
                s.set_dropdown_anchor(DropdownId::CommitAutocomplete, r);
            }),
        );

    let trimmed_sum = s.commit_summary_edit.text.trim();
    let ends_period = trimmed_sum.ends_with('.');
    let starts_lower = trimmed_sum
        .chars()
        .next()
        .is_some_and(|ch| ch.is_ascii_lowercase())
        && !s.show_conventional_form
        && !trimmed_sum.contains(':');
    if over_72 || ends_period || starts_lower {
        let mut hints = Vec::new();
        if over_72 {
            hints.push(s.i18n.t(s.locale, "changes.validationOver72"));
        }
        if ends_period {
            hints.push(s.i18n.t(s.locale, "changes.validationNoPeriod"));
        }
        if starts_lower {
            hints.push(s.i18n.t(s.locale, "changes.validationLowercase"));
        }
        commit_fields = commit_fields.child(
            text(hints.join(" · "))
                .font(type_::LABEL)
                .color(c(t.warning))
                .w_full()
                .min_w(0.0)
                .wrap(),
        );
    }

    if s.show_description {
        commit_fields = commit_fields
            .child(
                row()
                    .w_full()
                    .min_w(0.0)
                    .gap(8.0)
                    .justify_between()
                    .items_center()
                    .child(
                        text(s.i18n.t(s.locale, "changes.descLabel"))
                            .font(type_::LABEL)
                            .color(c(t.text))
                            .min_w(0.0)
                            .shrink()
                            .truncate(),
                    )
                    .child(
                        text(s.i18n.t(s.locale, "changes.descOptionalHint"))
                            .font(type_::LABEL)
                            .color(c(t.text_muted))
                            .nowrap(),
                    ),
            )
            .child(
                multiline_input_box_keyed(
                    "commit-body-scroll",
                    forge_multiline_input(
                        &s.commit_body_edit,
                        "commit-body-input",
                        s.i18n.t(s.locale, "changes.descPlaceholder"),
                        12.0,
                        70.0,
                        t,
                    )
                    .on_edit(|s: &mut ForgeAppState| &mut s.commit_body_edit),
                    74.0,
                    140.0,
                    false,
                    t,
                )
                .on_key_up(|s: &mut ForgeAppState, _e, _tx| {
                    let txt = s.commit_body_edit.text.clone();
                    s.update_commit_autocomplete(&txt, "description");
                    false
                }),
            );
    }

    if s.show_co_author {
        commit_fields = commit_fields.child(
            row()
                .w_full()
                .gap(6.0)
                .child(
                    input_box(
                        forge_text_input(
                            &s.co_author_name_edit,
                            "coauthor-name-input",
                            s.i18n.t(s.locale, "changes.coAuthorNamePlaceholder"),
                            12.0,
                            t,
                        )
                        .on_edit(|s: &mut ForgeAppState| &mut s.co_author_name_edit),
                        false,
                        t,
                    )
                    .grow(1.0),
                )
                .child(
                    input_box(
                        forge_text_input(
                            &s.co_author_email_edit,
                            "coauthor-email-input",
                            s.i18n.t(s.locale, "changes.coAuthorEmailPlaceholder"),
                            12.0,
                            t,
                        )
                        .on_edit(|s: &mut ForgeAppState| &mut s.co_author_email_edit),
                        false,
                        t,
                    )
                    .grow(1.0),
                ),
        );
    }

    let commit_disabled = (staged_count == 0 && !s.amend_mode)
        || has_conflicts
        || (s.commit_summary_edit.text.trim().is_empty() && !s.amend_mode);
    let commit_btn_label = if has_conflicts {
        s.i18n.t(s.locale, "changes.resolveConflictsFirst").to_string()
    } else if s.amend_mode {
        s.i18n.t(s.locale, "changes.amendLastCommit").to_string()
    } else if staged_count == 1 {
        s.i18n.t_with(s.locale, "changes.commitBtnOne", &[("count", "1")])
    } else {
        s.i18n.t_with(s.locale, "changes.commitBtnMany", &[("count", &staged_count.to_string())])
    };

    commit_box = commit_box
        .child(commit_fields)
        .child(
            row()
                .w_full()
                .justify_between()
                .items_center()
                .child(checkbox_row(
                    "amend-commit-btn",
                    s.i18n.t(s.locale, "changes.amendLabel"),
                    s.amend_mode,
                    t,
                    |s| s.toggle_amend_mode(),
                ))
                .child(
                    icon_btn("undo-last-commit-btn", Icon::Undo, "Undo last commit", false, false, t)
                        .on_press(|s: &mut ForgeAppState| {
                            s.confirm_title = s.i18n.t(s.locale, "app.status.undoCommitTitle").into();
                            s.confirm_message = s.i18n.t(s.locale, "app.status.undoCommitMsg").into();
                            s.confirm_action = ConfirmAction::UndoLastCommit;
                            s.active_modal = Some(ModalKind::Confirm);
                        }),
                ),
        )
        .child({
            let bg = if commit_disabled { c(t.bg_subtle) } else { c(t.accent) };
            let fg = if commit_disabled { c(t.text_muted) } else { c(t.on_accent) };
            let border_col = if commit_disabled { c(t.border_muted) } else { c(t.border) };
            let hint_text = format!("{}+↵", crate::platform::primary_modifier_label());
            let mut inner = row()
                .gap(8.0)
                .items_center()
                .child(text(commit_btn_label).font(type_::BODY).color(fg));
            if !has_conflicts {
                inner = inner.child(
                    el().px(5.0)
                        .py(1.0)
                        .radius(t.radius_sm)
                        .fill(if commit_disabled {
                            c(t.surface)
                        } else {
                            c(t.surface_elevated)
                        })
                        .border(1.0, border_col)
                        .child(text(hint_text).font(type_::LABEL).color(c(t.text_muted))),
                );
            }
            let mut btn = el()
                .key("commit-staged-btn")
                .w_full()
                .px(12.0)
                .py(6.0)
                .center()
                .radius(t.radius_sm)
                .fill(bg)
                .border(t.control_border_width, border_col)
                .focusable(!commit_disabled);
            if commit_disabled {
                btn = btn.disabled(true).opacity(0.5).cursor(Cursor::NotAllowed);
            } else {
                btn = with_shadow(btn, t, t.shadow_sm_offset)
                    .hover_fill(c(t.accent_hover))
                    .cursor(Cursor::Pointer)
                    .on_press(|s: &mut ForgeAppState| s.commit_staged());
            }
            btn.child(inner)
        });

    let group_visible = s.show_file_panel || s.show_commit_panel;
    if !group_visible && !s.show_diff_panel {
        return el()
            .key("workspace-all-empty")
            .w_full()
            .grow(1.0)
            .center()
            .child(
                text(s.i18n.t(s.locale, "workspaceSettings.empty"))
                    .font(type_::TITLE)
                    .color(c(t.text_muted))
                    .w_full()
                    .min_w(0.0)
                    .wrap(),
            );
    }

    let stack_vertical = win_size.0 < 720.0;
    let max_left_w = (win_size.0 - 320.0).max(260.0);
    let left_w = ((win_size.0 - 24.0) * s.workspace_divider_pct).clamp(240.0, max_left_w);
    let mut left_col = col()
        .key("changes-left-column")
        .min_w(0.0)
        .min_h(0.0)
        .gap(0.0);
    if stack_vertical {
        left_col = left_col
            .w_full()
            .grow(0.48)
            .min_h(180.0);
    } else if s.show_diff_panel {
        left_col = left_col.h_full().w(left_w);
    } else {
        left_col = left_col.h_full().grow(1.0);
    }

    let v_resizer = el()
        .key("workspace-vertical-divider")
        .w_full()
        .h(8.0)
        .center()
        .hover_fill(c(t.accent_soft))
        .cursor(Cursor::ResizeRow)
        .on_drag(|s: &mut ForgeAppState, drag: &mut Drag, _tx: &mut Tx| {
            match drag.phase {
                Phase::Down => {
                    drag.data = s.workspace_vertical_pct;
                }
                Phase::Move => {
                    let total_h = (s.window_size[1] - 100.0).max(240.0);
                    let delta = drag.dy / total_h;
                    let signed = if s.workspace_commit_above_files { -delta } else { delta };
                    s.workspace_vertical_pct = (drag.data + signed).clamp(0.25, 0.80);
                }
                Phase::Up => {
                    if !drag.cancelled() {
                        s.persist_prefs();
                    } else {
                        s.workspace_vertical_pct = drag.data;
                    }
                }
            }
        })
        .child(el().w(36.0).h(2.0).radius(t.radius_pill).fill(c(t.border_muted)));

    match (s.show_file_panel, s.show_commit_panel) {
        (true, true) => {
            if s.workspace_commit_above_files {
                left_col = left_col.child(commit_box).child(v_resizer).child(file_panel);
            } else {
                left_col = left_col.child(file_panel).child(v_resizer).child(commit_box);
            }
        }
        (true, false) => left_col = left_col.child(file_panel),
        (false, true) => left_col = left_col.child(commit_box),
        (false, false) => {}
    }

    let h_resizer = el()
        .key("workspace-region-divider")
        .w(8.0)
        .h_full()
        .center()
        .hover_fill(c(t.accent_soft))
        .cursor(Cursor::ResizeColumn)
        .on_drag(|s: &mut ForgeAppState, drag: &mut Drag, _tx: &mut Tx| {
            match drag.phase {
                Phase::Down => {
                    drag.data = s.workspace_divider_pct;
                }
                Phase::Move => {
                    let total_w = (s.window_size[0] - 24.0).max(400.0);
                    let delta = drag.dx / total_w;
                    let signed = if s.panel_order_reversed { -delta } else { delta };
                    s.workspace_divider_pct = (drag.data + signed).clamp(0.20, 0.68);
                }
                Phase::Up => {
                    if !drag.cancelled() {
                        s.persist_prefs();
                    } else {
                        s.workspace_divider_pct = drag.data;
                    }
                }
            }
        })
        .child(el().w(2.0).h(44.0).radius(t.radius_pill).fill(c(t.border_muted)));

    let right_panel = crate::views::diff::diff_view(s, t);

    if stack_vertical {
        let mut stacked = col().w_full().grow(1.0).min_h(0.0).gap(6.0);
        if s.panel_order_reversed {
            if s.show_diff_panel {
                stacked = stacked.child(right_panel.grow(0.52).min_h(180.0));
            }
            if group_visible {
                stacked = stacked.child(left_col);
            }
        } else {
            if group_visible {
                stacked = stacked.child(left_col);
            }
            if s.show_diff_panel {
                stacked = stacked.child(right_panel.grow(0.52).min_h(180.0));
            }
        }
        return stacked;
    }

    let mut workspace = row().w_full().grow(1.0).min_h(0.0).gap(0.0);
    if s.panel_order_reversed {
        if s.show_diff_panel {
            workspace = workspace.child(right_panel);
        }
        if group_visible && s.show_diff_panel {
            workspace = workspace.child(h_resizer);
        }
        if group_visible {
            workspace = workspace.child(left_col);
        }
    } else {
        if group_visible {
            workspace = workspace.child(left_col);
        }
        if group_visible && s.show_diff_panel {
            workspace = workspace.child(h_resizer);
        }
        if s.show_diff_panel {
            workspace = workspace.child(right_panel);
        }
    }
    workspace
}
