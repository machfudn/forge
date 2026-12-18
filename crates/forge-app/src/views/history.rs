use crate::components::commit_graph::render_commit_graph_cell;
use crate::components::context_menu::open_commit_context_menu;
use crate::components::dropdown::dropdown_trigger;
use crate::components::{badge_pill, secondary_btn};
use crate::state::{c, DropdownId, ForgeAppState, HistoryGithubTab, ModalKind};
use crate::utils::format_relative_time;
use forge_theme::ForgeTokens;
use rune::tok::type_;
use rune::{col, el, row, text, text_input, El, PointerPress, ScrollSpec};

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

    // Filter toolbar matching screenshot 3
    let toolbar = row()
        .key("history-toolbar")
        .w_full()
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
                    el().w(260.0)
                        .px(8.0)
                        .py(5.0)
                        .radius(t.radius_sm)
                        .fill(c(t.bg_input))
                        .border(t.control_border_width, c(t.border))
                        .child(
                            row()
                                .w_full()
                                .justify_between()
                                .items_center()
                                .gap(6.0)
                                .child(
                                    text_input(&s.history_search_edit, rune::TextStyle::new(12.0, 400.0))
                                        .key("history-search-input")
                                        .single_line()
                                        .placeholder(s.i18n.t(s.locale, "app.historySidebar.filterPlaceholder"), c(t.text_muted))
                                        .on_edit(|s: &mut ForgeAppState| &mut s.history_search_edit),
                                )
                                .child(badge_pill("Ctrl+F", t.bg_subtle, t.text_muted, t.border_muted, t)),
                        ),
                ),
        )
        .child(
            row()
                .gap(6.0)
                .items_center()
                .child(
                    secondary_btn("history-create-tag-btn", format!("+ {}", s.i18n.t(s.locale, "history.createTagBtn")), t)
                        .on_press(|s: &mut ForgeAppState| {
                            s.history_github_tab = HistoryGithubTab::CreateTag;
                            s.active_modal = Some(ModalKind::HistoryGithub);
                        }),
                )
                .child(
                    secondary_btn("history-rebase-btn", s.i18n.t(s.locale, "app.historySidebar.interactiveRebase"), t)
                        .on_press(|s: &mut ForgeAppState| {
                            s.history_github_tab = HistoryGithubTab::InteractiveRebase;
                            if let Ok((onto, items)) = forge_core::git::get_all_rebase_commits(&s.repo_path) {
                                let entries = items
                                    .into_iter()
                                    .map(|it| forge_core::git::RebaseEntry {
                                        sha: it.sha,
                                        message: it.summary,
                                        action: forge_core::git::RebaseAction::Pick,
                                    })
                                    .collect();
                                s.rebase_plan = Some(forge_core::git::InteractiveRebasePlan::new(onto, entries));
                            }
                            s.active_modal = Some(ModalKind::HistoryGithub);
                        }),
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

    // Table column header
    let mut table_header = row()
        .w_full()
        .px(10.0)
        .py(6.0)
        .gap(10.0)
        .items_center()
        .fill(c(t.surface))
        .border_sides([0.0, 0.0, 1.0, 0.0], c(t.border))
        .child(el().w(68.0).child(text(s.i18n.t(s.locale, "history.colGraph").to_uppercase()).font(type_::LABEL).color(c(t.text_muted))))
        .child(el().grow(1.0).child(text(s.i18n.t(s.locale, "history.colCommit")).font(type_::LABEL).color(c(t.text_muted))));

    if s.history_show_changes {
        table_header = table_header.child(el().w(120.0).child(text(s.i18n.t(s.locale, "history.colChanges")).font(type_::LABEL).color(c(t.text_muted))));
    }
    if s.history_show_author {
        table_header = table_header.child(el().w(130.0).child(text(s.i18n.t(s.locale, "history.colAuthor")).font(type_::LABEL).color(c(t.text_muted))));
    }
    if s.history_show_sha {
        table_header = table_header.child(el().w(72.0).child(text(s.i18n.t(s.locale, "history.colSha")).font(type_::LABEL).color(c(t.text_muted))));
    }
    if s.history_show_date {
        table_header = table_header.child(el().w(110.0).child(text(s.i18n.t(s.locale, "history.colDateTime")).font(type_::LABEL).color(c(t.text_muted))));
    }
    table_header = table_header.child(dropdown_trigger(
        "history-col-settings-dd",
        DropdownId::HistoryColSettings,
        "⚙",
        s.open_dropdown == Some(DropdownId::HistoryColSettings),
        t,
        |s| s.toggle_dropdown(DropdownId::HistoryColSettings),
    ));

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

        // Ref pills (HEAD -> main, origin/main, tags)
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

        let mut r = row()
            .key(format!("commit-row-{idx}"))
            .w_full()
            .h(row_h)
            .px(10.0)
            .gap(10.0)
            .items_center()
            .fill(if is_selected {
                c(t.bg_selected)
            } else if idx % 2 == 1 {
                c(t.surface)
            } else {
                c(t.bg_panel)
            })
            .border_sides([0.0, 0.0, 1.0, 0.0], c(t.border_muted))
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
        r = r.child(el().w(24.0));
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
                .grow(1.0)
                .min_h(0.0)
                .scroll(ScrollSpec::default())
                .child(rows_col),
        );

    // Collapsible Commit Detail panel (Esc closes)
    if let Some(sha) = &s.selected_commit_sha {
        let mut files_col = col().w(280.0).gap(4.0).min_h(0.0).scroll(ScrollSpec::default());
        for (i, f) in s.commit_files.iter().enumerate() {
            let f_owned = f.clone();
            let sha_owned = sha.clone();
            let active = s.selected_commit_file.as_deref() == Some(f.as_str());
            files_col = files_col.child(
                el().key(format!("commit-file-{i}"))
                    .w_full()
                    .px(8.0)
                    .py(4.0)
                    .radius(t.radius_sm)
                    .fill(if active { c(t.bg_selected) } else { c(t.surface) })
                    .border(1.0, c(t.border_muted))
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
                    .child(text(f.clone()).font(type_::BODY).color(c(t.text))),
            );
        }

        let mut diff_preview = col().grow(1.0).gap(1.0).min_h(0.0).scroll(ScrollSpec::default());
        for (i, dl) in s.commit_file_diff.iter().take(200).enumerate() {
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

        let detail_panel = col()
            .key("history-detail-panel")
            .w_full()
            .h(220.0)
            .padding(10.0)
            .gap(8.0)
            .fill(c(t.bg_sidebar))
            .border_sides([t.panel_border_width, 0.0, 0.0, 0.0], c(t.border))
            .child(
                row()
                    .w_full()
                    .justify_between()
                    .items_center()
                    .child(text(summary_title).font(type_::TITLE).color(c(t.text)))
                    .child(
                        secondary_btn("close-commit-detail-btn", "×", t)
                            .on_press(|s: &mut ForgeAppState| {
                                s.selected_commit_sha = None;
                                s.commit_detail = None;
                            }),
                    ),
            )
            .child(
                row()
                    .w_full()
                    .grow(1.0)
                    .min_h(0.0)
                    .gap(10.0)
                    .child(files_col)
                    .child(diff_preview),
            );

        root = root.child(detail_panel);
    }

    root
}
