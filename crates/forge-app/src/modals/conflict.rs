use crate::components::dropdown::dropdown_trigger;
use crate::components::modal::modal_frame;
use crate::components::{badge_pill, control_btn, danger_btn, primary_btn, secondary_btn};
use crate::state::{c, parse_unified_diff, CompareTab, DiffLineKind, DropdownId, ForgeAppState};
use forge_theme::ForgeTokens;
use rune::tok::type_;
use rune::{col, el, row, text, text_input, El, ScrollSpec};

pub fn conflict_editor_modal(s: &ForgeAppState, t: ForgeTokens) -> El {
    let conflicted_files: Vec<String> = s
        .files
        .iter()
        .filter(|f| f.is_conflict)
        .map(|f| f.path.clone())
        .collect();

    let mut left_list = col().w(220.0).gap(4.0).min_h(0.0).scroll(ScrollSpec::default());
    if conflicted_files.is_empty() {
        left_list = left_list.child(
            text(s.i18n.t(s.locale, "conflict.markersClean"))
                .font(type_::BODY)
                .color(c(t.added)),
        );
    } else {
        for (i, cf) in conflicted_files.iter().enumerate() {
            let cf_owned = cf.clone();
            let active = s.conflict_file_path == cf_owned;
            left_list = left_list.child(
                el().key(format!("conflict-file-{i}"))
                    .w_full()
                    .padding(6.0)
                    .fill(if active { c(t.bg_selected) } else { c(t.surface_elevated) })
                    .border(1.0, if active { c(t.accent) } else { c(t.border_muted) })
                    .on_press(move |s: &mut ForgeAppState| s.open_conflict_editor(&cf_owned))
                    .child(text(cf.clone()).font(type_::BODY).color(c(t.text))),
            );
        }
    }

    let mut right_blocks = col().grow(1.0).gap(8.0).min_h(0.0).scroll(ScrollSpec::default());
    if let Some(data) = &s.conflict_data {
        for (idx, blk) in data.blocks.iter().enumerate() {
            let choice = s.conflict_choices.get(&idx).map(|s| s.as_str()).unwrap_or("ours");
            right_blocks = right_blocks.child(
                col()
                    .key(format!("conflict-block-{idx}"))
                    .w_full()
                    .padding(8.0)
                    .gap(6.0)
                    .fill(c(t.surface_elevated))
                    .border(1.0, c(t.border))
                    .child(
                        row()
                            .w_full()
                            .justify_between()
                            .items_center()
                            .child(text(format!("Conflict Block #{} ({})", idx + 1, blk.ours_label)).font(type_::LABEL).color(c(t.text_accent)))
                            .child(
                                row()
                                    .gap(4.0)
                                    .child(
                                        control_btn(format!("blk-ours-{idx}"), s.i18n.t(s.locale, "conflict.acceptOurs"), choice == "ours", t)
                                            .on_press(move |s: &mut ForgeAppState| {
                                                s.conflict_choices.insert(idx, "ours".into());
                                            }),
                                    )
                                    .child(
                                        control_btn(format!("blk-theirs-{idx}"), s.i18n.t(s.locale, "conflict.acceptTheirs"), choice == "theirs", t)
                                            .on_press(move |s: &mut ForgeAppState| {
                                                s.conflict_choices.insert(idx, "theirs".into());
                                            }),
                                    )
                                    .child(
                                        control_btn(format!("blk-both-{idx}"), s.i18n.t(s.locale, "conflict.acceptBoth"), choice == "both", t)
                                            .on_press(move |s: &mut ForgeAppState| {
                                                s.conflict_choices.insert(idx, "both".into());
                                            }),
                                    ),
                            ),
                    )
                    .child(
                        row()
                            .w_full()
                            .gap(6.0)
                            .child(
                                col()
                                    .grow(1.0)
                                    .padding(6.0)
                                    .fill(c(t.diff_add_bg))
                                    .border(1.0, c(t.border_muted))
                                    .child(text(s.i18n.t(s.locale, "conflict.oursPane")).font(type_::LABEL).color(c(t.diff_add_text)))
                                    .child(text(blk.ours.clone()).font(type_::LABEL).color(c(t.text))),
                            )
                            .child(
                                col()
                                    .grow(1.0)
                                    .padding(6.0)
                                    .fill(c(t.diff_meta_bg))
                                    .border(1.0, c(t.border_muted))
                                    .child(text(s.i18n.t(s.locale, "conflict.theirsPane")).font(type_::LABEL).color(c(t.diff_meta_text)))
                                    .child(text(blk.theirs.clone()).font(type_::LABEL).color(c(t.text))),
                            ),
                    ),
            );
        }
    } else {
        right_blocks = right_blocks.child(
            row()
                .gap(8.0)
                .child(
                    secondary_btn("conflict-accept-current", s.i18n.t(s.locale, "conflict.acceptAllOurs"), t)
                        .on_press(|s: &mut ForgeAppState| {
                            s.set_status("Accepted Current (HEAD) changes", false);
                            s.active_modal = None;
                        }),
                )
                .child(
                    secondary_btn("conflict-accept-incoming", s.i18n.t(s.locale, "conflict.acceptAllTheirs"), t)
                        .on_press(|s: &mut ForgeAppState| {
                            s.set_status("Accepted Incoming changes", false);
                            s.active_modal = None;
                        }),
                ),
        );
    }

    let body = row()
        .w_full()
        .h(360.0)
        .gap(10.0)
        .child(left_list)
        .child(right_blocks);

    modal_frame(
        "conflict-editor",
        s.i18n.t(s.locale, "conflict.title"),
        if s.conflict_file_path.is_empty() {
            None
        } else {
            Some(s.conflict_file_path.clone())
        },
        780.0,
        580.0,
        body,
        s.modal_error.as_deref(),
        Some(s.i18n.t(s.locale, "conflict.saveStageBtn")),
        Some(Box::new(|s: &mut ForgeAppState| {
            if let Some(data) = &s.conflict_data {
                let lines: Vec<&str> = data.working_content.lines().collect();
                let mut out_lines: Vec<String> = Vec::new();
                let mut cursor = 1usize;
                for (idx, blk) in data.blocks.iter().enumerate() {
                    while cursor < blk.start_line && cursor <= lines.len() {
                        out_lines.push(lines[cursor - 1].to_string());
                        cursor += 1;
                    }
                    let choice = s.conflict_choices.get(&idx).map(|v| v.as_str()).unwrap_or("ours");
                    let merged = match choice {
                        "theirs" => blk.theirs.clone(),
                        "both" => format!("{}\n{}", blk.ours, blk.theirs),
                        _ => blk.ours.clone(),
                    };
                    if !merged.is_empty() {
                        out_lines.push(merged);
                    }
                    cursor = blk.end_line + 1;
                }
                while cursor <= lines.len() {
                    out_lines.push(lines[cursor - 1].to_string());
                    cursor += 1;
                }
                let resolved_content = out_lines.join("\n");
                match forge_core::git::resolve_conflict_file(&s.repo_path, &s.conflict_file_path, &resolved_content, true) {
                    Ok(_) => {
                        let f = s.conflict_file_path.clone();
                        s.active_modal = None;
                        s.refresh_repo();
                        let msg = s.i18n.t_with(s.locale, "conflict.savedAndStaged", &[("file", &f)]);
                        s.set_status(msg, false);
                    }
                    Err(e) => s.modal_error = Some(e),
                }
            } else {
                s.active_modal = None;
            }
        })),
        Some(s.i18n.t(s.locale, "common.close")),
        t,
    )
}

pub fn compare_modal(s: &ForgeAppState, t: ForgeTokens) -> El {
    let picker_bar = row()
        .w_full()
        .gap(8.0)
        .items_center()
        .child(dropdown_trigger(
            "compare-base-dd",
            DropdownId::CompareBase,
            &s.compare_base,
            s.open_dropdown == Some(DropdownId::CompareBase),
            t,
            |s| s.toggle_dropdown(DropdownId::CompareBase),
        ))
        .child(
            secondary_btn("compare-swap-btn", "⇄", t).on_press(|s: &mut ForgeAppState| {
                std::mem::swap(&mut s.compare_base, &mut s.compare_target);
                s.run_compare();
            }),
        )
        .child(dropdown_trigger(
            "compare-target-dd",
            DropdownId::CompareTarget,
            &s.compare_target,
            s.open_dropdown == Some(DropdownId::CompareTarget),
            t,
            |s| s.toggle_dropdown(DropdownId::CompareTarget),
        ))
        .child(
            control_btn(
                "compare-mode-toggle",
                if s.compare_three_dot {
                    s.i18n.t(s.locale, "compareModal.modeThreeDot")
                } else {
                    s.i18n.t(s.locale, "compareModal.modeTwoDot")
                },
                s.compare_three_dot,
                t,
            )
            .on_press(|s: &mut ForgeAppState| {
                s.compare_three_dot = !s.compare_three_dot;
                s.run_compare();
            }),
        );

    let mut summary_bar = row().w_full().gap(8.0).items_center();
    if let Some(sum) = &s.compare_summary {
        summary_bar = summary_bar
            .child(badge_pill(s.i18n.t_with(s.locale, "compareModal.commitsSummary", &[("count", &sum.commits.len().to_string())]), t.bg_subtle, t.text, t.border_muted, t))
            .child(badge_pill(s.i18n.t_with(s.locale, "compareModal.filesSummary", &[("count", &sum.files.len().to_string())]), t.bg_subtle, t.text, t.border_muted, t))
            .child(badge_pill(format!("+{}", sum.total_insertions), t.diff_add_bg, t.diff_add_text, t.border_muted, t))
            .child(badge_pill(format!("-{}", sum.total_deletions), t.diff_del_bg, t.diff_del_text, t.border_muted, t));
    }

    let tab_row = row()
        .w_full()
        .gap(6.0)
        .child(
            control_btn(
                "compare-tab-files",
                s.i18n.t_with(
                    s.locale,
                    "compareModal.tabFiles",
                    &[("count", &s.compare_summary.as_ref().map(|v| v.files.len()).unwrap_or(0).to_string())],
                ),
                s.compare_tab == CompareTab::Files,
                t,
            )
            .on_press(|s: &mut ForgeAppState| s.compare_tab = CompareTab::Files),
        )
        .child(
            control_btn(
                "compare-tab-commits",
                s.i18n.t_with(
                    s.locale,
                    "compareModal.tabCommits",
                    &[("count", &s.compare_summary.as_ref().map(|v| v.commits.len()).unwrap_or(0).to_string())],
                ),
                s.compare_tab == CompareTab::Commits,
                t,
            )
            .on_press(|s: &mut ForgeAppState| s.compare_tab = CompareTab::Commits),
        );

    let mut content = col().w_full().h(280.0).gap(6.0);
    if let Some(sum) = &s.compare_summary {
        if s.compare_tab == CompareTab::Commits {
            let mut cl = col().w_full().gap(4.0).min_h(0.0).scroll(ScrollSpec::default());
            for (i, cm) in sum.commits.iter().enumerate() {
                cl = cl.child(
                    row()
                        .key(format!("cmp-commit-{i}"))
                        .w_full()
                        .padding(6.0)
                        .gap(8.0)
                        .fill(c(t.surface_elevated))
                        .border(1.0, c(t.border_muted))
                        .child(text(cm.short_sha.clone()).font(type_::LABEL).color(c(t.text_accent)))
                        .child(text(cm.summary.clone()).font(type_::BODY).color(c(t.text)))
                        .child(text(cm.author.clone()).font(type_::LABEL).color(c(t.text_muted))),
                );
            }
            content = content.child(cl);
        } else {
            let mut fl = col().w(240.0).gap(3.0).min_h(0.0).scroll(ScrollSpec::default());
            for (i, f) in sum.files.iter().enumerate() {
                let fp = f.path.clone();
                let active = s.compare_selected_file.as_deref() == Some(fp.as_str());
                fl = fl.child(
                    el().key(format!("cmp-file-{i}"))
                        .w_full()
                        .padding(6.0)
                        .fill(if active { c(t.bg_selected) } else { c(t.surface_elevated) })
                        .border(1.0, if active { c(t.accent) } else { c(t.border_muted) })
                        .on_press(move |s: &mut ForgeAppState| {
                            s.compare_selected_file = Some(fp.clone());
                            if let Ok(raw) = forge_core::git::get_compare_file_diff(
                                &s.repo_path,
                                &s.compare_base,
                                &s.compare_target,
                                &fp,
                                None,
                                s.compare_three_dot,
                                s.ignore_whitespace,
                            ) {
                                s.compare_file_diff = parse_unified_diff(&raw);
                            }
                        })
                        .child(text(format!("{} {}", f.status_code, f.path)).font(type_::BODY).color(c(t.text))),
                );
            }
            let mut dl_col = col().grow(1.0).gap(1.0).min_h(0.0).scroll(ScrollSpec::default());
            for (i, dl) in s.compare_file_diff.iter().take(200).enumerate() {
                let (bg, fg) = match dl.kind {
                    DiffLineKind::Added => (c(t.diff_add_bg), c(t.diff_add_text)),
                    DiffLineKind::Removed => (c(t.diff_del_bg), c(t.diff_del_text)),
                    DiffLineKind::Header => (c(t.diff_meta_bg), c(t.diff_meta_text)),
                    DiffLineKind::Context => (c(t.surface), c(t.text)),
                };
                dl_col = dl_col.child(
                    el().key(format!("cmp-dl-{i}"))
                        .w_full()
                        .px(6.0)
                        .py(1.0)
                        .fill(bg)
                        .child(text(dl.content.clone()).font(type_::LABEL).color(fg)),
                );
            }
            content = content.child(row().w_full().grow(1.0).min_h(0.0).gap(8.0).child(fl).child(dl_col));
        }
    }

    let body = col()
        .w_full()
        .gap(10.0)
        .child(picker_bar)
        .child(summary_bar)
        .child(tab_row)
        .child(content);

    modal_frame(
        "compare",
        s.i18n.t(s.locale, "compareModal.title"),
        None,
        820.0,
        620.0,
        body,
        s.modal_error.as_deref(),
        Some(s.i18n.t(s.locale, "common.refresh")),
        Some(Box::new(|s: &mut ForgeAppState| s.run_compare())),
        Some(s.i18n.t(s.locale, "common.close")),
        t,
    )
}

pub fn bisect_wizard_modal(s: &ForgeAppState, t: ForgeTokens) -> El {
    let active = s.roadmap.bisect_session.active;
    let est = s.roadmap.bisect_session.remaining_steps_estimate();

    let mut body = col()
        .w_full()
        .gap(10.0)
        .child(
            text(if active {
                s.i18n.t(s.locale, "bisect.activeSubtitle")
            } else {
                s.i18n.t(s.locale, "bisect.setupSubtitle")
            })
            .font(type_::BODY)
            .color(c(t.text_muted)),
        );

    if active {
        body = body
            .child(
                col()
                    .w_full()
                    .padding(10.0)
                    .gap(4.0)
                    .fill(c(t.bg_subtle))
                    .border(1.0, c(t.border))
                    .child(text(s.i18n.t(s.locale, "bisect.currentTesting")).font(type_::LABEL).color(c(t.text_muted)))
                    .child(
                        text(
                            s.roadmap
                                .bisect_session
                                .current_sha
                                .clone()
                                .unwrap_or_else(|| "HEAD".into()),
                        )
                        .font(type_::TITLE)
                        .color(c(t.text_accent)),
                    )
                    .child(text(format!("~{est} steps remaining")).font(type_::LABEL).color(c(t.text_muted))),
            )
            .child(
                row()
                    .w_full()
                    .gap(8.0)
                    .child(
                        primary_btn("bisect-good-btn", s.i18n.t(s.locale, "bisect.markGoodBtn"), false, t)
                            .on_press(|s: &mut ForgeAppState| {
                                match forge_core::git::bisect_step(&s.repo_path, "good") {
                                    Ok(st) => {
                                        s.roadmap.bisect_session.current_sha = st.current_commit.map(|c| c.sha);
                                        s.roadmap.bisect_session.active = st.is_active;
                                        let msg = s.i18n.t(s.locale, "bisect.stepStatus").to_string();
                                        s.set_status(msg, false);
                                    }
                                    Err(e) => s.modal_error = Some(e),
                                }
                            }),
                    )
                    .child(
                        danger_btn("bisect-bad-btn", s.i18n.t(s.locale, "bisect.markBadBtn"), t)
                            .on_press(|s: &mut ForgeAppState| {
                                match forge_core::git::bisect_step(&s.repo_path, "bad") {
                                    Ok(st) => {
                                        s.roadmap.bisect_session.current_sha = st.current_commit.map(|c| c.sha);
                                        s.roadmap.bisect_session.active = st.is_active;
                                        let msg = s.i18n.t(s.locale, "bisect.stepStatus").to_string();
                                        s.set_status(msg, false);
                                    }
                                    Err(e) => s.modal_error = Some(e),
                                }
                            }),
                    )
                    .child(
                        secondary_btn("bisect-reset-btn", s.i18n.t(s.locale, "bisect.abortBtn"), t)
                            .on_press(|s: &mut ForgeAppState| {
                                let _ = forge_core::git::bisect_reset(&s.repo_path);
                                s.roadmap.bisect_session.active = false;
                                s.active_modal = None;
                                s.refresh_repo();
                                let msg = s.i18n.t(s.locale, "bisect.resetStatus").to_string();
                                s.set_status(msg, false);
                            }),
                    ),
            );
    } else {
        body = body
            .child(text(s.i18n.t(s.locale, "bisect.badCommitLabel")).font(type_::LABEL).color(c(t.text)))
            .child(
                el().w_full()
                    .padding(7.0)
                    .fill(c(t.bg_input))
                    .border(t.control_border_width, c(t.border))
                    .child(
                        text_input(&s.modal_input_1_edit, rune::TextStyle::new(13.0, 400.0))
                            .key("modal-input-1")
                            .single_line()
                            .placeholder(s.i18n.t(s.locale, "bisect.badCommitPlaceholder"), c(t.text_muted))
                            .on_edit(|s: &mut ForgeAppState| &mut s.modal_input_1_edit),
                    ),
            )
            .child(text(s.i18n.t(s.locale, "bisect.goodCommitLabel")).font(type_::LABEL).color(c(t.text)))
            .child(
                el().w_full()
                    .padding(7.0)
                    .fill(c(t.bg_input))
                    .border(t.control_border_width, c(t.border))
                    .child(
                        text_input(&s.modal_input_2_edit, rune::TextStyle::new(13.0, 400.0))
                            .key("modal-input-2")
                            .single_line()
                            .placeholder(s.i18n.t(s.locale, "bisect.goodCommitPlaceholder"), c(t.text_muted))
                            .on_edit(|s: &mut ForgeAppState| &mut s.modal_input_2_edit),
                    ),
            );
    }

    modal_frame(
        "bisect-wizard",
        s.i18n.t(s.locale, "bisect.title"),
        None,
        520.0,
        460.0,
        body,
        s.modal_error.as_deref(),
        if active { None } else { Some(s.i18n.t(s.locale, "bisect.startBtn")) },
        if active {
            None
        } else {
            Some(Box::new(|s: &mut ForgeAppState| {
                let bad = if s.modal_input_1_edit.text.trim().is_empty() {
                    "HEAD".to_string()
                } else {
                    s.modal_input_1_edit.text.trim().to_string()
                };
                let good = s.modal_input_2_edit.text.trim().to_string();
                if good.is_empty() {
                    s.modal_error = Some(s.i18n.t(s.locale, "bisect.selectBothCommits").into());
                    return;
                }
                match forge_core::git::bisect_start(&s.repo_path, &bad, &good) {
                    Ok(st) => {
                        s.roadmap.bisect_session.active = st.is_active;
                        s.roadmap.bisect_session.current_sha = st.current_commit.map(|c| c.sha);
                        let msg = s.i18n.t(s.locale, "bisect.startedStatus").to_string();
                        s.set_status(msg, false);
                    }
                    Err(e) => s.modal_error = Some(e),
                }
            }))
        },
        Some(s.i18n.t(s.locale, "common.close")),
        t,
    )
}
