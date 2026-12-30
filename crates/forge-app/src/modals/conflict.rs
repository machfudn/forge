use crate::components::dropdown::dropdown_trigger;
use crate::components::icons::{icon, Icon};
use crate::components::modal::modal_frame;
use crate::components::image_diff::render_image_diff;
use crate::components::{
    badge_pill, control_btn, danger_btn, forge_multiline_input, forge_text_input, input_box,
    multiline_input_box, primary_btn, secondary_btn,
};
use crate::state::{c, parse_unified_diff, ActiveView, CompareTab, DiffLineKind, DropdownId, ForgeAppState};
use crate::utils::set_text_edit;
use forge_theme::ForgeTokens;
use rune::tok::type_;
use rune::{col, el, row, text, Cursor, El, ScrollSpec};

pub fn conflict_editor_modal(s: &ForgeAppState, t: ForgeTokens) -> El {
    let conflicted_files: Vec<String> = s
        .files
        .iter()
        .filter(|f| f.is_conflict)
        .map(|f| f.path.clone())
        .collect();

    let mut left_list = col().w(230.0).gap(4.0).min_h(0.0).scroll(ScrollSpec::default());
    if conflicted_files.is_empty() {
        left_list = left_list.child(
            el().w_full()
                .padding(10.0)
                .radius(t.radius_sm)
                .fill(c(t.diff_add_bg))
                .child(
                    text(s.i18n.t(s.locale, "conflict.markersClean"))
                        .font(type_::BODY)
                        .color(c(t.diff_add_text)),
                ),
        );
    } else {
        for (i, cf) in conflicted_files.iter().enumerate() {
            let cf_owned = cf.clone();
            let active = s.conflict_file_path == cf_owned;
            left_list = left_list.child(
                row()
                    .key(format!("conflict-file-{i}"))
                    .w_full()
                    .padding(8.0)
                    .gap(6.0)
                    .items_center()
                    .radius(t.radius_sm)
                    .fill(if active { c(t.bg_selected) } else { c(t.surface_elevated) })
                    .hover_fill(c(t.bg_hover))
                    .border(1.0, if active { c(t.accent) } else { c(t.border_muted) })
                    .cursor(Cursor::Pointer)
                    .on_press(move |s: &mut ForgeAppState| {
                        s.conflict_manual_mode = false;
                        s.open_conflict_editor(&cf_owned);
                    })
                    .child(icon(Icon::AlertTriangle, 13.0, t.warning).shrink_by(0.0))
                    .child(text(cf.clone()).font(type_::BODY).color(c(t.text)).min_w(0.0).grow(1.0).truncate_middle()),
            );
        }
    }

    let mut right_blocks = col().grow(1.0).gap(8.0).min_h(0.0).scroll(ScrollSpec::default());
    if s.conflict_manual_mode {
        right_blocks = right_blocks.child(
            col()
                .w_full()
                .grow(1.0)
                .gap(6.0)
                .child(text("Manual Edit").font(type_::LABEL).color(c(t.text_accent)))
                .child(
                    multiline_input_box(
                        forge_multiline_input(
                            &s.conflict_manual_edit,
                            "conflict-manual-input",
                            "",
                            12.0,
                            180.0,
                            t,
                        )
                        .on_edit(|s: &mut ForgeAppState| &mut s.conflict_manual_edit),
                        180.0,
                        320.0,
                        false,
                        t,
                    )
                    .grow(1.0),
                ),
        );
    } else if let Some(data) = &s.conflict_data {
        if data.blocks.is_empty() {
            right_blocks = right_blocks.child(
                row()
                    .gap(8.0)
                    .child(
                        secondary_btn("conflict-accept-current", s.i18n.t(s.locale, "conflict.acceptAllOurs"), t)
                            .on_press(|s: &mut ForgeAppState| {
                                let fp = s.conflict_file_path.clone();
                                match forge_core::git::resolve_conflict_side(&s.repo_path, &fp, true) {
                                    Ok(()) => {
                                        s.refresh_repo();
                                        let msg = s.i18n.t_with(s.locale, "conflict.savedAndStaged", &[("file", &fp)]);
                                        s.set_status(msg, false);
                                        if let Some(next_cf) = s.files.iter().find(|fc| fc.is_conflict && fc.path != fp).map(|fc| fc.path.clone()) {
                                            s.open_conflict_editor(&next_cf);
                                        } else {
                                            s.active_modal = None;
                                        }
                                    }
                                    Err(e) => s.modal_error = Some(e),
                                }
                            }),
                    )
                    .child(
                        secondary_btn("conflict-accept-incoming", s.i18n.t(s.locale, "conflict.acceptAllTheirs"), t)
                            .on_press(|s: &mut ForgeAppState| {
                                let fp = s.conflict_file_path.clone();
                                match forge_core::git::resolve_conflict_side(&s.repo_path, &fp, false) {
                                    Ok(()) => {
                                        s.refresh_repo();
                                        let msg = s.i18n.t_with(s.locale, "conflict.savedAndStaged", &[("file", &fp)]);
                                        s.set_status(msg, false);
                                        if let Some(next_cf) = s.files.iter().find(|fc| fc.is_conflict && fc.path != fp).map(|fc| fc.path.clone()) {
                                            s.open_conflict_editor(&next_cf);
                                        } else {
                                            s.active_modal = None;
                                        }
                                    }
                                    Err(e) => s.modal_error = Some(e),
                                }
                            }),
                    ),
            );
        } else {
            let block_count = data.blocks.len();
            right_blocks = right_blocks.child(
                row()
                    .w_full()
                    .justify_between()
                    .items_center()
                    .child(
                        row()
                            .gap(6.0)
                            .child(
                                secondary_btn("conflict-accept-all-ours", s.i18n.t(s.locale, "conflict.acceptAllOurs"), t)
                                    .on_press(move |s: &mut ForgeAppState| {
                                        for i in 0..block_count {
                                            s.conflict_choices.insert(i, "ours".into());
                                        }
                                    }),
                            )
                            .child(
                                secondary_btn("conflict-accept-all-theirs", s.i18n.t(s.locale, "conflict.acceptAllTheirs"), t)
                                    .on_press(move |s: &mut ForgeAppState| {
                                        for i in 0..block_count {
                                            s.conflict_choices.insert(i, "theirs".into());
                                        }
                                    }),
                            ),
                    )
                    .child(
                        control_btn("conflict-manual-toggle", s.i18n.t(s.locale, "uiText.manualEdit"), s.conflict_manual_mode, t)
                            .on_press(|s: &mut ForgeAppState| {
                                if let Some(d) = &s.conflict_data {
                                    set_text_edit(&mut s.conflict_manual_edit, &d.working_content);
                                }
                                s.conflict_manual_mode = !s.conflict_manual_mode;
                            }),
                    ),
            );

            for (idx, blk) in data.blocks.iter().enumerate() {
                let choice = s.conflict_choices.get(&idx).map(|v| v.as_str()).unwrap_or("ours");
                let ours_lines: Vec<&str> = blk.ours.lines().collect();
                let theirs_lines: Vec<&str> = blk.theirs.lines().collect();

                let mut ours_col = col()
                    .grow(1.0)
                    .padding(8.0)
                    .gap(2.0)
                    .radius(t.radius_sm)
                    .fill(c(t.diff_add_bg))
                    .border(if choice == "ours" || choice == "both" { 2.0 } else { 1.0 }, c(t.border_muted))
                    .child(text(format!("{} ({})", s.i18n.t(s.locale, "conflict.oursPane"), blk.ours_label)).font(type_::LABEL).color(c(t.diff_add_text)));
                for (li, line) in ours_lines.iter().enumerate() {
                    let changed = theirs_lines.get(li).is_none_or(|tl| tl != line);
                    ours_col = ours_col.child(
                        el().w_full()
                            .px(4.0)
                            .fill(if changed { c(t.diff_add_bg) } else { c(t.surface) })
                            .child(text((*line).to_string()).font(type_::LABEL).color(c(t.text))),
                    );
                }

                let mut theirs_col = col()
                    .grow(1.0)
                    .padding(8.0)
                    .gap(2.0)
                    .radius(t.radius_sm)
                    .fill(c(t.diff_meta_bg))
                    .border(if choice == "theirs" || choice == "both" { 2.0 } else { 1.0 }, c(t.border_muted))
                    .child(text(format!("{} ({})", s.i18n.t(s.locale, "conflict.theirsPane"), blk.theirs_label)).font(type_::LABEL).color(c(t.diff_meta_text)));
                for (li, line) in theirs_lines.iter().enumerate() {
                    let changed = ours_lines.get(li).is_none_or(|ol| ol != line);
                    theirs_col = theirs_col.child(
                        el().w_full()
                            .px(4.0)
                            .fill(if changed { c(t.diff_meta_bg) } else { c(t.surface) })
                            .child(text((*line).to_string()).font(type_::LABEL).color(c(t.text))),
                    );
                }

                right_blocks = right_blocks.child(
                    col()
                        .key(format!("conflict-block-{idx}"))
                        .w_full()
                        .padding(8.0)
                        .gap(6.0)
                        .radius(t.radius_sm)
                        .fill(c(t.surface_elevated))
                        .border(1.0, c(t.border))
                        .child({
                            let idx_s = (idx + 1).to_string();
                            row()
                                .w_full()
                                .justify_between()
                                .items_center()
                                .child(text(s.i18n.t_with(s.locale, "uiText.conflictBlock", &[("index", &idx_s)])).font(type_::LABEL).color(c(t.text_accent)))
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
                                )
                        })
                        .child(row().w_full().gap(6.0).child(ours_col).child(theirs_col)),
                );
            }
        }
    }

    let stack = s.window_size[0] < 720.0;
    let body = if stack {
        col()
            .w_full()
            .h(380.0)
            .gap(10.0)
            .child(left_list.w_full().max_h(110.0))
            .child(right_blocks)
    } else {
        row()
            .w_full()
            .h(380.0)
            .gap(10.0)
            .child(left_list)
            .child(right_blocks)
    };

    modal_frame(
        "conflict-editor",
        s.i18n.t(s.locale, "conflict.title"),
        if s.conflict_file_path.is_empty() {
            None
        } else {
            Some(s.conflict_file_path.clone())
        },
        840.0,
        620.0,
        body,
        s.modal_error.as_deref(),
        Some(s.i18n.t(s.locale, "conflict.saveStageBtn")),
        Some(Box::new(|s: &mut ForgeAppState| {
            let resolved_content = if s.conflict_manual_mode {
                s.conflict_manual_edit.text.clone()
            } else if let Some(data) = &s.conflict_data {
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
                out_lines.join("\n")
            } else {
                s.active_modal = None;
                return;
            };

            match forge_core::git::resolve_conflict_file(&s.repo_path, &s.conflict_file_path, &resolved_content, true) {
                Ok(_) => {
                    let f = s.conflict_file_path.clone();
                    s.conflict_manual_mode = false;
                    s.refresh_repo();
                    let msg = s.i18n.t_with(s.locale, "conflict.savedAndStaged", &[("file", &f)]);
                    s.set_status(msg, false);
                    if let Some(next_cf) = s.files.iter().find(|fc| fc.is_conflict).map(|fc| fc.path.clone()) {
                        s.open_conflict_editor(&next_cf);
                    } else {
                        s.active_modal = None;
                    }
                }
                Err(e) => s.modal_error = Some(e),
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
            el().key("compare-swap-btn")
                .size(28.0, 28.0)
                .center()
                .radius(t.radius_sm)
                .fill(c(t.surface_elevated))
                .hover_fill(c(t.bg_subtle))
                .border(t.control_border_width, c(t.border))
                .cursor(Cursor::Pointer)
                .on_press(|s: &mut ForgeAppState| {
                    std::mem::swap(&mut s.compare_base, &mut s.compare_target);
                    s.run_compare();
                })
                .child(icon(Icon::Swap, 14.0, t.text)),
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
        .flex_wrap()
        .gap(6.0)
        .items_center()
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
        )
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
                            &s.compare_filter_edit,
                            "cmp-file-filter-input",
                            s.i18n.t(s.locale, "uiText.filterComparePlaceholder"),
                            12.0,
                            t,
                        )
                        .on_edit(|s: &mut ForgeAppState| &mut s.compare_filter_edit)
                        .grow(1.0),
                    ),
                false,
                t,
            )
            .grow(1.0)
            .min_w(160.0),
        );

    let cmp_q = s.compare_filter_edit.text.trim().to_ascii_lowercase();
    let stack = s.window_size[0] < 720.0;
    let mut content = col().w_full().h(280.0).gap(6.0);
    if let Some(sum) = &s.compare_summary {
        if s.compare_tab == CompareTab::Commits {
            let mut cl = col().w_full().gap(4.0).min_h(0.0).scroll(ScrollSpec::default());
            for (i, cm) in sum.commits.iter().enumerate() {
                if !cmp_q.is_empty()
                    && !cm.summary.to_ascii_lowercase().contains(&cmp_q)
                    && !cm.short_sha.to_ascii_lowercase().contains(&cmp_q)
                    && !cm.author.to_ascii_lowercase().contains(&cmp_q)
                {
                    continue;
                }
                cl = cl.child(
                    row()
                        .key(format!("cmp-commit-{i}"))
                        .w_full()
                        .padding(6.0)
                        .gap(8.0)
                        .fill(c(t.surface_elevated))
                        .border(1.0, c(t.border_muted))
                        .child(text(cm.short_sha.clone()).font(type_::LABEL).color(c(t.text_accent)).shrink_by(0.0))
                        .child(text(cm.summary.clone()).font(type_::BODY).color(c(t.text)).min_w(0.0).grow(1.0).truncate())
                        .child(text(cm.author.clone()).font(type_::LABEL).color(c(t.text_muted)).max_w(140.0).truncate()),
                );
            }
            content = content.child(cl);
        } else {
            let mut fl = col()
                .w(if stack { s.window_size[0] - 64.0 } else { 240.0 })
                .max_h(if stack { 110.0 } else { 280.0 })
                .gap(3.0)
                .min_h(0.0)
                .scroll(ScrollSpec::default());
            for (i, f) in sum.files.iter().enumerate() {
                if !cmp_q.is_empty() && !f.path.to_ascii_lowercase().contains(&cmp_q) {
                    continue;
                }
                let fp = f.path.clone();
                let old_fp = f.old_path.clone();
                let active = s.compare_selected_file.as_deref() == Some(fp.as_str());
                fl = fl.child(
                    el().key(format!("cmp-file-{i}"))
                        .w_full()
                        .padding(6.0)
                        .fill(if active { c(t.bg_selected) } else { c(t.surface_elevated) })
                        .border(1.0, if active { c(t.accent) } else { c(t.border_muted) })
                        .on_press(move |s: &mut ForgeAppState| {
                            s.compare_selected_file = Some(fp.clone());
                            s.compare_svg_code_mode = false;
                            let is_img = forge_core::git::is_image_path(&fp);
                            s.compare_is_image_diff = is_img;
                            s.compare_image_old = None;
                            s.compare_image_new = None;
                            if is_img {
                                let (io, in_) = crate::state::load_compare_decoded_images(
                                    &s.repo_path,
                                    &s.compare_base,
                                    &s.compare_target,
                                    &fp,
                                    old_fp.as_deref(),
                                    s.compare_three_dot,
                                );
                                s.compare_image_old = io;
                                s.compare_image_new = in_;
                                if fp.to_ascii_lowercase().ends_with(".svg")
                                    && s.compare_image_old.is_none()
                                    && s.compare_image_new.is_none()
                                {
                                    s.compare_svg_code_mode = true;
                                }
                            }
                            if let Ok(raw) = forge_core::git::get_compare_file_diff(
                                &s.repo_path,
                                &s.compare_base,
                                &s.compare_target,
                                &fp,
                                old_fp.as_deref(),
                                s.compare_three_dot,
                                s.ignore_whitespace,
                            ) {
                                s.compare_file_diff = parse_unified_diff(&raw);
                            }
                        })
                        .child(text(format!("{} {}", f.status_code, f.path)).font(type_::BODY).color(c(t.text)).truncate_middle()),
                );
            }
            let cmp_is_svg = s
                .compare_selected_file
                .as_deref()
                .is_some_and(|p| p.to_ascii_lowercase().ends_with(".svg"));
            let show_cmp_img = s.compare_is_image_diff && (!cmp_is_svg || !s.compare_svg_code_mode);
            let mut dl_col = col().grow(1.0).min_w(0.0).gap(4.0).min_h(0.0).scroll(ScrollSpec::default());
            if cmp_is_svg {
                dl_col = dl_col.child(
                    row()
                        .gap(4.0)
                        .items_center()
                        .child(
                            control_btn(
                                "cmp-svg-visual",
                                s.i18n.t(s.locale, "diff.svgVisualToggle"),
                                !s.compare_svg_code_mode,
                                t,
                            )
                            .on_press(|s: &mut ForgeAppState| s.compare_svg_code_mode = false),
                        )
                        .child(
                            control_btn(
                                "cmp-svg-code",
                                s.i18n.t(s.locale, "diff.svgCodeToggle"),
                                s.compare_svg_code_mode,
                                t,
                            )
                            .on_press(|s: &mut ForgeAppState| s.compare_svg_code_mode = true),
                        ),
                );
            }
            if show_cmp_img {
                dl_col = dl_col.child(render_image_diff(
                    "cmp",
                    s,
                    s.compare_image_old.as_ref(),
                    s.compare_image_new.as_ref(),
                    true,
                    t,
                ));
            } else {
                for (i, dl) in s.compare_file_diff.iter().take(1500).enumerate() {
                    let (bg, fg) = match dl.kind {
                        DiffLineKind::Added => (c(t.diff_add_bg), c(t.diff_add_text)),
                        DiffLineKind::Removed => (c(t.diff_del_bg), c(t.diff_del_text)),
                        DiffLineKind::Header => (c(t.diff_meta_bg), c(t.diff_meta_text)),
                        DiffLineKind::Context => (c(t.surface), c(t.text)),
                    };
                    dl_col = dl_col.child(
                        el().key(format!("cmp-dl-{i}"))
                            .w_full()
                            .min_w(0.0)
                            .px(6.0)
                            .py(1.0)
                            .fill(bg)
                            .child(
                                text(dl.content.clone())
                                    .font(type_::LABEL)
                                    .color(fg)
                                    .w_full()
                                    .min_w(0.0)
                                    .wrap()
                                    .wrap_anywhere(),
                            ),
                    );
                }
            }
            if stack {
                content = content.child(col().w_full().grow(1.0).min_h(0.0).gap(8.0).child(fl).child(dl_col));
            } else {
                content = content.child(row().w_full().grow(1.0).min_h(0.0).gap(8.0).child(fl).child(dl_col));
            }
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
    let active = s.bisect_session.active;
    let est = s.bisect_session.remaining_steps_estimate();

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
                            s.bisect_session
                                .current_sha
                                .clone()
                                .unwrap_or_else(|| "HEAD".into()),
                        )
                        .font(type_::TITLE)
                        .color(c(t.text_accent)),
                    )
                    .child({
    let est_s = est.to_string();
    text(s.i18n.t_with(s.locale, "uiText.stepsRemaining", &[("count", &est_s)]))
}.font(type_::LABEL).color(c(t.text_muted))),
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
                                        s.bisect_session.current_sha = st.current_commit.map(|c| c.sha);
                                        s.bisect_session.active = st.is_active;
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
                                        s.bisect_session.current_sha = st.current_commit.map(|c| c.sha);
                                        s.bisect_session.active = st.is_active;
                                        let msg = s.i18n.t(s.locale, "bisect.stepStatus").to_string();
                                        s.set_status(msg, false);
                                    }
                                    Err(e) => s.modal_error = Some(e),
                                }
                            }),
                    )
                    .child(
                        secondary_btn("bisect-inspect-btn", s.i18n.t(s.locale, "bisect.inspectCommitBtn"), t)
                            .on_press(|s: &mut ForgeAppState| {
                                if let Some(sha) = s.bisect_session.current_sha.clone() {
                                    s.active_modal = None;
                                    s.active_view = ActiveView::History;
                                    set_text_edit(&mut s.history_search_edit, &sha);
                                    s.select_commit(&sha);
                                }
                            }),
                    )
                    .child(
                        secondary_btn("bisect-reset-btn", s.i18n.t(s.locale, "bisect.abortBtn"), t)
                            .on_press(|s: &mut ForgeAppState| {
                                let _ = forge_core::git::bisect_reset(&s.repo_path);
                                s.bisect_session.active = false;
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
            .child(input_box(
                forge_text_input(
                    &s.modal_input_1_edit,
                    "modal-input-1",
                    s.i18n.t(s.locale, "bisect.badCommitPlaceholder"),
                    13.0,
                    t,
                )
                .on_edit(|s: &mut ForgeAppState| &mut s.modal_input_1_edit),
                false,
                t,
            ))
            .child(text(s.i18n.t(s.locale, "bisect.goodCommitLabel")).font(type_::LABEL).color(c(t.text)))
            .child(input_box(
                forge_text_input(
                    &s.modal_input_2_edit,
                    "modal-input-2",
                    s.i18n.t(s.locale, "bisect.goodCommitPlaceholder"),
                    13.0,
                    t,
                )
                .on_edit(|s: &mut ForgeAppState| &mut s.modal_input_2_edit),
                false,
                t,
            ));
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
                        s.bisect_session.active = st.is_active;
                        s.bisect_session.current_sha = st.current_commit.map(|c| c.sha);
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
