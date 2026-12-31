use crate::components::commit_graph::{
    compute_graph_col_width, lane_color_rgba, render_commit_graph_cell,
};
use crate::components::context_menu::{open_commit_context_menu, open_tag_context_menu};
use crate::components::dropdown::dropdown_trigger_icon_capped;
use crate::components::icons::{icon, Icon};
use crate::components::image_diff::render_image_diff;
use crate::components::{
    badge_pill, commit_avatar_badge, control_btn, danger_btn, file_status_badge,
    forge_text_input, graph_ref_badge_capped, icon_btn, icon_chip, input_box, secondary_btn,
    secondary_btn_icon,
};
use crate::platform::primary_modifier_label;
use crate::state::{c, ConfirmAction, DiffLineKind, DiffMode, DropdownId, ForgeAppState, ModalKind};
use crate::utils::{current_unix_minute, format_commit_date, set_text_edit, split_dir_and_file};
use crate::views::diff::render_syntax_line;
use forge_core::git::rich_diff::{detect_language, SyntaxLanguage};
use forge_theme::ForgeTokens;
use rune::tok::type_;
use rune::{col, el, row, text, Cursor, Drag, El, Phase, PointerPress, ScrollSpec, Tx};

pub fn history_view(s: &ForgeAppState, win_size: (f32, f32), t: ForgeTokens) -> El {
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
        s.i18n.t_with(s.locale, "uiText.tagFilterActive", &[("tag", tag)])
    } else {
        let cnt_s = s.tags.len().to_string();
        let base = s.i18n.t_with(s.locale, "uiText.tagFilterCount", &[("count", &cnt_s)]);
        let unpushed = s.effective_unpushed_tag_count();
        if unpushed > 0 {
            format!("{base} · ↑{unpushed}")
        } else {
            base
        }
    };

    let search_query = s.history_search_edit.text.trim().to_ascii_lowercase();
    let is_id = matches!(s.locale, forge_i18n::Locale::Id);
    let time_bucket = if s.history_date_relative {
        current_unix_minute()
    } else {
        0
    };
    let win_w = win_size.0;
    let show_changes_col = s.history_show_changes && win_w >= 960.0;
    let show_date_col = s.history_show_date && win_w >= 740.0;
    let show_author_col = s.history_show_author && win_w >= 540.0;
    let show_sha_col = s.history_show_sha && win_w >= 460.0;
    let max_graph_lanes = s
        .commits
        .iter()
        .map(|c| c.graph.max_lanes)
        .max()
        .unwrap_or(1)
        .clamp(1, 8);
    let graph_col_w = compute_graph_col_width(max_graph_lanes, win_w);
    let search_box_w = if win_w < 720.0 {
        (win_w - 48.0).clamp(180.0, 260.0)
    } else {
        260.0
    };

    let mut search_inner = row()
        .w_full()
        .min_w(0.0)
        .justify_between()
        .items_center()
        .pl(8.0)
        .gap(4.0)
        .child(icon(Icon::Search, 12.0, t.text_muted))
        .child(
            forge_text_input(
                &s.history_search_edit,
                "history-search-input",
                s.i18n.t(s.locale, "app.historySidebar.filterPlaceholder"),
                12.0,
                t,
            )
            .on_edit(|s: &mut ForgeAppState| &mut s.history_search_edit)
            .grow(1.0),
        );
    if !s.history_search_edit.text.is_empty() {
        search_inner = search_inner.child(
            el().key("history-search-clear")
                .px(6.0)
                .cursor(Cursor::Pointer)
                .on_press(|s: &mut ForgeAppState| set_text_edit(&mut s.history_search_edit, ""))
                .child(icon(Icon::Close, 11.0, t.text_muted)),
        );
    } else {
        search_inner = search_inner.child(
            el().pr(6.0).child(badge_pill(
                format!("{}+F", primary_modifier_label()),
                t.bg_subtle,
                t.text_muted,
                t.border_muted,
                t,
            )),
        );
    }

    let toolbar = row()
        .key("history-toolbar")
        .w_full()
        .min_w(0.0)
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
                .min_w(0.0)
                .flex_wrap()
                .gap(8.0)
                .items_center()
                .child(dropdown_trigger_icon_capped(
                    "history-branch-filter-dd",
                    DropdownId::HistoryBranchFilter,
                    Icon::Branch,
                    &branch_label,
                    210.0,
                    s.open_dropdown == Some(DropdownId::HistoryBranchFilter),
                    t,
                    |s| s.toggle_dropdown(DropdownId::HistoryBranchFilter),
                ))
                .child(dropdown_trigger_icon_capped(
                    "history-tag-filter-dd",
                    DropdownId::HistoryTagFilter,
                    Icon::Tag,
                    &tag_label,
                    180.0,
                    s.open_dropdown == Some(DropdownId::HistoryTagFilter),
                    t,
                    |s| s.toggle_dropdown(DropdownId::HistoryTagFilter),
                ))
                .child(input_box(search_inner, false, t).w(search_box_w)),
        )
        .child(
            row()
                .flex_wrap()
                .gap(6.0)
                .items_center()
                .child(
                    secondary_btn_icon(
                        "history-create-tag-btn",
                        Icon::Plus,
                        s.i18n.t(s.locale, "history.createTagBtn"),
                        t,
                    )
                    .on_press(|s: &mut ForgeAppState| s.open_create_tag_modal(None)),
                )
                .child(
                    secondary_btn_icon(
                        "history-rebase-btn",
                        Icon::Branch,
                        s.i18n.t(s.locale, "app.historySidebar.interactiveRebase"),
                        t,
                    )
                    .on_press(|s: &mut ForgeAppState| s.open_interactive_rebase_modal()),
                )
                .child(
                    secondary_btn_icon(
                        "history-compare-btn",
                        Icon::GitCompare,
                        s.i18n.t(s.locale, "history.compareBtn"),
                        t,
                    )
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

    let col_order: Vec<&str> = if s.history_column_order.is_empty() {
        vec!["graph", "commit", "changes", "author", "date", "sha"]
    } else {
        s.history_column_order.iter().map(|k| k.as_str()).collect()
    };
    let col_order_key = crate::state::history_col_order_key(&col_order);

    let mut table_header = row()
        .w_full()
        .min_w(0.0)
        .px(10.0)
        .py(6.0)
        .gap(10.0)
        .items_center()
        .fill(c(t.surface))
        .border_sides([0.0, 0.0, 1.0, 0.0], c(t.border));

    for col_id in &col_order {
        match *col_id {
            "graph" => {
                table_header = table_header.child(
                    el().w(graph_col_w).shrink().clip_soft(0.0).child(
                        text(s.i18n.t(s.locale, "history.colGraph").to_uppercase())
                            .font(type_::LABEL)
                            .color(c(t.text_muted)),
                    ),
                );
            }
            "commit" => {
                table_header = table_header.child(
                    el().grow(1.0).min_w(0.0).shrink().child(
                        text(s.i18n.t(s.locale, "history.colCommit"))
                            .font(type_::LABEL)
                            .color(c(t.text_muted)),
                    ),
                );
            }
            "changes" if show_changes_col => {
                table_header = table_header.child(
                    el().w(120.0).min_w(0.0).shrink_by(0.0).clip_soft(0.0).child(
                        text(s.i18n.t(s.locale, "history.colChanges"))
                            .font(type_::LABEL)
                            .color(c(t.text_muted)),
                    ),
                );
            }
            "author" if show_author_col => {
                table_header = table_header.child(
                    el().w(130.0).min_w(0.0).shrink_by(0.0).clip_soft(0.0).child(
                        text(s.i18n.t(s.locale, "history.colAuthor"))
                            .font(type_::LABEL)
                            .color(c(t.text_muted)),
                    ),
                );
            }
            "sha" if show_sha_col => {
                table_header = table_header.child(
                    el().w(112.0).min_w(0.0).shrink_by(0.0).clip_soft(0.0).child(
                        text(s.i18n.t(s.locale, "history.colSha"))
                            .font(type_::LABEL)
                            .color(c(t.text_muted)),
                    ),
                );
            }
            "date" if show_date_col => {
                table_header = table_header.child(
                    el().w(110.0).min_w(0.0).shrink_by(0.0).clip_soft(0.0).child(
                        text(s.i18n.t(s.locale, "history.colDateTime"))
                            .font(type_::LABEL)
                            .color(c(t.text_muted)),
                    ),
                );
            }
            _ => {}
        }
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
            .help(s.i18n.t(s.locale, "app.tooltip.colSettings"))
            .on_drawn_layout(|s: &mut ForgeAppState, rect| {
                s.set_dropdown_anchor(DropdownId::HistoryColSettings, rect);
            })
            .on_press(|s: &mut ForgeAppState| s.toggle_dropdown(DropdownId::HistoryColSettings))
            .child(icon(Icon::Sliders, 13.0, t.text)),
    );

    let row_h = s.row_density.row_height();
    let col_order_owned: Vec<String> = col_order.iter().map(|s| (*s).to_string()).collect();

    let build_commit_row = move |s: &ForgeAppState, idx: usize| -> El {
        let item = &s.commits[idx];
        let info = &item.info;
        let sha_select = info.sha.clone();
        let sha_ctx = info.sha.clone();
        let short_ctx = info.short_sha.clone();
        let pushed_ctx = info.is_pushed;
        let is_selected = s.selected_commit_sha.as_deref() == Some(info.sha.as_str());
        let is_head = idx == 0 || info.refs.iter().any(|r| r.is_current);

        let lane_rgba = lane_color_rgba(item.graph.color_index);
        let mut commit_cell = row()
            .key(format!("history-commit-cell-{idx}"))
            .grow(1.0)
            .h_full()
            .min_w(0.0)
            .shrink()
            .gap(5.0)
            .items_center();
        let max_visible_badges = if win_w < 680.0 { 1 } else { 2 };
        if !info.refs.is_empty() {
            let total_refs = info.refs.len();
            for (bi, rf) in info.refs.iter().take(max_visible_badges).enumerate() {
                let label = if rf.is_current {
                    format!("HEAD → {}", rf.name)
                } else {
                    rf.name.clone()
                };
                let mut badge = graph_ref_badge_capped(
                    label,
                    &rf.kind,
                    rf.is_current,
                    lane_rgba,
                    150.0,
                    t,
                )
                .key(format!("history-ref-badge-{idx}-{bi}"));
                if rf.kind == "tag" {
                    let tg_ctx = rf.name.clone();
                    badge = badge.cursor(Cursor::Pointer).on_secondary_press(
                        move |s: &mut ForgeAppState, p: PointerPress, _tx| {
                            open_tag_context_menu(s, &tg_ctx, p.x, p.y);
                        },
                    );
                }
                commit_cell = commit_cell.child(badge);
            }
            if total_refs > max_visible_badges {
                commit_cell = commit_cell.child(crate::components::round_pill(
                    format!("+{}", total_refs - max_visible_badges),
                    t.bg_subtle,
                    t.text_muted,
                    t,
                ));
            }
        } else if !info.tags.is_empty() {
            let total_tags = info.tags.len();
            for (bi, tg) in info.tags.iter().take(max_visible_badges).enumerate() {
                let tg_ctx = tg.clone();
                commit_cell = commit_cell.child(
                    graph_ref_badge_capped(tg.clone(), "tag", false, lane_rgba, 150.0, t)
                        .key(format!("history-ref-badge-{idx}-{bi}"))
                        .cursor(Cursor::Pointer)
                        .on_secondary_press(move |s: &mut ForgeAppState, p: PointerPress, _tx| {
                            open_tag_context_menu(s, &tg_ctx, p.x, p.y);
                        }),
                );
            }
            if total_tags > max_visible_badges {
                commit_cell = commit_cell.child(crate::components::round_pill(
                    format!("+{}", total_tags - max_visible_badges),
                    t.bg_subtle,
                    t.text_muted,
                    t,
                ));
            }
        }
        commit_cell = commit_cell.child(
            text(info.summary.clone())
                .key(format!("history-summary-{idx}"))
                .font(type_::BODY)
                .color(c(t.text))
                .min_w(0.0)
                .grow(1.0)
                .shrink()
                .truncate()
                .help_when_truncated(info.summary.clone()),
        );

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
            .min_w(0.0)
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
            });

        let mut graph_slot = Some(
            el().key(format!("history-graph-cell-{idx}"))
                .w(graph_col_w)
                .h(row_h)
                .shrink()
                .clip_soft(0.0)
                .child(render_commit_graph_cell(
                    &item.graph,
                    &info.author,
                    s.resolve_commit_avatar(info),
                    is_head,
                    row_h,
                    graph_col_w,
                    max_graph_lanes,
                    t,
                )),
        );
        let mut commit_slot = Some(commit_cell);
        for col_id in &col_order_owned {
            match col_id.as_str() {
                "graph" => {
                    if let Some(el_g) = graph_slot.take() {
                        r = r.child(el_g);
                    }
                }
                "commit" => {
                    if let Some(el_c) = commit_slot.take() {
                        r = r.child(el_c);
                    }
                }
                "changes" if show_changes_col => {
                    let mut stats_row = row().w(120.0).min_w(0.0).shrink_by(0.0).clip_soft(0.0).gap(4.0).items_center();
                    if let Some(fc) = info.files_changed {
                        stats_row = stats_row.child(
                            row()
                                .shrink_by(0.0)
                                .gap(2.0)
                                .items_center()
                                .child(text(format!("{fc}")).font(type_::LABEL).color(c(t.text_muted)))
                                .child(icon(Icon::File, 10.0, t.text_muted)),
                        );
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
                "author" if show_author_col => {
                    r = r.child(
                        el().w(130.0)
                            .min_w(0.0)
                            .shrink_by(0.0)
                            .clip_soft(0.0)
                            .child(
                                text(info.author.clone())
                                    .font(type_::BODY)
                                    .color(c(t.text_secondary))
                                    .min_w(0.0)
                                    .shrink()
                                    .truncate()
                                    .help_when_truncated(info.author.clone()),
                            ),
                    );
                }
                "sha" if show_sha_col => {
                    let mut sha_row = row().w(112.0).min_w(0.0).shrink_by(0.0).clip_soft(0.0).gap(4.0).items_center().justify_end();
                    let push_indicator = if info.is_pushed {
                        el().key(format!("pushed-badge-{idx}"))
                            .size(16.0, 16.0)
                            .shrink_by(0.0)
                            .center()
                            .radius(t.radius_sm)
                            .fill(c(t.diff_add_bg))
                            .border(1.0, c(t.border_muted))
                            .help(s.i18n.t(s.locale, "history.pushedTitle"))
                            .child(icon(Icon::CloudCheck, 10.0, t.diff_add_text))
                    } else {
                        el().key(format!("unpushed-badge-{idx}"))
                            .size(16.0, 16.0)
                            .shrink_by(0.0)
                            .center()
                            .radius(t.radius_sm)
                            .fill(c(t.warn_bg))
                            .border(1.0, c(t.warn_border))
                            .help(s.i18n.t(s.locale, "history.localTitle"))
                            .child(icon(Icon::Upload, 10.0, t.warning))
                    };
                    sha_row = sha_row.child(push_indicator);
                    if let Some(ci) = s.check_runs_map.get(&info.sha) {
                        let ci_color = match ci.conclusion.as_deref() {
                            Some("success") => t.diff_add_text,
                            Some("failure" | "timed_out") => t.deleted,
                            _ => t.warning,
                        };
                        let ci_url = ci.html_url.clone().or_else(|| {
                            s.hosting_web_url
                                .as_ref()
                                .map(|base| format!("{base}/commit/{}/checks", info.sha))
                        });
                        let mut ci_el = el()
                            .key(format!("ci-badge-{idx}"))
                            .size(16.0, 16.0)
                            .shrink_by(0.0)
                            .center()
                            .radius(t.radius_sm)
                            .child(icon(Icon::Actions, 11.0, ci_color));
                        if let Some(url) = ci_url {
                            ci_el = ci_el.cursor(Cursor::Pointer).on_press(move |_s: &mut ForgeAppState| {
                                let _ = crate::platform::open_external(&url);
                            });
                        }
                        sha_row = sha_row.child(ci_el);
                    }
                    sha_row = sha_row.child(text(info.short_sha.clone()).font(type_::BODY).color(c(t.text_accent)).shrink_by(0.0));
                    r = r.child(sha_row);
                }
                "date" if show_date_col => {
                    let date_str = format_commit_date(&info.date, s.history_date_relative, is_id);
                    r = r.child(
                        el().w(110.0)
                            .min_w(0.0)
                            .shrink_by(0.0)
                            .clip_soft(0.0)
                            .child(
                                text(date_str)
                                    .font(type_::LABEL)
                                    .color(c(t.text_muted))
                                    .min_w(0.0)
                                    .shrink()
                                    .truncate(),
                            ),
                    );
                }
                _ => {}
            }
        }
        r.child(el().w(26.0))
    };

    let can_virtualize = search_query.is_empty() && s.history_selected_tag.is_none() && !s.commits.is_empty();
    let list_body = if can_virtualize {
        let mut container = col().w_full().gap(0.0).child(
            col()
                .key("history-virtual-rows")
                .w_full()
                .growth(rune::GrowthSpec::default())
                .virtual_rows(
                    s.commits.len(),
                    row_h,
                    |_s: &ForgeAppState, i| std::borrow::Cow::Owned(format!("commit-row-{i}")),
                    move |s: &ForgeAppState, i| {
                        let sel = s.selected_commit_sha.as_deref() == Some(s.commits[i].info.sha.as_str());
                        rune::memo(
                            format!("commit-row-{i}"),
                            (
                                (
                                    s.commits[i].info.sha.clone(),
                                    s.commits_revision,
                                    s.commit_avatars_revision,
                                    sel,
                                    s.row_density as u8,
                                ),
                                (
                                    s.history_show_author,
                                    s.history_show_date,
                                    s.history_show_sha,
                                    s.history_show_changes,
                                    s.history_date_relative,
                                    time_bucket,
                                    col_order_key.clone(),
                                ),
                                (
                                    win_w.to_bits(),
                                    graph_col_w.to_bits(),
                                    max_graph_lanes,
                                    s.skin as u8,
                                    s.theme_mode as u8,
                                    s.locale as u8,
                                ),
                            ),
                            || build_commit_row(s, i),
                        )
                    },
                ),
        );
        if s.commits.len() >= s.history_limit {
            container = container.child(
                el().w_full().padding(10.0).center().child(
                    secondary_btn("history-load-more-btn", s.i18n.t(s.locale, "history.loadMoreCommits"), t)
                        .on_press(|s: &mut ForgeAppState| {
                            s.history_limit += 100;
                            s.refresh_repo();
                        }),
                ),
            );
        }
        container
    } else {
        let memo_key = (
            (
                s.commits_revision,
                s.commit_avatars_revision,
                s.row_density as u8,
                win_w.to_bits(),
                graph_col_w.to_bits(),
                max_graph_lanes,
            ),
            (
                search_query.clone(),
                s.history_selected_tag.clone(),
                s.selected_commit_sha.clone(),
            ),
            (
                s.history_show_author,
                s.history_show_date,
                s.history_show_sha,
                s.history_show_changes,
                s.history_date_relative,
                time_bucket,
                col_order_key.clone(),
            ),
            (s.skin as u8, s.theme_mode as u8, s.locale as u8),
        );
        rune::memo("history-filtered-rows", memo_key, || {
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
                        || info.sha.to_ascii_lowercase().contains(&search_query)
                        || info.refs.iter().any(|rf| rf.name.to_ascii_lowercase().contains(&search_query))
                        || info.tags.iter().any(|tg| tg.to_ascii_lowercase().contains(&search_query));
                    if !hit {
                        continue;
                    }
                }
                matched_rows += 1;
                rows_col = rows_col.child(build_commit_row(s, idx));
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
                        secondary_btn("history-load-more-btn", s.i18n.t(s.locale, "history.loadMoreCommits"), t)
                            .on_press(|s: &mut ForgeAppState| {
                                s.history_limit += 100;
                                s.refresh_repo();
                            }),
                    ),
                );
            }
            rows_col
        })
    };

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
                .child(list_body),
        );

    // Collapsible & resizable Commit Detail panel (Esc closes)
    if let Some(sha) = &s.selected_commit_sha {
        let compact_w = win_w < 680.0;
        let stack_detail = compact_w || s.history_files_stacked;
        let files_w = s.history_files_w.clamp(150.0, (win_w * 0.45).max(160.0));
        let files_h = s.history_files_h.clamp(56.0, (win_size.1 * 0.22).clamp(88.0, 180.0));

        let files_count = s.commit_detail.as_ref().map(|d| d.files.len()).unwrap_or(0);
        let mut files_header = row()
            .w_full()
            .min_w(0.0)
            .px(8.0)
            .py(5.0)
            .justify_between()
            .items_center()
            .fill(c(t.surface))
            .border_sides([0.0, 0.0, 1.0, 0.0], c(t.border_muted))
            .child(
                text(s.i18n.t_with(
                    s.locale,
                    "history.changedFilesHeader",
                    &[("count", &files_count.to_string())],
                ))
                .font(type_::LABEL)
                .color(c(t.text_muted)),
            );
        if !compact_w {
            files_header = files_header.child(
                secondary_btn(
                    "history-files-layout-btn",
                    s.i18n.t(
                        s.locale,
                        if s.history_files_stacked {
                            "history.layoutHorizontalLabel"
                        } else {
                            "history.layoutVerticalLabel"
                        },
                    ),
                    t,
                )
                .on_press(|s: &mut ForgeAppState| {
                    s.history_files_stacked = !s.history_files_stacked;
                    s.persist_prefs();
                }),
            );
        }

        let mut files_list = col()
            .w_full()
            .min_w(0.0)
            .grow(1.0)
            .min_h(0.0)
            .padding(4.0)
            .gap(4.0)
            .scroll(ScrollSpec::default());

        if let Some(detail) = &s.commit_detail {
            if detail.files.is_empty() {
                files_list = files_list.child(
                    el().w_full().padding(14.0).center().child(
                        text(s.i18n.t(s.locale, "history.noChangedFiles"))
                            .font(type_::LABEL)
                            .color(c(t.text_muted)),
                    ),
                );
            } else {
                for (i, cf) in detail.files.iter().enumerate() {
                    let f_owned = cf.path.clone();
                    let sha_owned = sha.clone();
                    let active = s.selected_commit_file.as_deref() == Some(cf.path.as_str());
                    let (dir_p, file_p) = split_dir_and_file(&cf.path);
                    files_list = files_list.child(
                        row()
                            .key(format!("commit-file-{i}"))
                            .w_full()
                            .min_w(0.0)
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
                                s.select_commit_file(&sha_owned, &f_owned);
                            })
                            .child(
                                row()
                                    .min_w(0.0)
                                    .grow(1.0)
                                    .shrink()
                                    .clip_soft(0.0)
                                    .gap(0.0)
                                    .items_center()
                                    .child(text(dir_p.to_string()).font(type_::LABEL).color(c(t.text_muted)).min_w(0.0).shrink().truncate())
                                    .child(text(file_p.to_string()).font(type_::BODY).color(c(t.text)).min_w(0.0).shrink().truncate()),
                            )
                            .child({
                                let mut file_stats = row().shrink_by(0.0).gap(3.0).items_center();
                                if let Some(ins) = cf.insertions {
                                    if ins > 0 {
                                        file_stats = file_stats.child(
                                            badge_pill(format!("+{ins}"), t.diff_add_bg, t.diff_add_text, t.border_muted, t)
                                                .key(format!("commit-file-add-{i}"))
                                                .shrink_by(0.0),
                                        );
                                    }
                                }
                                if let Some(del) = cf.deletions {
                                    if del > 0 {
                                        file_stats = file_stats.child(
                                            badge_pill(format!("-{del}"), t.diff_del_bg, t.diff_del_text, t.border_muted, t)
                                                .key(format!("commit-file-del-{i}"))
                                                .shrink_by(0.0),
                                        );
                                    }
                                }
                                file_stats.child(file_status_badge(&cf.status_code, false, t))
                            }),
                    );
                }
            }
        }

        let mut files_col = col()
            .key("history-files-pane")
            .min_w(0.0)
            .min_h(0.0)
            .radius(t.radius_sm)
            .fill(c(t.surface))
            .border(1.0, c(t.border_muted))
            .clip_soft(0.0)
            .child(files_header)
            .child(files_list);
        if stack_detail {
            files_col = files_col.w_full().h(files_h);
        } else {
            files_col = files_col.w(files_w).h_full();
        }

        let selected_cf_path = s.selected_commit_file.clone();
        let sha_ws = sha.clone();
        let is_svg_commit = selected_cf_path
            .as_deref()
            .is_some_and(|p| p.to_ascii_lowercase().ends_with(".svg"));
        let show_commit_image =
            s.commit_is_image_diff && (!is_svg_commit || !s.commit_svg_code_mode);
        let lang = selected_cf_path
            .as_deref()
            .map(detect_language)
            .unwrap_or(SyntaxLanguage::PlainText);

        let mut diff_toolbar = row()
            .w_full()
            .min_w(0.0)
            .flex_wrap()
            .px(8.0)
            .py(5.0)
            .gap(6.0)
            .justify_between()
            .items_center()
            .fill(c(t.surface))
            .border_sides([0.0, 0.0, 1.0, 0.0], c(t.border_muted))
            .child(
                text(
                    selected_cf_path
                        .as_deref()
                        .unwrap_or_else(|| s.i18n.t(s.locale, "diff.noFileSelected")),
                )
                .font(type_::LABEL)
                .color(c(t.text))
                .min_w(0.0)
                .grow(1.0)
                .shrink()
                .truncate_middle(),
            );

        let mut diff_ctrls = row().flex_wrap().gap(4.0).items_center();
        if is_svg_commit {
            diff_ctrls = diff_ctrls
                .child(
                    control_btn(
                        "cdiff-svg-visual",
                        s.i18n.t(s.locale, "diff.svgVisualToggle"),
                        !s.commit_svg_code_mode,
                        t,
                    )
                    .on_press(|s: &mut ForgeAppState| s.commit_svg_code_mode = false),
                )
                .child(
                    control_btn(
                        "cdiff-svg-code",
                        s.i18n.t(s.locale, "diff.svgCodeToggle"),
                        s.commit_svg_code_mode,
                        t,
                    )
                    .on_press(|s: &mut ForgeAppState| s.commit_svg_code_mode = true),
                );
        }
        if !show_commit_image {
            diff_ctrls = diff_ctrls
                .child(
                    control_btn(
                        "cdiff-mode-unified",
                        s.i18n.t(s.locale, "diff.unified"),
                        s.diff_mode == DiffMode::Unified,
                        t,
                    )
                    .on_press(|s: &mut ForgeAppState| s.diff_mode = DiffMode::Unified),
                )
                .child(
                    control_btn(
                        "cdiff-mode-split",
                        s.i18n.t(s.locale, "diff.split"),
                        s.diff_mode == DiffMode::SideBySide,
                        t,
                    )
                    .on_press(|s: &mut ForgeAppState| s.diff_mode = DiffMode::SideBySide),
                )
                .child(
                    control_btn("cdiff-wrap-btn", s.i18n.t(s.locale, "diff.wrap"), s.diff_wrap, t)
                        .on_press(|s: &mut ForgeAppState| s.diff_wrap = !s.diff_wrap),
                )
                .child(
                    control_btn(
                        "cdiff-ws-btn",
                        if s.ignore_whitespace {
                            s.i18n.t(s.locale, "diff.wsIgnored")
                        } else {
                            s.i18n.t(s.locale, "diff.ignoreWs")
                        },
                        s.ignore_whitespace,
                        t,
                    )
                    .on_press(move |s: &mut ForgeAppState| {
                        s.ignore_whitespace = !s.ignore_whitespace;
                        if let Some(fp) = s.selected_commit_file.clone() {
                            s.select_commit_file(&sha_ws, &fp);
                        }
                    }),
                );
        }
        if let Some(fp) = selected_cf_path.clone() {
            let fp_cp = fp.clone();
            let fp_ed = fp;
            let ed_status = s.external_editor_status(true);
            let mut open_btn = icon_btn(
                "cdiff-open-editor-btn",
                Icon::Code,
                &ed_status.tooltip,
                false,
                !ed_status.is_ready,
                t,
            );
            if ed_status.is_ready {
                open_btn = open_btn.on_press(move |s: &mut ForgeAppState| {
                    let full = std::path::Path::new(&s.repo_path).join(&fp_ed);
                    let ed = s.prefs.external_editor.trim().to_string();
                    let ed_opt = if ed.is_empty() || ed == "system" { None } else { Some(ed.as_str()) };
                    if let Err(e) = forge_core::system::open_in_editor(&full.to_string_lossy(), ed_opt) {
                        s.set_status(e, true);
                    }
                });
            }
            diff_ctrls = diff_ctrls
                .child(
                    icon_btn(
                        "cdiff-copy-path-btn",
                        Icon::Copy,
                        s.i18n.t(s.locale, "app.tooltip.copyFilePath"),
                        false,
                        false,
                        t,
                    )
                    .on_press(move |s: &mut ForgeAppState, tx: &mut Tx| {
                        tx.copy(fp_cp.clone());
                        let msg = s.i18n.t_with(s.locale, "statusMsg.copiedPath", &[("path", &fp_cp)]);
                        s.set_status(msg, false);
                    }),
                )
                .child(open_btn);
        }
        diff_toolbar = diff_toolbar.child(diff_ctrls);

        let diff_lines_col = if show_commit_image {
            render_image_diff(
                "cdiff",
                s,
                s.commit_image_old.as_ref(),
                s.commit_image_new.as_ref(),
                true,
                t,
            )
        } else if s.commit_file_diff.is_empty() {
            el().w_full().padding(18.0).center().child(
                text(s.i18n.t(s.locale, "diff.emptyDiff"))
                    .font(type_::BODY)
                    .color(c(t.text_muted)),
            )
        } else if s.commit_file_diff.len() > 3000 && !s.commit_diff_full_loaded {
            let warn = s.i18n.t_with(
                s.locale,
                "diff.largeDiffWarning",
                &[("count", &s.commit_file_diff.len().to_string())],
            );
            el().key("cdiff-large-guard")
                .w_full()
                .padding(24.0)
                .center()
                .child(
                    col()
                        .gap(10.0)
                        .items_center()
                        .child(text(warn).font(type_::BODY).color(c(t.text)))
                        .child(
                            crate::components::primary_btn(
                                "cdiff-load-anyway-btn",
                                s.i18n.t(s.locale, "diff.loadAnywayBtn"),
                                false,
                                t,
                            )
                            .on_press(|s: &mut ForgeAppState| s.commit_diff_full_loaded = true),
                        ),
                )
        } else {
            let memo_key = (
                s.commit_diff_revision,
                sha.clone(),
                selected_cf_path.clone(),
                s.diff_mode as u8,
                s.diff_wrap,
                s.commit_diff_full_loaded,
                s.skin as u8,
                s.theme_mode as u8,
                s.locale as u8,
            );
            rune::memo("history-commit-diff-body", memo_key, || {
                let mut diff_lines_col = col().w_full().min_w(0.0).gap(1.0);
                if s.diff_mode == DiffMode::SideBySide {
                    let mut i = 0usize;
                    while i < s.commit_file_diff.len() {
                        let dl = &s.commit_file_diff[i];
                        match dl.kind {
                            DiffLineKind::Header => {
                                diff_lines_col = diff_lines_col.child(
                                    el().key(format!("cdiff-sbs-h-{i}"))
                                        .w_full()
                                        .min_w(0.0)
                                        .px(8.0)
                                        .py(3.0)
                                        .fill(c(t.diff_meta_bg))
                                        .child(
                                            text(dl.content.clone())
                                                .font(type_::LABEL)
                                                .color(c(t.diff_meta_text))
                                                .truncate(),
                                        ),
                                );
                                i += 1;
                            }
                            DiffLineKind::Context => {
                                let old_no = dl.old_line.map(|n| format!("{n:>4}")).unwrap_or_default();
                                let new_no = dl.new_line.map(|n| format!("{n:>4}")).unwrap_or_default();
                                let c_l = render_syntax_line(&dl.content, lang, t.text, s.diff_wrap, t);
                                let c_r = render_syntax_line(&dl.content, lang, t.text, s.diff_wrap, t);
                                let wl = if s.diff_wrap { el().min_w(0.0).grow(1.0).shrink().child(c_l) } else { c_l };
                                let wr = if s.diff_wrap { el().min_w(0.0).grow(1.0).shrink().child(c_r) } else { c_r };
                                diff_lines_col = diff_lines_col.child(
                                    row()
                                        .key(format!("cdiff-sbs-ctx-{i}"))
                                        .w_full()
                                        .min_w(0.0)
                                        .gap(2.0)
                                        .child(row().grow(1.0).min_w(0.0).px(6.0).py(1.5).gap(6.0).fill(c(t.surface)).child(text(old_no).font(type_::LABEL).color(c(t.text_muted))).child(wl))
                                        .child(row().grow(1.0).min_w(0.0).px(6.0).py(1.5).gap(6.0).fill(c(t.surface)).child(text(new_no).font(type_::LABEL).color(c(t.text_muted))).child(wr)),
                                );
                                i += 1;
                            }
                            DiffLineKind::Removed | DiffLineKind::Added => {
                                let mut dels = Vec::new();
                                while i < s.commit_file_diff.len() && s.commit_file_diff[i].kind == DiffLineKind::Removed {
                                    dels.push(&s.commit_file_diff[i]);
                                    i += 1;
                                }
                                let mut adds = Vec::new();
                                while i < s.commit_file_diff.len() && s.commit_file_diff[i].kind == DiffLineKind::Added {
                                    adds.push(&s.commit_file_diff[i]);
                                    i += 1;
                                }
                                let pairs = dels.len().max(adds.len());
                                for p_idx in 0..pairs {
                                    let lc = if let Some(d) = dels.get(p_idx) {
                                        let code = render_syntax_line(&d.content, lang, t.diff_del_text, s.diff_wrap, t);
                                        let cw = if s.diff_wrap { el().min_w(0.0).grow(1.0).shrink().child(code) } else { code };
                                        row().grow(1.0).min_w(0.0).px(6.0).py(1.5).gap(6.0).fill(c(t.diff_del_bg))
                                            .child(text(d.old_line.map(|n| format!("{n:>4}")).unwrap_or_default()).font(type_::LABEL).color(c(t.text_muted)))
                                            .child(text("-").font(type_::BODY).color(c(t.diff_del_text)))
                                            .child(cw)
                                    } else {
                                        row().grow(1.0).min_w(0.0).px(6.0).py(1.5).fill(c(t.bg_subtle)).child(text(" ").font(type_::BODY))
                                    };
                                    let rc = if let Some(a) = adds.get(p_idx) {
                                        let code = render_syntax_line(&a.content, lang, t.diff_add_text, s.diff_wrap, t);
                                        let cw = if s.diff_wrap { el().min_w(0.0).grow(1.0).shrink().child(code) } else { code };
                                        row().grow(1.0).min_w(0.0).px(6.0).py(1.5).gap(6.0).fill(c(t.diff_add_bg))
                                            .child(text(a.new_line.map(|n| format!("{n:>4}")).unwrap_or_default()).font(type_::LABEL).color(c(t.text_muted)))
                                            .child(text("+").font(type_::BODY).color(c(t.diff_add_text)))
                                            .child(cw)
                                    } else {
                                        row().grow(1.0).min_w(0.0).px(6.0).py(1.5).fill(c(t.bg_subtle)).child(text(" ").font(type_::BODY))
                                    };
                                    diff_lines_col = diff_lines_col.child(
                                        row().key(format!("cdiff-sbs-pair-{i}-{p_idx}")).w_full().min_w(0.0).gap(2.0).child(lc).child(rc),
                                    );
                                }
                            }
                        }
                    }
                } else {
                    for (i, dl) in s.commit_file_diff.iter().enumerate() {
                        if dl.kind == DiffLineKind::Header {
                            diff_lines_col = diff_lines_col.child(
                                el().key(format!("cdiff-{i}"))
                                    .w_full()
                                    .min_w(0.0)
                                    .px(8.0)
                                    .py(3.0)
                                    .fill(c(t.diff_meta_bg))
                                    .child(text(dl.content.clone()).font(type_::LABEL).color(c(t.diff_meta_text)).truncate()),
                            );
                            continue;
                        }
                        let (bg, fg, prefix) = match dl.kind {
                            DiffLineKind::Added => (c(t.diff_add_bg), t.diff_add_text, "+"),
                            DiffLineKind::Removed => (c(t.diff_del_bg), t.diff_del_text, "-"),
                            DiffLineKind::Context => (c(t.surface), t.text, " "),
                            DiffLineKind::Header => unreachable!(),
                        };
                        let old_no = dl.old_line.map(|n| format!("{n:>4}")).unwrap_or_else(|| "    ".into());
                        let new_no = dl.new_line.map(|n| format!("{n:>4}")).unwrap_or_else(|| "    ".into());
                        let code_el = render_syntax_line(&dl.content, lang, fg, s.diff_wrap, t);
                        let code_wrap = if s.diff_wrap {
                            el().min_w(0.0).grow(1.0).shrink().child(code_el)
                        } else {
                            code_el
                        };
                        diff_lines_col = diff_lines_col.child(
                            row()
                                .key(format!("cdiff-{i}"))
                                .w_full()
                                .min_w(0.0)
                                .px(6.0)
                                .py(1.5)
                                .gap(6.0)
                                .items_center()
                                .fill(bg)
                                .child(text(old_no).font(type_::LABEL).color(c(t.text_muted)))
                                .child(text(new_no).font(type_::LABEL).color(c(t.text_muted)))
                                .child(text(prefix).font(type_::BODY).color(c(fg)))
                                .child(code_wrap),
                        );
                    }
                }
                diff_lines_col
            })
        };

        let diff_scroll = if s.diff_wrap {
            col().w_full().min_w(0.0).grow(1.0).min_h(0.0).scroll(ScrollSpec::default())
        } else {
            col().w_full().min_w(0.0).grow(1.0).min_h(0.0).scroll_xy()
        }
        .child(diff_lines_col);

        let diff_preview = {
            let mut dp = col()
                .key("history-diff-preview")
                .grow(1.0)
                .min_w(0.0)
                .min_h(if stack_detail { 110.0 } else { 0.0 })
                .radius(t.radius_sm)
                .fill(c(t.bg_input))
                .border(1.0, c(t.border_muted))
                .clip_soft(0.0)
                .child(diff_toolbar)
                .child(diff_scroll);
            if stack_detail {
                dp = dp.w_full();
            } else {
                dp = dp.h_full();
            }
            dp
        };

        let detail_summary = s
            .commit_detail
            .as_ref()
            .map(|d| d.summary.clone())
            .unwrap_or_else(|| sha.clone());
        let detail_short_sha = s
            .commit_detail
            .as_ref()
            .map(|d| d.short_sha.clone())
            .unwrap_or_else(|| sha.chars().take(7).collect());

        let selected_hist = s
            .commits
            .iter()
            .enumerate()
            .find(|(_, c)| &c.info.sha == sha);

        let mut meta_row = row().w_full().min_w(0.0).flex_wrap().gap(8.0).items_center();
        if let Some(d) = &s.commit_detail {
            let detail_avatar_px = selected_hist.and_then(|(_, h)| s.resolve_commit_avatar(&h.info));
            let ring_col = selected_hist
                .map(|(_, h)| lane_color_rgba(h.graph.color_index))
                .unwrap_or(t.accent);
            meta_row = meta_row
                .child(commit_avatar_badge(&d.author, detail_avatar_px, 20.0, ring_col, false, t).shrink_by(0.0))
                .child(
                    text(format!("{} <{}>", d.author, d.author_email))
                        .font(type_::LABEL)
                        .color(c(t.text_secondary))
                        .min_w(0.0)
                        .shrink()
                        .truncate(),
                )
                .child(
                    text(format_commit_date(&d.date, s.history_date_relative, is_id))
                        .font(type_::LABEL)
                        .color(c(t.text_muted))
                        .shrink_by(0.0),
                );
        }
        if let Some((_, hist_row)) = selected_hist {
            for (pi, psha) in hist_row.info.parents.iter().enumerate() {
                let p_owned = psha.clone();
                let short_p: String = psha.chars().take(7).collect();
                meta_row = meta_row.child(
                    el().key(format!("parent-sha-{pi}"))
                        .px(6.0)
                        .py(2.0)
                        .shrink_by(0.0)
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

        let mut action_bar = row().w_full().flex_wrap().gap(6.0).items_center();
        if let Some((sel_idx, hist_row)) = selected_hist {
            if sel_idx > 0 && search_query.is_empty() {
                let sq_count = sel_idx + 1;
                let sq_sum = hist_row.info.summary.clone();
                action_bar = action_bar.child(
                    secondary_btn(
                        "commit-action-squash",
                        s.i18n.t_with(s.locale, "history.squashBtn", &[("count", &sq_count.to_string())]),
                        t,
                    )
                    .on_press(move |s: &mut ForgeAppState| {
                        s.open_squash_modal(sq_count, &sq_sum);
                    }),
                );
            }
            let sha_cp = sha.clone();
            let sha_rv = sha.clone();
            let sha_tag = sha.clone();
            let sha_rw = sha.clone();
            let sum_rw = hist_row.info.summary.clone();
            let short_rv = hist_row.info.short_sha.clone();
            action_bar = action_bar
                .child(
                    secondary_btn("commit-action-cherry", s.i18n.t(s.locale, "history.cherryPickBtn"), t)
                        .on_press(move |s: &mut ForgeAppState| {
                            match forge_core::git::cherry_pick(&s.repo_path, &sha_cp) {
                                Ok(m) => {
                                    s.refresh_repo();
                                    s.set_status(m, false);
                                }
                                Err(e) => s.handle_git_sync_error(&e),
                            }
                        }),
                )
                .child(
                    secondary_btn("commit-action-revert", s.i18n.t(s.locale, "history.revertBtn"), t)
                        .on_press(move |s: &mut ForgeAppState| {
                            s.confirm_title = s.i18n.t(s.locale, "history.revertBtn").into();
                            s.confirm_message = s.i18n.t_with(s.locale, "uiText.confirmRevertCommit", &[("sha", &short_rv)]);
                            s.confirm_target = sha_rv.clone();
                            s.confirm_action = ConfirmAction::RevertCommit;
                            s.active_modal = Some(ModalKind::Confirm);
                        }),
                );
            let sha_reset = sha.clone();
            if !hist_row.info.is_pushed {
                action_bar = action_bar
                    .child(
                        secondary_btn("commit-action-reword", s.i18n.t(s.locale, "history.rewordBtn"), t)
                            .on_press(move |s: &mut ForgeAppState| {
                                s.open_reword_modal(&sha_rw, &sum_rw);
                            }),
                    )
                    .child(
                        danger_btn("commit-action-reset", s.i18n.t(s.locale, "history.resetHereBtn"), t)
                            .on_press(move |s: &mut ForgeAppState| {
                                s.confirm_title = s.i18n.t(s.locale, "app.status.resetTitle").into();
                                s.confirm_message = s.i18n.t_with(
                                    s.locale,
                                    "app.status.resetMsg",
                                    &[("sha", &sha_reset)],
                                );
                                s.confirm_target = sha_reset.clone();
                                s.confirm_action = ConfirmAction::ResetSoft;
                                s.active_modal = Some(ModalKind::Confirm);
                            }),
                    );
            }
            action_bar = action_bar.child(
                secondary_btn("commit-action-tag", s.i18n.t(s.locale, "history.createTagBtn"), t)
                    .on_press(move |s: &mut ForgeAppState| {
                        s.open_create_tag_modal(Some(&sha_tag));
                    }),
            );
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

        let files_resizer = if stack_detail {
            el().key("history-files-resizer")
                .w_full()
                .h(7.0)
                .center()
                .hover_fill(c(t.accent_soft))
                .cursor(Cursor::ResizeRow)
                .on_drag(|s: &mut ForgeAppState, drag: &mut Drag, _tx: &mut Tx| {
                    match drag.phase {
                        Phase::Down => drag.data = s.history_files_h,
                        Phase::Move => {
                            s.history_files_h = (drag.data + drag.dy).clamp(56.0, 220.0);
                        }
                        Phase::Up => {
                            if !drag.cancelled() {
                                s.persist_prefs();
                            } else {
                                s.history_files_h = drag.data;
                            }
                        }
                    }
                })
                .child(el().w(36.0).h(2.0).radius(t.radius_pill).fill(c(t.border_muted)))
        } else {
            el().key("history-files-resizer")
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
                .child(el().w(2.0).h(32.0).radius(t.radius_pill).fill(c(t.border_muted)))
        };

        let mut badges_row = row()
            .key("commit-detail-badges")
            .w_full()
            .min_w(0.0)
            .flex_wrap()
            .gap(6.0)
            .items_center()
            .child(
                el().key("commit-detail-sha-badge").shrink_by(0.0).child(badge_pill(
                    detail_short_sha,
                    t.bg_subtle,
                    t.text_accent,
                    t.border_muted,
                    t,
                )),
            );

        if let Some((_, hist_row)) = selected_hist {
            if let Some(lane_branch) = &hist_row.graph.branch_name {
                let lane_rgba = lane_color_rgba(hist_row.graph.color_index);
                badges_row = badges_row.child(
                    graph_ref_badge_capped(
                        lane_branch.clone(),
                        "branch",
                        false,
                        lane_rgba,
                        240.0,
                        t,
                    )
                    .key("commit-lane-badge"),
                );
            }
            if hist_row.info.is_pushed {
                badges_row = badges_row.child(
                    icon_chip(
                        s.i18n.t(s.locale, "history.badgePushed"),
                        Icon::CloudCheck,
                        t.diff_add_bg,
                        t.diff_add_text,
                        t.border_muted,
                        t,
                    )
                    .key("commit-push-badge"),
                );
            } else {
                badges_row = badges_row.child(
                    icon_chip(
                        s.i18n.t(s.locale, "history.badgeUnpushed"),
                        Icon::Upload,
                        t.warn_bg,
                        t.warning,
                        t.warn_border,
                        t,
                    )
                    .key("commit-push-badge"),
                );
            }
        }

        if let Some(ci) = s.check_runs_map.get(sha) {
            let (ci_bg, ci_fg, ci_bd) = match ci.conclusion.as_deref() {
                Some("success") => (t.diff_add_bg, t.diff_add_text, t.border_muted),
                Some("failure" | "timed_out") => (t.danger_bg, t.deleted, t.danger_border),
                _ => (t.warn_bg, t.warning, t.warn_border),
            };
            let ci_text = format!(
                "Actions: {}",
                ci.conclusion.as_deref().unwrap_or(ci.status.as_str())
            );
            let ci_url = ci.html_url.clone().or_else(|| {
                s.hosting_web_url
                    .as_ref()
                    .map(|base| format!("{base}/commit/{sha}/checks"))
            });
            let mut ci_pill = icon_chip(ci_text, Icon::Actions, ci_bg, ci_fg, ci_bd, t).key("commit-ci-pill");
            if let Some(url) = ci_url {
                ci_pill = ci_pill.cursor(Cursor::Pointer).on_press(move |_s: &mut ForgeAppState| {
                    let _ = crate::platform::open_external(&url);
                });
            }
            badges_row = badges_row.child(ci_pill);
        }

        if let Some(d) = &s.commit_detail {
            if d.insertions > 0 {
                badges_row = badges_row.child(
                    badge_pill(format!("+{}", d.insertions), t.diff_add_bg, t.diff_add_text, t.border_muted, t)
                        .key("commit-detail-total-add")
                        .shrink_by(0.0),
                );
            }
            if d.deletions > 0 {
                badges_row = badges_row.child(
                    badge_pill(format!("-{}", d.deletions), t.diff_del_bg, t.diff_del_text, t.border_muted, t)
                        .key("commit-detail-total-del")
                        .shrink_by(0.0),
                );
            }
        }

        let detail_header = col()
            .key("commit-detail-header")
            .w_full()
            .min_w(0.0)
            .gap(6.0)
            .child(
                row()
                    .key("commit-detail-title-row")
                    .w_full()
                    .min_w(0.0)
                    .justify_between()
                    .items_center()
                    .gap(8.0)
                    .child(
                        text(detail_summary.clone())
                            .key("commit-detail-summary")
                            .font(type_::TITLE)
                            .color(c(t.text))
                            .min_w(0.0)
                            .grow(1.0)
                            .shrink()
                            .truncate()
                            .help_when_truncated(detail_summary),
                    )
                    .child(
                        row()
                            .key("commit-detail-header-actions")
                            .shrink_by(0.0)
                            .gap(6.0)
                            .items_center()
                            .child(
                                icon_btn("commit-copy-sha-btn", Icon::Copy, s.i18n.t(s.locale, "uiText.copyCommitSha"), false, false, t)
                                    .on_press(move |s: &mut ForgeAppState, tx: &mut Tx| {
                                        tx.copy(sha_copy.clone());
                                        let msg = s.i18n.t_with(s.locale, "statusMsg.copiedSha", &[("sha", &sha_copy)]);
                                        s.set_status(msg, false);
                                    }),
                            )
                            .child(
                                secondary_btn_icon(
                                    "commit-ai-explain-btn",
                                    Icon::Sparkles,
                                    s.i18n.t(s.locale, "ai.explainCommitBtn"),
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
                                icon_btn("close-commit-detail-btn", Icon::Close, s.i18n.t(s.locale, "uiText.closeCommitDetail"), false, false, t)
                                    .on_press(|s: &mut ForgeAppState| {
                                        s.selected_commit_sha = None;
                                        s.commit_detail = None;
                                    }),
                            ),
                    ),
            )
            .child(badges_row);

        let mut detail_panel = col()
            .key("history-detail-panel")
            .w_full()
            .min_w(0.0)
            .grow(s.history_detail_pct.clamp(0.24, 0.75))
            .min_h(160.0)
            .clip_soft(0.0)
            .padding(10.0)
            .gap(8.0)
            .fill(c(t.bg_sidebar))
            .child(detail_header)
            .child(meta_row)
            .child(action_bar);

        if let Some(d) = &s.commit_detail {
            let trimmed_desc = d.description.trim();
            if trimmed_desc.is_empty() {
                detail_panel = detail_panel.child(
                    text(s.i18n.t(s.locale, "history.noDescription"))
                        .font(type_::LABEL)
                        .color(c(t.text_muted)),
                );
            } else {
                let mut desc_box = col()
                    .key("history-commit-desc-box")
                    .w_full()
                    .min_w(0.0)
                    .shrink_by(0.0)
                    .padding(6.0)
                    .radius(t.radius_sm)
                    .fill(c(t.surface))
                    .border(1.0, c(t.border_muted))
                    .scroll(ScrollSpec::default())
                    .child(
                        text(trimmed_desc.to_string())
                            .font(type_::LABEL)
                            .color(c(t.text_secondary))
                            .w_full()
                            .min_w(0.0)
                            .wrap()
                            .wrap_anywhere(),
                    );
                desc_box = if s.history_desc_h > 0.0 {
                    desc_box.h(s.history_desc_h.clamp(32.0, 220.0))
                } else {
                    desc_box.max_h(160.0)
                };
                detail_panel = detail_panel.child(desc_box).child(
                    el().key("history-desc-resizer")
                        .w_full()
                        .h(6.0)
                        .center()
                        .hover_fill(c(t.accent_soft))
                        .cursor(Cursor::ResizeRow)
                        .on_drag(|s: &mut ForgeAppState, drag: &mut Drag, _tx: &mut Tx| {
                            match drag.phase {
                                Phase::Down => {
                                    drag.data = if s.history_desc_h > 0.0 {
                                        s.history_desc_h
                                    } else {
                                        72.0
                                    };
                                }
                                Phase::Move => {
                                    s.history_desc_h = (drag.data + drag.dy).clamp(32.0, 220.0);
                                }
                                Phase::Up => {
                                    if drag.cancelled() {
                                        s.history_desc_h = drag.data;
                                    }
                                }
                            }
                        })
                        .child(el().w(36.0).h(2.0).radius(t.radius_pill).fill(c(t.border_muted))),
                );
            }
        }

        if stack_detail {
            detail_panel = detail_panel.child(
                col()
                    .w_full()
                    .grow(1.0)
                    .min_h(0.0)
                    .gap(0.0)
                    .child(files_col)
                    .child(files_resizer)
                    .child(diff_preview),
            );
        } else {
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
        }

        root = root.child(detail_resizer).child(detail_panel);
    }

    root
}
