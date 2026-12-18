use crate::components::commit_graph::render_commit_graph_cell;
use crate::components::context_menu::open_commit_context_menu;
use crate::components::dropdown::dropdown_trigger;
use crate::components::icons::{icon, Icon};
use crate::components::{badge_pill, icon_btn, input_box, secondary_btn};
use crate::state::{c, DropdownId, ForgeAppState, ModalKind};
use crate::utils::{format_relative_time, set_text_edit};
use forge_theme::ForgeTokens;
use rune::tok::type_;
use rune::{col, el, row, text, text_input, Cursor, Drag, El, Phase, PointerPress, ScrollSpec, Tx};

pub fn history_view(s: &ForgeAppState, t: ForgeTokens) -> El {
    let branch_label = if s.history_all_branches {
        s.i18n.t(s.locale, "history.allBranchesShort").to_string()
    } else if s.history_selected_branches.len() == 1 {
        s.history_selected_branches[0].clone()
    } else {
        s.i18n.t_with(
            s.locale,
            "history.branchFilterSelectedCount",
            &[("count", &s.history_selected_branches.len().to_string())],
        )
    };

    let tag_label = if let Some(tag) = &s.history_selected_tag {
        format!("TAG: {tag}")
    } else {
        format!("TAG ({})", s.tags.len())
    };

    let search_query = s.history_search_edit.text.trim().to_ascii_lowercase();
    let is_id = matches!(s.locale, forge_i18n::Locale::Id);

    let toolbar = row()
        .key("history-toolbar")
        .w_full()
        .flex_wrap()
        .px(12.0)
        .py(8.0)
        .gap(8.0)
        .items_center()
        .justify_between()
        .fill(c(t.bg_sidebar))
        .border_sides([0.0, 0.0, t.panel_border_width, 0.0], c(t.border))
        .child(
            row()
                .gap(8.0)
                .items_center()
                .child(dropdown_trigger(
                    "history-branch-filter-dd",
                    DropdownId::HistoryBranchFilter,
                    &branch_label,
                    s.open_dropdown == Some(DropdownId::HistoryBranchFilter),
                    t,
                    |s| s.toggle_dropdown(DropdownId::HistoryBranchFilter),
                ))
                .child(dropdown_trigger(
                    "history-tag-filter-dd",
                    DropdownId::HistoryTagFilter,
                    &tag_label,
                    s.open_dropdown == Some(DropdownId::HistoryTagFilter),
                    t,
                    |s| s.toggle_dropdown(DropdownId::HistoryTagFilter),
                ))
                .child(
                    input_box(
                        row()
                            .w_full()
                            .justify_between()
                            .items_center()
                            .gap(6.0)
                            .child(
                                text_input(&s.history_search_edit, rune::TextStyle::new(12.0, 400.0))
                                    .key("history-search-input")
                                    .single_line()
                                    .placeholder(
                                        s.i18n.t(s.locale, "app.historySidebar.filterPlaceholder"),
                                        c(t.text_muted),
                                    )
                                    .on_edit(|s: &mut ForgeAppState| &mut s.history_search_edit),
                            )
                            .child(badge_pill("Ctrl+F", t.bg_subtle, t.text_muted, t.border_muted, t)),
                        false,
                        t,
                    )
                    .w(260.0),
                ),
        )
        .child(
            row()
                .gap(6.0)
                .items_center()
                .child(
                    secondary_btn(
                        "history-create-tag-btn",
                        format!("+ {}", s.i18n.t(s.locale, "history.createTagBtn")),
                        t,
                    )
                    .on_press(|s: &mut ForgeAppState| s.open_create_tag_modal(None)),
                )
                .child(
                    secondary_btn(
                        "history-rebase-btn",
                        s.i18n.t(s.locale, "app.historySidebar.interactiveRebase"),
                        t,
                    )
                    .on_press(|s: &mut ForgeAppState| s.open_interactive_rebase_modal()),
                )
                .child(
                    secondary_btn("history-compare-btn", s.i18n.t(s.locale, "history.compareBtn"), t)
                        .on_press(|s: &mut ForgeAppState| s.open_compare_modal(None, None)),
                )
                .child(
                    text(s.i18n.t_with(
                        s.locale,
                        "app.historySidebar.title",
                        &[("count", &s.commits.len().to_string())],
                    ))
                    .font(type_::LABEL)
                    .color(c(t.text_muted)),
                ),
        );

    let mut table_header = row()
        .w_full()
        .px(10.0)
        .py(6.0)
        .gap(10.0)
        .items_center()
        .fill(c(t.surface))
        .border_sides([0.0, 0.0, 1.0, 0.0], c(t.border))
        .child(
            el().w(68.0).child(
                text(s.i18n.t(s.locale, "history.colGraph").to_uppercase())
                    .font(type_::LABEL)
                    .color(c(t.text_muted)),
            ),
        )
        .child(
            el().grow(1.0).child(
                text(s.i18n.t(s.locale, "history.colCommit"))
                    .font(type_::LABEL)
                    .color(c(t.text_muted)),
            ),
        );

    if s.history_show_changes {
        table_header = table_header.child(
            el().w(120.0).child(
                text(s.i18n.t(s.locale, "history.colChanges"))
                    .font(type_::LABEL)
                    .color(c(t.text_muted)),
            ),
        );
    }
    if s.history_show_author {
        table_header = table_header.child(
            el().w(130.0).child(
                text(s.i18n.t(s.locale, "history.colAuthor"))
                    .font(type_::LABEL)
                    .color(c(t.text_muted)),
            ),
        );
    }
    if s.history_show_sha {
        table_header = table_header.child(
            el().w(72.0).child(
                text(s.i18n.t(s.locale, "history.colSha"))
                    .font(type_::LABEL)
                    .color(c(t.text_muted)),
            ),
        );
    }
    if s.history_show_date {
        table_header = table_header.child(
            el().w(110.0).child(
                text(s.i18n.t(s.locale, "history.colDateTime"))
                    .font(type_::LABEL)
                    .color(c(t.text_muted)),
            ),
        );
    }
    table_header = table_header.child(
        el().key("history-col-settings-dd")
            .size(26.0, 24.0)
            .center()
            .radius(t.radius_sm)
            .fill(if s.open_dropdown == Some(DropdownId::HistoryColSettings) {
                c(t.bg_selected)
            } else {
                c(t.surface_elevated)
            })
            .hover_fill(c(t.bg_hover))
            .border(1.0, c(t.border))
            .cursor(Cursor::Pointer)
            .on_drawn_layout(|s: &mut ForgeAppState, rect| {
                s.dropdown_anchors.insert(
                    DropdownId::HistoryColSettings,
                    crate::state::AnchorRect { x: rect[0], y: rect[1], w: rect[2], h: rect[3] },
                );
            })
            .on_press(|s: &mut ForgeAppState| s.toggle_dropdown(DropdownId::HistoryColSettings))
            .child(icon(Icon::Settings, 13.0, t.text)),
    );

    let row_h = s.row_density.row_height();
    let mut rows_col = col().w_full().gap(0.0);
    let mut matched_rows = 0usize;

    for (idx, item) in s.commits.iter().enumerate() {
        let info = &item.info;
        if let Some(tag_filter) = &s.history_selected_tag {
            if !info.tags.iter().any(|tg| tg == tag_filter) {
                continue;
            }
        }
        if !search_query.is_empty() {
            let hit = info.summary.to_ascii_lowercase().contains(&search_query)
                || info.author.to_ascii_lowercase().contains(&search_query)
                || info.sha.to_ascii_lowercase().contains(&search_query);
            if !hit {
                continue;
            }
        }
        matched_rows += 1;

        let sha_select = info.sha.clone();
        let sha_ctx = info.sha.clone();
        let short_ctx = info.short_sha.clone();
        let pushed_ctx = info.is_pushed;
        let is_selected = s.selected_commit_sha.as_deref() == Some(info.sha.as_str());
        let is_head = idx == 0 || info.refs.iter().any(|r| r.is_current);

        let mut commit_cell = row().grow(1.0).gap(6.0).items_center();
        for rf in info.refs.iter().take(3) {
            let (bg, fg, bd) = if rf.is_current {
                (t.accent_soft, t.text_accent, t.accent)
            } else if rf.kind == "tag" {
                (t.warn_bg, t.warning, t.warn_border)
            } else {
                (t.bg_subtle, t.text_secondary, t.border_muted)
            };
            let label = if rf.is_current {
                format!("HEAD → {}", rf.name)
            } else {
                rf.name.clone()
            };
            commit_cell = commit_cell.child(badge_pill(label, bg, fg, bd, t));
        }
        commit_cell = commit_cell.child(text(info.summary.clone()).font(type_::BODY).color(c(t.text)));

        let base_bg = if is_selected {
            c(t.bg_selected)
        } else if idx % 2 == 1 {
            c(t.surface)
        } else {
            c(t.bg_panel)
        };
        let mut r = row()
            .key(format!("commit-row-{idx}"))
            .w_full()
            .h(row_h)
            .px(10.0)
            .gap(10.0)
            .items_center()
            .fill(base_bg)
            .hover_fill(if is_selected { c(t.bg_selected) } else { c(t.bg_hover) })
            .border_sides([0.0, 0.0, 1.0, 0.0], c(t.border_muted))
            .cursor(Cursor::Pointer)
            .on_press(move |s: &mut ForgeAppState| {
                s.select_commit(&sha_select);
            })
            .on_secondary_press(move |s: &mut ForgeAppState, p: PointerPress, _tx| {
                open_commit_context_menu(s, &sha_ctx, &short_ctx, pushed_ctx, p.x, p.y);
            })
            .child(el().w(68.0).child(render_commit_graph_cell(&item.graph, is_head, row_h, t)))
            .child(commit_cell);

        if s.history_show_changes {
            let mut stats_row = row().w(120.0).gap(4.0).items_center();
            if let Some(fc) = info.files_changed {
                stats_row = stats_row.child(text(format!("{fc}")).font(type_::LABEL).color(c(t.text_muted)));
            }
            if let Some(ins) = info.insertions {
                if ins > 0 {
                    stats_row = stats_row.child(badge_pill(format!("+{ins}"), t.diff_add_bg, t.diff_add_text, t.border_muted, t));
                }
            }
            if let Some(del) = info.deletions {
                if del > 0 {
                    stats_row = stats_row.child(badge_pill(format!("-{del}"), t.diff_del_bg, t.diff_del_text, t.border_muted, t));
                }
            }
            r = r.child(stats_row);
        }
        if s.history_show_author {
            r = r.child(el().w(130.0).child(text(info.author.clone()).font(type_::BODY).color(c(t.text_secondary))));
        }
        if s.history_show_sha {
            r = r.child(el().w(72.0).child(text(info.short_sha.clone()).font(type_::BODY).color(c(t.text_accent))));
        }
        if s.history_show_date {
            let date_str = if s.history_date_relative {
                format_relative_time(&info.date, is_id)
            } else {
                info.date.chars().take(16).collect()
            };
            r = r.child(el().w(110.0).child(text(date_str).font(type_::LABEL).color(c(t.text_muted))));
        }
        r = r.child(el().w(26.0));
        rows_col = rows_col.child(r);
    }

    if matched_rows == 0 {
        rows_col = rows_col.child(
            el().w_full().padding(24.0).center().child(
                text(if !search_query.is_empty() {
                    s.i18n.t_with(s.locale, "history.noSearchMatch", &[("query", &s.history_search_edit.text)])
                } else {
                    s.i18n.t(s.locale, "history.empty").to_string()
                })
                .font(type_::BODY)
                .color(c(t.text_muted)),
            ),
        );
    } else if s.commits.len() >= s.history_limit {
        rows_col = rows_col.child(
            el().w_full().padding(10.0).center().child(
                secondary_btn("history-load-more-btn", s.i18n.t(s.locale, "history.loadMoreBtn"), t)
                    .on_press(|s: &mut ForgeAppState| {
                        s.history_limit += 100;
                        s.refresh_repo();
                    }),
            ),
        );
    }

    let mut root = col()
        .key("history-view")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .fill(c(t.bg_panel))
        .border(t.panel_border_width, c(t.border))
        .child(toolbar)
        .child(table_header)
        .child(
            col()
                .w_full()
                .grow(if s.selected_commit_sha.is_some() {
                    (1.0 - s.history_detail_pct).clamp(0.25, 0.80)
                } else {
                    1.0
                })
                .min_h(0.0)
                .scroll(ScrollSpec::default())
                .child(rows_col),
        );

    // Collapsible & resizable Commit Detail panel (Esc closes)
    if let Some(sha) = &s.selected_commit_sha {
        let mut files_col = col()
            .w(s.history_files_w.clamp(160.0, 460.0))
            .gap(4.0)
            .min_h(0.0)
            .scroll(ScrollSpec::default());

        if let Some(detail) = &s.commit_detail {
            for (i, cf) in detail.files.iter().enumerate() {
                let f_owned = cf.path.clone();
                let sha_owned = sha.clone();
                let active = s.selected_commit_file.as_deref() == Some(cf.path.as_str());
                let (st_bg, st_fg) = match cf.status_code.as_str() {
                    "A" => (t.diff_add_bg, t.diff_add_text),
                    "D" => (t.diff_del_bg, t.diff_del_text),
                    _ => (t.warn_bg, t.warning),
                };
                files_col = files_col.child(
                    row()
                        .key(format!("commit-file-{i}"))
                        .w_full()
                        .px(8.0)
                        .py(5.0)
                        .gap(6.0)
                        .justify_between()
                        .items_center()
                        .radius(t.radius_sm)
                        .fill(if active { c(t.bg_selected) } else { c(t.surface) })
                        .hover_fill(c(t.bg_hover))
                        .border(1.0, if active { c(t.accent) } else { c(t.border_muted) })
                        .cursor(Cursor::Pointer)
                        .on_press(move |s: &mut ForgeAppState| {
                            s.selected_commit_file = Some(f_owned.clone());
                            if let Ok(raw) = forge_core::git::get_commit_file_diff(
                                &s.repo_path,
                                &sha_owned,
                                &f_owned,
                                None,
                                s.ignore_whitespace,
                            ) {
                                s.commit_file_diff = crate::state::parse_unified_diff(&raw);
                            }
                        })
                        .child(text(cf.path.clone()).font(type_::BODY).color(c(t.text)).grow(1.0))
                        .child(badge_pill(cf.status_code.clone(), st_bg, st_fg, t.border_muted, t)),
                );
            }
        }

        let mut diff_preview = col()
            .grow(1.0)
            .gap(1.0)
            .min_h(0.0)
            .radius(t.radius_sm)
            .fill(c(t.bg_input))
            .border(1.0, c(t.border_muted))
            .scroll(ScrollSpec::default());
        for (i, dl) in s.commit_file_diff.iter().take(240).enumerate() {
            let (bg, fg) = match dl.kind {
                crate::state::DiffLineKind::Added => (c(t.diff_add_bg), c(t.diff_add_text)),
                crate::state::DiffLineKind::Removed => (c(t.diff_del_bg), c(t.diff_del_text)),
                crate::state::DiffLineKind::Header => (c(t.diff_meta_bg), c(t.diff_meta_text)),
                crate::state::DiffLineKind::Context => (c(t.surface), c(t.text)),
            };
            diff_preview = diff_preview.child(
                el().key(format!("cdiff-{i}"))
                    .w_full()
                    .px(6.0)
                    .py(1.0)
                    .fill(bg)
                    .child(text(dl.content.clone()).font(type_::LABEL).color(fg)),
            );
        }

        let summary_title = s
            .commit_detail
            .as_ref()
            .map(|d| format!("{} — {}", d.short_sha, d.summary))
            .unwrap_or_else(|| sha.clone());

        let mut meta_row = row().w_full().flex_wrap().gap(8.0).items_center();
        if let Some(d) = &s.commit_detail {
            meta_row = meta_row
                .child(text(format!("{} <{}>", d.author, d.author_email)).font(type_::LABEL).color(c(t.text_secondary)))
                .child(text(d.date.clone()).font(type_::LABEL).color(c(t.text_muted)));
        }
        if let Some(hist_row) = s.commits.iter().find(|c| &c.info.sha == sha) {
            for (pi, psha) in hist_row.info.parents.iter().enumerate() {
                let p_owned = psha.clone();
                let short_p: String = psha.chars().take(7).collect();
                meta_row = meta_row.child(
                    el().key(format!("parent-sha-{pi}"))
                        .px(6.0)
                        .py(2.0)
                        .radius(t.radius_sm)
                        .fill(c(t.surface))
                        .hover_fill(c(t.bg_selected))
                        .border(1.0, c(t.border_muted))
                        .cursor(Cursor::Pointer)
                        .on_press(move |s: &mut ForgeAppState| s.select_commit(&p_owned))
                        .child(text(format!("parent {short_p}")).font(type_::LABEL).color(c(t.text_accent))),
                );
            }
        }

        let sha_copy = sha.clone();
        let sha_ai = sha.clone();
        let summary_ai = s
            .commit_detail
            .as_ref()
            .map(|d| d.summary.clone())
            .unwrap_or_default();

        let detail_resizer = el()
            .key("history-detail-resizer")
            .w_full()
            .h(7.0)
            .center()
            .fill(c(t.bg_sidebar))
            .hover_fill(c(t.accent_soft))
            .border_sides([t.panel_border_width, 0.0, 0.0, 0.0], c(t.border))
            .cursor(Cursor::ResizeRow)
            .on_drag(|s: &mut ForgeAppState, drag: &mut Drag, _tx: &mut Tx| {
                match drag.phase {
                    Phase::Down => drag.data = s.history_detail_pct,
                    Phase::Move => {
                        let total_h = (s.window_size[1] - 120.0).max(260.0);
                        s.history_detail_pct = (drag.data - drag.dy / total_h).clamp(0.20, 0.72);
                    }
                    Phase::Up => {
                        if !drag.cancelled() {
                            s.persist_prefs();
                        } else {
                            s.history_detail_pct = drag.data;
                        }
                    }
                }
            })
            .child(el().w(44.0).h(2.0).radius(t.radius_pill).fill(c(t.border_muted)));

        let files_resizer = el()
            .key("history-files-resizer")
            .w(7.0)
            .h_full()
            .center()
            .hover_fill(c(t.accent_soft))
            .cursor(Cursor::ResizeColumn)
            .on_drag(|s: &mut ForgeAppState, drag: &mut Drag, _tx: &mut Tx| {
                match drag.phase {
                    Phase::Down => drag.data = s.history_files_w,
                    Phase::Move => {
                        s.history_files_w = (drag.data + drag.dx).clamp(160.0, 460.0);
                    }
                    Phase::Up => {
                        if !drag.cancelled() {
                            s.persist_prefs();
                        } else {
                            s.history_files_w = drag.data;
                        }
                    }
                }
            })
            .child(el().w(2.0).h(32.0).radius(t.radius_pill).fill(c(t.border_muted)));

        let mut detail_panel = col()
            .key("history-detail-panel")
            .w_full()
            .grow(s.history_detail_pct.clamp(0.20, 0.72))
            .min_h(160.0)
            .padding(10.0)
            .gap(8.0)
            .fill(c(t.bg_sidebar))
            .child(
                row()
                    .w_full()
                    .justify_between()
                    .items_center()
                    .gap(8.0)
                    .child(text(summary_title).font(type_::TITLE).color(c(t.text)).grow(1.0))
                    .child(
                        row()
                            .gap(6.0)
                            .items_center()
                            .child(
                                icon_btn("commit-copy-sha-btn", Icon::Copy, "Copy commit SHA", false, false, t)
                                    .on_press(move |s: &mut ForgeAppState| {
                                        s.set_status(format!("SHA: {sha_copy}"), false);
                                    }),
                            )
                            .child(
                                secondary_btn(
                                    "commit-ai-explain-btn",
                                    format!("✦ {}", s.i18n.t(s.locale, "ai.explainCommitBtn")),
                                    t,
                                )
                                .on_press(move |s: &mut ForgeAppState| {
                                    s.ai_task = "explain_commit".into();
                                    s.ai_response.clear();
                                    set_text_edit(
                                        &mut s.modal_input_1_edit,
                                        &format!("Explain commit {}: {summary_ai}", &sha_ai[..7.min(sha_ai.len())]),
                                    );
                                    s.active_modal = Some(ModalKind::AiAssistant);
                                }),
                            )
                            .child(
                                icon_btn("close-commit-detail-btn", Icon::Close, "Close commit detail", false, false, t)
                                    .on_press(|s: &mut ForgeAppState| {
                                        s.selected_commit_sha = None;
                                        s.commit_detail = None;
                                    }),
                            ),
                    ),
            )
            .child(meta_row);

        if let Some(d) = &s.commit_detail {
            if !d.description.trim().is_empty() {
                detail_panel = detail_panel.child(
                    el().w_full()
                        .padding(6.0)
                        .radius(t.radius_sm)
                        .fill(c(t.surface))
                        .border(1.0, c(t.border_muted))
                        .child(text(d.description.trim().to_string()).font(type_::LABEL).color(c(t.text_secondary))),
                );
            }
        }

        detail_panel = detail_panel.child(
            row()
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .gap(0.0)
                .child(files_col)
                .child(files_resizer)
                .child(diff_preview),
        );

        root = root.child(detail_resizer).child(detail_panel);
    }

    root
}
