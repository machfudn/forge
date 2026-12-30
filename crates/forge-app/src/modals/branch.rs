use crate::components::icons::{icon, Icon};
use crate::components::modal::modal_frame;
use crate::components::option_card::option_card;
use crate::components::{
    badge_pill, checkbox_row, control_btn, danger_btn, forge_text_input, input_box, primary_btn,
    round_pill, secondary_btn,
};
use crate::state::{c, BranchModalTab, ForgeAppState, ModalKind};
use crate::utils::set_text_edit;
use forge_theme::ForgeTokens;
use rune::tok::type_;
use rune::{col, el, row, text, Cursor, El, Key, KeyEvent, ScrollSpec};

fn short_remote_branch_name(full: &str, remote_name: Option<&str>) -> String {
    if let Some(rem) = remote_name {
        let prefix = format!("{rem}/");
        if let Some(stripped) = full.strip_prefix(&prefix) {
            return stripped.to_string();
        }
    }
    full.split_once('/').map(|(_, rest)| rest.to_string()).unwrap_or_else(|| full.to_string())
}

pub fn branch_modal(s: &ForgeAppState, win_size: (f32, f32), t: ForgeTokens) -> El {
    let (win_w, win_h) = win_size;
    let query = s.branch_search_edit.text.trim().to_ascii_lowercase();
    let local_names: std::collections::HashSet<&str> = s
        .branch_infos
        .iter()
        .filter(|b| !b.is_remote)
        .map(|b| b.name.as_str())
        .collect();

    let local_count = local_names.len();
    let remote_count = s.branch_infos.iter().filter(|b| b.is_remote).count();
    let all_items_source: Vec<(usize, &forge_core::git::BranchInfo)> = s
        .branch_infos
        .iter()
        .enumerate()
        .filter(|(_, b)| {
            if !b.is_remote {
                return true;
            }
            let short = short_remote_branch_name(&b.name, b.remote_name.as_deref());
            !local_names.contains(short.as_str())
        })
        .collect();
    let all_count = all_items_source.len();

    let header_bar = row()
        .w_full()
        .min_w(0.0)
        .flex_wrap()
        .justify_between()
        .items_center()
        .gap(8.0)
        .child(
            row()
                .min_w(0.0)
                .flex_wrap()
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
                ),
        )
        .child(
            secondary_btn(
                "branch-fetch-all-btn",
                if s.sync_busy {
                    s.i18n.t(s.locale, "branchModal.fetchingBtn")
                } else {
                    s.i18n.t(s.locale, "branchModal.fetchAllBtn")
                },
                t,
            )
            .on_press(|s: &mut ForgeAppState| s.fetch_origin()),
        );

    let search_bar = row()
        .w_full()
        .min_w(0.0)
        .gap(8.0)
        .items_center()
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
                            &s.branch_search_edit,
                            "branch-search-input",
                            s.i18n.t(s.locale, "branchModal.filterPlaceholder"),
                            13.0,
                            t,
                        )
                        .autofocus()
                        .on_edit(|s: &mut ForgeAppState| {
                            s.branch_highlight_idx = 0;
                            &mut s.branch_search_edit
                        })
                        .grow(1.0),
                    ),
                false,
                t,
            )
            .min_w(0.0)
            .grow(1.0),
        );

    let recent_candidates: Vec<String> = s
        .prefs
        .recent_branches
        .iter()
        .filter(|b| *b != &s.current_branch && s.branches.contains(b))
        .take(5)
        .cloned()
        .collect();

    let mut chips_row = row().w_full().min_w(0.0).flex_wrap().gap(6.0).items_center();
    if !recent_candidates.is_empty() && query.is_empty() {
        let prev = recent_candidates[0].clone();
        let prev_open = prev.clone();
        chips_row = chips_row.child(
            el().key("branch-prev-chip")
                .max_w(200.0)
                .min_w(0.0)
                .px(8.0)
                .py(3.0)
                .radius(t.radius_sm)
                .fill(c(t.accent_soft))
                .hover_fill(c(t.bg_selected))
                .border(1.0, c(t.accent))
                .cursor(Cursor::Pointer)
                .on_press(move |s: &mut ForgeAppState| {
                    s.active_modal = None;
                    s.switch_branch(&prev_open);
                })
                .child(
                    text(s.i18n.t_with(
                        s.locale,
                        "branchModal.previousBranch",
                        &[("name", &prev)],
                    ))
                    .font(type_::LABEL)
                    .color(c(t.text_accent))
                    .min_w(0.0)
                    .truncate(),
                ),
        );
        if recent_candidates.len() > 1 {
            chips_row = chips_row.child(
                text(format!("{}:", s.i18n.t(s.locale, "branchModal.recentLabel")))
                    .font(type_::LABEL)
                    .color(c(t.text_muted)),
            );
            for (ci, rb) in recent_candidates.iter().skip(1).enumerate() {
                let rb_owned = rb.clone();
                chips_row = chips_row.child(
                    el().key(format!("branch-recent-chip-{ci}"))
                        .max_w(160.0)
                        .min_w(0.0)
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
                        .child(
                            text(rb.clone())
                                .font(type_::LABEL)
                                .color(c(t.text))
                                .min_w(0.0)
                                .truncate(),
                        ),
                );
            }
        }
    }

    let mut ordered: Vec<(usize, &forge_core::git::BranchInfo)> = match s.branch_modal_tab {
        BranchModalTab::All => all_items_source,
        BranchModalTab::Local => s
            .branch_infos
            .iter()
            .enumerate()
            .filter(|(_, b)| !b.is_remote)
            .collect(),
        BranchModalTab::Remote => s
            .branch_infos
            .iter()
            .enumerate()
            .filter(|(_, b)| b.is_remote)
            .collect(),
    };
    if !query.is_empty() {
        ordered.retain(|(_, b)| b.name.to_ascii_lowercase().contains(&query));
    }
    ordered.sort_by_key(|(_, b)| {
        let is_cur = b.is_current || b.name == s.current_branch;
        let is_pin = s.prefs.pinned_branches.contains(&b.name);
        if is_cur {
            0
        } else if is_pin {
            1
        } else if !b.is_remote {
            2
        } else {
            3
        }
    });

    let ordered_nav: Vec<(String, bool, Option<String>)> = ordered
        .iter()
        .map(|(_, b)| (b.name.clone(), b.is_remote, b.remote_name.clone()))
        .collect();
    let highlight_idx = if ordered_nav.is_empty() {
        0
    } else {
        s.branch_highlight_idx.min(ordered_nav.len() - 1)
    };

    let mut cards: Vec<El> = Vec::with_capacity(ordered.len());
    for (pos, (idx, b)) in ordered.into_iter().enumerate() {
        let is_cur = b.is_current || b.name == s.current_branch;
        let is_pinned = s.prefs.pinned_branches.contains(&b.name);
        let b_name = b.name.clone();
        let b_hover = b.name.clone();
        let b_pin = b.name.clone();
        let b_push = b.name.clone();
        let b_del = b.name.clone();
        let b_merge = b.name.clone();
        let b_rebase = b.name.clone();
        let b_rename = b.name.clone();
        let b_cmp = b.name.clone();
        let b_cmp_rem = b.name.clone();
        let is_remote = b.is_remote;
        let b_remote_del = b.name.clone();
        let b_checkout_rem = b.name.clone();
        let rem_name_opt = b.remote_name.clone();

        let mut badges = row().min_w(0.0).flex_wrap().gap(4.0).items_center();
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
        } else if b.upstream_gone {
            badges = badges.child(badge_pill(
                s.i18n.t(s.locale, "branchModal.remoteGone"),
                t.danger_bg,
                t.deleted,
                t.danger_border,
                t,
            ));
        } else if b.is_pushed && b.upstream.is_some() {
            badges = badges.child(badge_pill(
                s.i18n.t(s.locale, "branchModal.synced"),
                t.diff_add_bg,
                t.diff_add_text,
                t.border_muted,
                t,
            ));
        } else if b.upstream.is_none() {
            badges = badges.child(badge_pill(
                s.i18n.t(s.locale, "branchModal.localOnly"),
                t.bg_subtle,
                t.text_muted,
                t.border_muted,
                t,
            ));
        } else if b.ahead > 0 {
            badges = badges.child(round_pill(
                format!("↑{} {}", b.ahead, s.i18n.t(s.locale, "branchModal.unpushedPrefix")),
                t.warn_bg,
                t.warning,
                t,
            ));
        }

        if b.behind > 0 {
            badges = badges.child(round_pill(
                format!("↓{}", b.behind),
                t.warn_bg,
                t.warning,
                t,
            ));
        } else if let Some(ab) = s.branch_divergence_map.get(&b.name) {
            if ab.ahead > 0 || ab.behind > 0 {
                badges = badges.child(round_pill(
                    format!("↑{} ↓{}", ab.ahead, ab.behind),
                    t.warn_bg,
                    t.warning,
                    t,
                ));
            }
        }

        let mut actions = row().w_full().min_w(0.0).flex_wrap().gap(4.0).items_center();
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
                    .child(icon(
                        Icon::Pin,
                        12.0,
                        if is_pinned { t.text_accent } else { t.text_muted },
                    )),
            );
            if !b.is_pushed || b.ahead > 0 || b.upstream.is_none() {
                actions = actions.child(
                    secondary_btn(
                        format!("branch-push-{idx}"),
                        s.i18n.t(s.locale, "branchModal.pushBtn"),
                        t,
                    )
                    .on_press(move |s: &mut ForgeAppState| {
                        if s.branch_action_busy.is_some() {
                            return;
                        }
                        s.branch_action_busy = Some(b_push.clone());
                        let repo = s.repo_path.clone();
                        let br = b_push.clone();
                        let tx = s.bg_tx.clone();
                        let waker = s.ui_waker.clone();
                        let ok_msg = s.i18n.t_with(
                            s.locale,
                            "branchModal.pushedStatus",
                            &[("name", &br)],
                        );
                        std::thread::spawn(move || {
                            let res = forge_core::git::push(&repo, Some("origin"), Some(&br), None)
                                .map(|_| ok_msg);
                            let _ = tx.send(crate::state::BgTaskMsg::BranchActionDone { message: res });
                            if let Some(w) = waker {
                                w();
                            }
                        });
                    }),
                );
            }
        }
        if !is_cur && !b.is_remote {
            actions = actions
                .child(
                    secondary_btn(
                        format!("branch-merge-{idx}"),
                        s.i18n.t(s.locale, "branchModal.mergeBtn"),
                        t,
                    )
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
                    secondary_btn(
                        format!("branch-rebase-{idx}"),
                        s.i18n.t(s.locale, "branchModal.rebaseBtn"),
                        t,
                    )
                    .on_press(move |s: &mut ForgeAppState| {
                        match forge_core::git::rebase_branch(&s.repo_path, &b_rebase) {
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
                    secondary_btn(
                        format!("branch-cmp-{idx}"),
                        s.i18n.t(s.locale, "branchModal.compareBtn"),
                        t,
                    )
                    .on_press(move |s: &mut ForgeAppState| {
                        let cur = s.current_branch.clone();
                        s.open_compare_modal(Some(&cur), Some(&b_cmp));
                    }),
                );
        }
        if !b.is_remote {
            actions = actions.child(
                secondary_btn(
                    format!("branch-ren-{idx}"),
                    s.i18n.t(s.locale, "branchModal.renameBtn"),
                    t,
                )
                .on_press(move |s: &mut ForgeAppState| {
                    s.branch_delete_target = None;
                    s.branch_rename_target = Some(b_rename.clone());
                    set_text_edit(&mut s.modal_input_2_edit, &b_rename);
                }),
            );
        }
        if !is_cur && !b.is_remote {
            actions = actions.child(
                danger_btn(
                    format!("modal-branch-del-{idx}"),
                    s.i18n.t(s.locale, "branchModal.deleteBtn"),
                    t,
                )
                .on_press(move |s: &mut ForgeAppState| {
                    s.branch_rename_target = None;
                    s.branch_delete_remote = false;
                    s.branch_delete_target = Some(b_del.clone());
                }),
            );
        }
        if b.is_remote {
            let short = short_remote_branch_name(&b_checkout_rem, rem_name_opt.as_deref());
            actions = actions
                .child(
                    secondary_btn(
                        format!("branch-checkout-remote-{idx}"),
                        s.i18n.t(s.locale, "branchModal.compareBtn"),
                        t,
                    )
                    .on_press(move |s: &mut ForgeAppState| {
                        let cur = s.current_branch.clone();
                        s.open_compare_modal(Some(&cur), Some(&b_cmp_rem));
                    }),
                )
                .child(
                    primary_btn(
                        format!("branch-track-{idx}"),
                        s.i18n.t(s.locale, "hgModal.checkout"),
                        false,
                        t,
                    )
                    .on_press(move |s: &mut ForgeAppState| {
                        s.active_modal = None;
                        s.switch_branch(&short);
                    }),
                )
                .child(
                    danger_btn(
                        format!("modal-branch-del-remote-{idx}"),
                        s.i18n.t(s.locale, "branchModal.deleteRemoteBtn"),
                        t,
                    )
                    .on_press(move |s: &mut ForgeAppState| {
                        let repo = s.repo_path.clone();
                        let br = b_remote_del.clone();
                        let tx = s.bg_tx.clone();
                        let waker = s.ui_waker.clone();
                        let ok_msg = s.i18n.t_with(
                            s.locale,
                            "branchModal.deletedRemoteStatus",
                            &[("name", &br)],
                        );
                        std::thread::spawn(move || {
                            let res = forge_core::git::delete_remote_branch(&repo, None, &br, |_| None)
                                .map(|_| ok_msg);
                            let _ = tx.send(crate::state::BgTaskMsg::BranchActionDone { message: res });
                            if let Some(w) = waker {
                                w();
                            }
                        });
                    }),
                );
        }

        let is_hovered = s.branch_hovered.as_deref() == Some(b.name.as_str());
        let is_kb_highlighted = !ordered_nav.is_empty() && pos == highlight_idx;
        let mut card = col()
            .key(format!("modal-branch-item-{idx}"))
            .w_full()
            .min_w(0.0)
            .grow(1.0)
            .padding(10.0)
            .gap(6.0)
            .radius(t.radius_sm)
            .fill(if is_cur {
                c(t.bg_selected)
            } else if is_hovered || is_kb_highlighted {
                c(t.bg_hover)
            } else {
                c(t.surface_elevated)
            })
            .hover_fill(c(t.bg_hover))
            .border(
                if is_kb_highlighted && !is_cur { 1.5 } else { 1.0 },
                if is_cur || is_hovered || is_kb_highlighted {
                    c(t.accent)
                } else {
                    c(t.border_muted)
                },
            )
            .cursor(Cursor::Pointer)
            .on_hover_change(move |s: &mut ForgeAppState, hovered: bool, _tx| {
                if hovered {
                    s.branch_hovered = Some(b_hover.clone());
                    s.preview_branch_async(&b_hover);
                }
            })
            .on_press(move |s: &mut ForgeAppState| {
                let target_branch = if is_remote {
                    short_remote_branch_name(&b_name, rem_name_opt.as_deref())
                } else {
                    b_name.clone()
                };
                if !s.prefs.recent_branches.contains(&target_branch) {
                    s.prefs.recent_branches.insert(0, target_branch.clone());
                    s.prefs.recent_branches.truncate(10);
                    s.persist_prefs();
                }
                s.active_modal = None;
                s.switch_branch(&target_branch);
            })
            .child(
                row()
                    .w_full()
                    .min_w(0.0)
                    .gap(6.0)
                    .items_center()
                    .justify_between()
                    .child(
                        row()
                            .min_w(0.0)
                            .grow(1.0)
                            .gap(6.0)
                            .items_center()
                            .child(icon(
                                Icon::Branch,
                                13.0,
                                if is_cur { t.text_accent } else { t.text_muted },
                            ))
                            .child(
                                text(b.name.clone())
                                    .font(type_::TITLE)
                                    .color(c(t.text))
                                    .truncate(),
                            ),
                    )
                    .child(badges),
            );

        if let Some(up) = &b.upstream {
            card = card.child(
                text(s.i18n.t_with(
                    s.locale,
                    "branchModal.upstreamTitle",
                    &[("upstream", up)],
                ))
                .font(type_::LABEL)
                .color(c(t.text_muted))
                .truncate(),
            );
        }

        card = card.child(actions);
        cards.push(card);
    }

    let use_two_cols = win_w >= 680.0;
    let mut grid = col().w_full().min_w(0.0).gap(8.0);
    if cards.is_empty() {
        grid = grid.child(
            el().w_full().padding(18.0).center().child(
                text(s.i18n.t(s.locale, "branchModal.noneFound"))
                    .font(type_::BODY)
                    .color(c(t.text_muted)),
            ),
        );
    } else if use_two_cols {
        let mut iter = cards.into_iter();
        while let Some(first) = iter.next() {
            let second = iter
                .next()
                .unwrap_or_else(|| el().min_w(0.0).grow(1.0));
            grid = grid.child(
                row()
                    .w_full()
                    .min_w(0.0)
                    .gap(8.0)
                    .items_stretch()
                    .child(first)
                    .child(second),
            );
        }
    } else {
        for card in cards {
            grid = grid.child(card);
        }
    }

    // Hover Branch Preview Pane
    let mut preview_pane = col()
        .key("branch-preview-pane")
        .w_full()
        .min_w(0.0)
        .padding(8.0)
        .gap(4.0)
        .radius(t.radius_sm)
        .fill(c(t.bg_subtle))
        .border(1.0, c(t.border_muted));
    if let Some(hb) = &s.branch_hovered {
        if let Some(prev) = s.branch_preview_cache.get(hb) {
            preview_pane = preview_pane
                .child(
                    text(format!(
                        "{} · {}",
                        s.i18n.t_with(
                            s.locale,
                            "branchModal.previewCommits",
                            &[
                                ("count", &prev.local_commits.len().to_string()),
                                ("branch", &prev.target_branch),
                            ],
                        ),
                        s.i18n.t_with(
                            s.locale,
                            "branchModal.previewChangedFiles",
                            &[("count", &prev.changed_count.to_string())],
                        ),
                    ))
                    .font(type_::LABEL)
                    .color(c(t.text))
                    .truncate(),
                )
                .child(if !prev.overlapping_files.is_empty() {
                    text(s.i18n.t_with(
                        s.locale,
                        "branchModal.previewOverlapWarning",
                        &[("files", &prev.overlapping_files.join(", "))],
                    ))
                    .font(type_::LABEL)
                    .color(c(t.warning))
                    .truncate()
                } else {
                    text(s.i18n.t(s.locale, "branchModal.noOverlap"))
                        .font(type_::LABEL)
                        .color(c(t.text_muted))
                });
        } else if s.branch_preview_loading.as_deref() == Some(hb.as_str()) {
            preview_pane = preview_pane.child(
                text(s.i18n.t(s.locale, "branchModal.loadingPreview"))
                    .font(type_::LABEL)
                    .color(c(t.text_muted)),
            );
        } else {
            preview_pane = preview_pane.child(
                text(s.i18n.t(s.locale, "branchModal.previewHint"))
                    .font(type_::LABEL)
                    .color(c(t.text_muted))
                    .w_full()
                    .min_w(0.0)
                    .wrap(),
            );
        }
    } else {
        preview_pane = preview_pane.child(
            text(s.i18n.t(s.locale, "branchModal.previewHint"))
                .font(type_::LABEL)
                .color(c(t.text_muted))
                .w_full()
                .min_w(0.0)
                .wrap(),
        );
    }

    let mut body = col()
        .w_full()
        .min_w(0.0)
        .gap(10.0)
        .child(header_bar)
        .child(search_bar);
    if !recent_candidates.is_empty() && query.is_empty() {
        body = body.child(chips_row);
    }
    body = body
        .child(
            col()
                .w_full()
                .min_w(0.0)
                .max_h(if win_h < 600.0 { 180.0 } else { 270.0 })
                .scroll(ScrollSpec::default())
                .child(grid),
        )
        .child(preview_pane);

    // Inline Delete confirmation with optional remote deletion
    if let Some(del_name) = &s.branch_delete_target {
        let del_owned = del_name.clone();
        let has_upstream = s
            .branch_infos
            .iter()
            .find(|b| b.name == del_owned && !b.is_remote)
            .and_then(|b| b.upstream.clone());
        let mut del_box = col()
            .key("branch-delete-confirm-panel")
            .w_full()
            .min_w(0.0)
            .gap(8.0)
            .padding(10.0)
            .radius(t.radius_sm)
            .fill(c(t.danger_bg))
            .border(1.0, c(t.danger_border))
            .child(
                text(s.i18n.t_with(
                    s.locale,
                    "branchModal.deleteMsg",
                    &[("name", &del_owned)],
                ))
                .font(type_::BODY)
                .color(c(t.deleted)),
            );
        if let Some(up) = has_upstream.clone() {
            del_box = del_box.child(checkbox_row(
                "branch-del-remote-cb",
                &s.i18n.t_with(
                    s.locale,
                    "branchModal.alsoDeleteRemoteCheckbox",
                    &[("upstream", &up)],
                ),
                s.branch_delete_remote,
                t,
                |s| s.branch_delete_remote = !s.branch_delete_remote,
            ));
        }
        del_box = del_box.child(
            row()
                .w_full()
                .justify_end()
                .gap(8.0)
                .child(
                    secondary_btn("branch-del-cancel", s.i18n.t(s.locale, "common.cancel"), t)
                        .on_press(|s: &mut ForgeAppState| s.branch_delete_target = None),
                )
                .child(
                    danger_btn(
                        "branch-delete-confirm-btn",
                        s.i18n.t(s.locale, "branchModal.deleteBtn"),
                        t,
                    )
                    .on_press(move |s: &mut ForgeAppState| {
                        let also_remote = s.branch_delete_remote && has_upstream.is_some();
                        match forge_core::git::delete_branch(&s.repo_path, &del_owned, true) {
                            Ok(_) => {
                                s.branch_delete_target = None;
                                if also_remote {
                                    let repo = s.repo_path.clone();
                                    let br = del_owned.clone();
                                    let tx = s.bg_tx.clone();
                                    let waker = s.ui_waker.clone();
                                    let ok_msg = s.i18n.t_with(
                                        s.locale,
                                        "branchModal.deletedStatus",
                                        &[("name", &br)],
                                    );
                                    std::thread::spawn(move || {
                                        let res = forge_core::git::delete_remote_branch(
                                            &repo,
                                            None,
                                            &br,
                                            |_| None,
                                        )
                                        .map(|_| ok_msg);
                                        let _ = tx.send(crate::state::BgTaskMsg::BranchActionDone {
                                            message: res,
                                        });
                                        if let Some(w) = waker {
                                            w();
                                        }
                                    });
                                } else {
                                    s.refresh_repo();
                                    let msg = s.i18n.t_with(
                                        s.locale,
                                        "branchModal.deletedStatus",
                                        &[("name", &del_owned)],
                                    );
                                    s.set_status(msg, false);
                                }
                            }
                            Err(e) => s.modal_error = Some(e),
                        }
                    }),
                ),
        );
        body = body.child(del_box);
    }

    // Inline Rename Bar
    if let Some(old_name) = &s.branch_rename_target {
        let old_owned = old_name.clone();
        let up_opt = s
            .branch_infos
            .iter()
            .find(|b| b.name == old_owned && !b.is_remote)
            .and_then(|b| b.upstream.clone());
        let has_up = up_opt.is_some();
        let mut rename_box = col()
            .w_full()
            .min_w(0.0)
            .gap(8.0)
            .padding(10.0)
            .radius(t.radius_sm)
            .fill(c(t.bg_subtle))
            .border(1.0, c(t.border))
            .child(
                row()
                    .w_full()
                    .min_w(0.0)
                    .flex_wrap()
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
                            forge_text_input(
                                &s.modal_input_2_edit,
                                "branch-rename-input",
                                "",
                                13.0,
                                t,
                            )
                            .autofocus()
                            .on_edit(|s: &mut ForgeAppState| &mut s.modal_input_2_edit),
                            false,
                            t,
                        )
                        .min_w(120.0)
                        .grow(1.0),
                    )
                    .child(
                        primary_btn("branch-rename-save", s.i18n.t(s.locale, "common.save"), false, t)
                            .on_press(move |s: &mut ForgeAppState| {
                                let new_name = s.modal_input_2_edit.text.trim().to_string();
                                if new_name.is_empty() {
                                    return;
                                }
                                let also_rem = s.branch_rename_remote && has_up;
                                match forge_core::git::rename_branch(&s.repo_path, &old_owned, &new_name) {
                                    Ok(_) => {
                                        s.branch_rename_target = None;
                                        if also_rem {
                                            let repo = s.repo_path.clone();
                                            let old_b = old_owned.clone();
                                            let new_b = new_name.clone();
                                            let tx = s.bg_tx.clone();
                                            let waker = s.ui_waker.clone();
                                            let ok_msg = s.i18n.t_with(
                                                s.locale,
                                                "branchModal.renamedStatus",
                                                &[("name", &new_b)],
                                            );
                                            std::thread::spawn(move || {
                                                let _ = forge_core::git::delete_remote_branch(
                                                    &repo,
                                                    None,
                                                    &old_b,
                                                    |_| None,
                                                );
                                                let res = forge_core::git::push(
                                                    &repo,
                                                    Some("origin"),
                                                    Some(&new_b),
                                                    None,
                                                )
                                                .map(|_| ok_msg);
                                                let _ = tx.send(
                                                    crate::state::BgTaskMsg::BranchActionDone {
                                                        message: res,
                                                    },
                                                );
                                                if let Some(w) = waker {
                                                    w();
                                                }
                                            });
                                        } else {
                                            s.refresh_repo();
                                            let msg = s.i18n.t_with(
                                                s.locale,
                                                "branchModal.renamedStatus",
                                                &[("name", &new_name)],
                                            );
                                            s.set_status(msg, false);
                                        }
                                    }
                                    Err(e) => s.modal_error = Some(e),
                                }
                            }),
                    )
                    .child(
                        secondary_btn("branch-rename-cancel", s.i18n.t(s.locale, "common.cancel"), t)
                            .on_press(|s: &mut ForgeAppState| s.branch_rename_target = None),
                    ),
            );
        if let Some(up) = up_opt {
            rename_box = rename_box.child(checkbox_row(
                "branch-rename-remote-cb",
                &s.i18n.t_with(
                    s.locale,
                    "branchModal.alsoRenameRemoteCheckbox",
                    &[("upstream", &up)],
                ),
                s.branch_rename_remote,
                t,
                |s| s.branch_rename_remote = !s.branch_rename_remote,
            ));
        }
        body = body.child(rename_box);
    }

    // Create new branch row
    body = body.child(
        row()
            .w_full()
            .min_w(0.0)
            .flex_wrap()
            .gap(8.0)
            .items_center()
            .pt(6.0)
            .border_sides([1.0, 0.0, 0.0, 0.0], c(t.border_muted))
            .child(
                input_box(
                    forge_text_input(
                        &s.modal_input_1_edit,
                        "modal-input-1",
                        s.i18n.t(s.locale, "branchModal.newNamePlaceholder"),
                        13.0,
                        t,
                    )
                    .on_edit(|s: &mut ForgeAppState| &mut s.modal_input_1_edit)
                    .on_submit(|s: &mut ForgeAppState, _tx| {
                        let name = s.modal_input_1_edit.text.trim().to_string();
                        if name.is_empty() {
                            s.modal_error =
                                Some(s.i18n.t(s.locale, "branchModal.emptyNameError").into());
                            return;
                        }
                        match forge_core::git::create_branch(&s.repo_path, &name) {
                            Ok(_) => {
                                let _ = forge_core::git::switch_branch(&s.repo_path, &name, None);
                                set_text_edit(&mut s.modal_input_1_edit, "");
                                s.active_modal = None;
                                s.refresh_repo();
                                let msg = s.i18n.t_with(
                                    s.locale,
                                    "branchModal.createdStatus",
                                    &[("name", &name)],
                                );
                                s.set_status(msg, false);
                            }
                            Err(e) => s.modal_error = Some(e),
                        }
                    }),
                    false,
                    t,
                )
                .min_w(140.0)
                .grow(1.0),
            )
            .child(
                primary_btn(
                    "branch-create-btn",
                    s.i18n.t(s.locale, "branchModal.createBtn"),
                    false,
                    t,
                )
                .on_press(|s: &mut ForgeAppState| {
                    let name = s.modal_input_1_edit.text.trim().to_string();
                    if name.is_empty() {
                        s.modal_error =
                            Some(s.i18n.t(s.locale, "branchModal.emptyNameError").into());
                        return;
                    }
                    match forge_core::git::create_branch(&s.repo_path, &name) {
                        Ok(_) => {
                            let _ = forge_core::git::switch_branch(&s.repo_path, &name, None);
                            set_text_edit(&mut s.modal_input_1_edit, "");
                            s.active_modal = None;
                            s.refresh_repo();
                            let msg = s.i18n.t_with(
                                s.locale,
                                "branchModal.createdStatus",
                                &[("name", &name)],
                            );
                            s.set_status(msg, false);
                        }
                        Err(e) => s.modal_error = Some(e),
                    }
                }),
            ),
    );

    let body = body.on_key_preview(move |s: &mut ForgeAppState, e: &KeyEvent, _tx| {
        if s.modal_input_1_edit.focused || s.modal_input_2_edit.focused {
            return false;
        }
        let len = ordered_nav.len();
        if len == 0 {
            return false;
        }
        match e.key {
            Key::Down => {
                let next = (s.branch_highlight_idx + 1) % len;
                s.branch_highlight_idx = next;
                let name = ordered_nav[next].0.clone();
                s.branch_hovered = Some(name.clone());
                s.preview_branch_async(&name);
                true
            }
            Key::Up => {
                let cur = s.branch_highlight_idx.min(len - 1);
                let prev = if cur == 0 { len - 1 } else { cur - 1 };
                s.branch_highlight_idx = prev;
                let name = ordered_nav[prev].0.clone();
                s.branch_hovered = Some(name.clone());
                s.preview_branch_async(&name);
                true
            }
            Key::Enter => {
                let pick = s.branch_highlight_idx.min(len - 1);
                let (raw_name, is_rem, rem_opt) = &ordered_nav[pick];
                let target_branch = if *is_rem {
                    short_remote_branch_name(raw_name, rem_opt.as_deref())
                } else {
                    raw_name.clone()
                };
                if !s.prefs.recent_branches.contains(&target_branch) {
                    s.prefs.recent_branches.insert(0, target_branch.clone());
                    s.prefs.recent_branches.truncate(10);
                    s.persist_prefs();
                }
                s.active_modal = None;
                if e.mods.ctrl || e.mods.cmd {
                    match forge_core::git::switch_branch(&s.repo_path, &target_branch, None) {
                        Ok(_) => {
                            s.current_branch = target_branch.clone();
                            s.refresh_repo();
                            let msg = s.i18n.t_with(s.locale, "statusMsg.switchedBranch", &[("branch", &target_branch)]);
                            s.set_status(msg, false);
                        }
                        Err(err) => {
                            let msg = s.i18n.t_with(s.locale, "statusMsg.switchBranchFailed", &[("error", &err)]);
                            s.set_status(msg, true);
                        }
                    }
                } else {
                    s.switch_branch(&target_branch);
                }
                true
            }
            _ => false,
        }
    });

    modal_frame(
        "branch",
        s.i18n.t(s.locale, "branchModal.title"),
        None,
        780.0_f32.min((win_w - 32.0).max(320.0)),
        680.0_f32.min((win_h - 32.0).max(320.0)),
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
        .child(
            row()
                .gap(8.0)
                .items_center()
                .padding(8.0)
                .radius(t.radius_sm)
                .fill(c(t.warn_bg))
                .border(1.0, c(t.warn_border))
                .child(icon(Icon::GitCompare, 16.0, t.warning))
                .child(text(s.i18n.t(s.locale, "divergentModal.explanation")).font(type_::BODY).color(c(t.text)).grow(1.0).wrap()),
        )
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
        .child(
            row()
                .gap(8.0)
                .items_center()
                .padding(8.0)
                .radius(t.radius_sm)
                .fill(c(t.warn_bg))
                .border(1.0, c(t.warn_border))
                .child(icon(Icon::Shield, 16.0, t.warning))
                .child(text(s.i18n.t(s.locale, "protectedBranchModal.explanation")).font(type_::BODY).color(c(t.text)).grow(1.0).wrap()),
        )
        .child(text(s.i18n.t(s.locale, "protectedBranchModal.newBranchLabel")).font(type_::LABEL).color(c(t.text)))
        .child(input_box(
            forge_text_input(
                &s.modal_input_1_edit,
                "modal-input-1",
                s.i18n.t(s.locale, "protectedBranchModal.newBranchPlaceholder"),
                13.0,
                t,
            )
            .autofocus()
            .on_edit(|s: &mut ForgeAppState| &mut s.modal_input_1_edit),
            false,
            t,
        ));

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
