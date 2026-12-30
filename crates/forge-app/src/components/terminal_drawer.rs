use crate::components::icons::{icon, Icon};
use crate::components::terminal_view::terminal_pane_view;
use crate::components::{forge_text_input, icon_btn, input_box, status_dot, with_shadow};
use crate::state::{c, DropdownId, ForgeAppState, SplitDirection, TerminalPaneNode};
use crate::utils::set_text_edit;
use forge_theme::ForgeTokens;
use rune::tok::type_;
use rune::{col, el, row, text, Color, Cursor, Drag, El, Phase, Tx};

fn render_pane_node(
    s: &ForgeAppState,
    node: &TerminalPaneNode,
    focused_pane_id: &str,
    show_pane_header: bool,
    path: Vec<bool>,
    t: ForgeTokens,
) -> El {
    match node {
        TerminalPaneNode::Leaf { pane_id } => {
            terminal_pane_view(s, pane_id, pane_id == focused_pane_id, show_pane_header, t)
        }
        TerminalPaneNode::Split {
            direction,
            ratio,
            first,
            second,
        } => {
            let mut first_path = path.clone();
            first_path.push(false);
            let mut second_path = path.clone();
            second_path.push(true);

            let first_el =
                render_pane_node(s, first, focused_pane_id, show_pane_header, first_path, t);
            let second_el =
                render_pane_node(s, second, focused_pane_id, show_pane_header, second_path, t);

            let r = ratio.clamp(0.15, 0.85);
            let drag_path = path;
            match direction {
                SplitDirection::Horizontal => {
                    let divider = el()
                        .w(5.0)
                        .h_full()
                        .center()
                        .hover_fill(c(t.accent_soft))
                        .cursor(Cursor::ResizeColumn)
                        .on_drag(move |s: &mut ForgeAppState, drag: &mut Drag, _tx: &mut Tx| {
                            if drag.phase == Phase::Down {
                                if let Some(tab) = s.terminal_tabs.get(s.active_terminal_idx) {
                                    drag.data = tab.root.ratio_at_path(&drag_path);
                                }
                            } else if drag.phase == Phase::Move {
                                let w = (s.window_size[0] - 32.0).max(200.0);
                                let next = (drag.data + drag.dx / w).clamp(0.15, 0.85);
                                if let Some(tab) = s.terminal_tabs.get_mut(s.active_terminal_idx) {
                                    tab.root.set_ratio_at_path(&drag_path, next);
                                }
                            }
                        })
                        .child(el().w(1.0).h_full().fill(c(t.border_muted)));

                    row()
                        .w_full()
                        .grow(1.0)
                        .min_h(0.0)
                        .min_w(0.0)
                        .child(el().grow(r).min_w(80.0).min_h(0.0).h_full().child(first_el))
                        .child(divider)
                        .child(
                            el().grow(1.0 - r)
                                .min_w(80.0)
                                .min_h(0.0)
                                .h_full()
                                .child(second_el),
                        )
                }
                SplitDirection::Vertical => {
                    let divider = el()
                        .w_full()
                        .h(5.0)
                        .center()
                        .hover_fill(c(t.accent_soft))
                        .cursor(Cursor::ResizeRow)
                        .on_drag(move |s: &mut ForgeAppState, drag: &mut Drag, _tx: &mut Tx| {
                            if drag.phase == Phase::Down {
                                if let Some(tab) = s.terminal_tabs.get(s.active_terminal_idx) {
                                    drag.data = tab.root.ratio_at_path(&drag_path);
                                }
                            } else if drag.phase == Phase::Move {
                                let h = s.terminal_height.max(130.0);
                                let next = (drag.data + drag.dy / h).clamp(0.15, 0.85);
                                if let Some(tab) = s.terminal_tabs.get_mut(s.active_terminal_idx) {
                                    tab.root.set_ratio_at_path(&drag_path, next);
                                }
                            }
                        })
                        .child(el().w_full().h(1.0).fill(c(t.border_muted)));

                    col()
                        .w_full()
                        .grow(1.0)
                        .min_h(0.0)
                        .min_w(0.0)
                        .child(el().grow(r).min_h(60.0).min_w(0.0).w_full().child(first_el))
                        .child(divider)
                        .child(
                            el().grow(1.0 - r)
                                .min_h(60.0)
                                .min_w(0.0)
                                .w_full()
                                .child(second_el),
                        )
                }
            }
        }
    }
}

pub fn terminal_drawer(s: &ForgeAppState, win_size: (f32, f32), t: ForgeTokens) -> El {
    let max_h = (win_size.1 - 160.0).max(180.0);
    let height = if s.terminal_maximized {
        (max_h * 0.82).clamp(260.0, max_h)
    } else {
        s.terminal_height.clamp(140.0, max_h)
    };

    let top_resizer = el()
        .key("terminal-resizer")
        .w_full()
        .h(6.0)
        .center()
        .hover_fill(c(t.accent_soft))
        .cursor(Cursor::ResizeRow)
        .on_drag(|s: &mut ForgeAppState, drag: &mut Drag, _tx: &mut Tx| match drag.phase {
            Phase::Down => {
                s.terminal_maximized = false;
                drag.data = s.terminal_height;
            }
            Phase::Move => {
                let max_t = (s.window_size[1] - 160.0).max(180.0);
                s.terminal_height = (drag.data - drag.dy).clamp(140.0, max_t);
            }
            Phase::Up => {
                if !drag.cancelled() {
                    s.persist_prefs();
                } else {
                    s.terminal_height = drag.data;
                }
            }
        })
        .child(el().w(44.0).h(2.0).radius(t.radius_pill).fill(c(t.border_muted)));

    let mut tabs_row = row().min_w(0.0).gap(4.0).items_center();
    for (idx, tab) in s.terminal_tabs.iter().enumerate() {
        let is_active_tab = idx == s.active_terminal_idx;

        if s.terminal_renaming_tab == Some(idx) {
            tabs_row = tabs_row.child(
                input_box(
                    forge_text_input(
                        &s.terminal_rename_edit,
                        "term-tab-rename-input",
                        "Tab title",
                        12.0,
                        t,
                    )
                    .on_edit(|s: &mut ForgeAppState| &mut s.terminal_rename_edit)
                    .on_submit(move |s: &mut ForgeAppState, _tx| {
                        let next = s.terminal_rename_edit.text.clone();
                        s.rename_terminal_tab(idx, next);
                    }),
                    false,
                    t,
                )
                .w(140.0),
            );
            continue;
        }

        let pane_entries = tab.root.leaf_entries();
        let is_split_group = pane_entries.len() > 1;

        if !is_split_group {
            let pane_id = pane_entries
                .first()
                .map(|(pid, _)| pid.clone())
                .unwrap_or_else(|| tab.focused_pane_id.clone());
            let pane_meta = s.terminal_panes.get(&pane_id);
            let is_running = pane_meta.is_some_and(|p| p.running);
            let exit_nonzero = pane_meta.and_then(|p| p.exit_code).is_some_and(|code| code != 0);
            let label = tab.display_title(&s.terminal_panes);

            let mut inner = row()
                .gap(6.0)
                .items_center()
                .child(status_dot(
                    5.5,
                    if is_running {
                        t.added
                    } else if exit_nonzero {
                        t.deleted
                    } else {
                        t.text_muted
                    },
                    t,
                ))
                .child(
                    text(label)
                        .font(type_::LABEL)
                        .color(if is_active_tab {
                            c(t.text)
                        } else {
                            c(t.text_muted)
                        })
                        .max_w(160.0)
                        .truncate(),
                );

            if s.terminal_tabs.len() > 1 {
                inner = inner.child(
                    el().key(format!("term-tab-close-{idx}"))
                        .w(16.0)
                        .h(16.0)
                        .center()
                        .radius(t.radius_sm)
                        .hover_fill(c(t.danger_bg))
                        .cursor(Cursor::Pointer)
                        .on_press(move |s: &mut ForgeAppState| s.close_terminal_tab(idx))
                        .child(icon(Icon::Close, 10.0, t.text_muted)),
                );
            }

            tabs_row = tabs_row.child(
                el().key(format!("term-tab-{idx}"))
                    .h(26.0)
                    .px(9.0)
                    .center()
                    .radius(t.radius_sm)
                    .fill(if is_active_tab {
                        c(t.bg_subtle)
                    } else {
                        Color::TRANSPARENT
                    })
                    .hover_fill(c(t.bg_hover))
                    .border_sides(
                        [0.0, 0.0, if is_active_tab { 2.0 } else { 0.0 }, 0.0],
                        c(t.accent),
                    )
                    .cursor(Cursor::Pointer)
                    .on_press(move |s: &mut ForgeAppState, tx: &mut Tx| {
                        s.select_terminal_tab(idx);
                        s.ensure_active_terminal_started();
                        s.terminal_focused = true;
                        if let Some(pid) = s.active_terminal_pane_id() {
                            tx.focus_when_shown(format!("term-pane-{pid}"), true);
                        }
                    })
                    .child(inner),
            );
        } else {
            // Split group: shared subtle container pill with one visible tab entry per pane
            let mut group_row = row()
                .key(format!("term-tab-group-{idx}"))
                .h(26.0)
                .px(2.0)
                .gap(2.0)
                .items_center()
                .radius(t.radius_sm)
                .fill(c(t.bg_subtle))
                .border(
                    1.0,
                    if is_active_tab {
                        c(t.border_strong)
                    } else {
                        c(t.border_muted)
                    },
                );

            for (pos, (pane_id, split_dir)) in pane_entries.into_iter().enumerate() {
                if pos > 0 {
                    let conn_icon = match split_dir {
                        Some(SplitDirection::Vertical) => Icon::SplitDown,
                        _ => Icon::SplitRight,
                    };
                    group_row = group_row.child(
                        el().px(1.0)
                            .center()
                            .child(icon(conn_icon, 10.0, t.text_muted)),
                    );
                }

                let is_focused_pane = is_active_tab && tab.focused_pane_id == pane_id;
                let pane_meta = s.terminal_panes.get(&pane_id);
                let is_running = pane_meta.is_some_and(|p| p.running);
                let exit_nonzero = pane_meta.and_then(|p| p.exit_code).is_some_and(|code| code != 0);
                let pane_label = pane_meta
                    .map(|p| {
                        if !p.title.trim().is_empty() {
                            p.title.clone()
                        } else {
                            p.shell_label.clone()
                        }
                    })
                    .unwrap_or_else(|| tab.title.clone());

                let pid_select = pane_id.clone();
                let pid_close = pane_id.clone();

                let entry = el()
                    .key(format!("term-tab-pane-{pane_id}"))
                    .h(22.0)
                    .px(7.0)
                    .center()
                    .radius(t.radius_sm)
                    .fill(if is_focused_pane {
                        c(t.surface_elevated)
                    } else {
                        Color::TRANSPARENT
                    })
                    .hover_fill(c(t.bg_hover))
                    .border_sides(
                        [0.0, 0.0, if is_focused_pane { 2.0 } else { 0.0 }, 0.0],
                        c(t.accent),
                    )
                    .cursor(Cursor::Pointer)
                    .on_press(move |s: &mut ForgeAppState, tx: &mut Tx| {
                        s.select_terminal_tab(idx);
                        s.focus_terminal_pane(&pid_select);
                        s.ensure_active_terminal_started();
                        tx.focus_when_shown(format!("term-pane-{pid_select}"), true);
                    })
                    .child(
                        row()
                            .gap(5.0)
                            .items_center()
                            .child(status_dot(
                                5.0,
                                if is_running {
                                    t.added
                                } else if exit_nonzero {
                                    t.deleted
                                } else {
                                    t.text_muted
                                },
                                t,
                            ))
                            .child(
                                text(pane_label)
                                    .font(type_::LABEL)
                                    .color(if is_focused_pane {
                                        c(t.text)
                                    } else {
                                        c(t.text_muted)
                                    })
                                    .max_w(120.0)
                                    .truncate(),
                            )
                            .child(
                                el().key(format!("term-tab-pane-close-{pane_id}"))
                                    .w(15.0)
                                    .h(15.0)
                                    .center()
                                    .radius(t.radius_sm)
                                    .hover_fill(c(t.danger_bg))
                                    .cursor(Cursor::Pointer)
                                    .on_press(move |s: &mut ForgeAppState| {
                                        s.select_terminal_tab(idx);
                                        s.close_terminal_pane(&pid_close);
                                    })
                                    .child(icon(Icon::Close, 9.5, t.text_muted)),
                            ),
                    );

                group_row = group_row.child(entry);
            }

            tabs_row = tabs_row.child(group_row);
        }
    }

    // Split `+` / `v` launch profile button (VS Code / Zed style)
    let launch_group = row()
        .gap(0.0)
        .items_center()
        .radius(t.radius_sm)
        .border(1.0, c(t.border_muted))
        .fill(c(t.surface_elevated))
        .child(
            el().key("term-tab-add")
                .h(25.0)
                .w(24.0)
                .center()
                .hover_fill(c(t.bg_hover))
                .cursor(Cursor::Pointer)
                .help(s.i18n.t(s.locale, "uiText.newTerminalTooltip"))
                .on_press(|s: &mut ForgeAppState| s.add_terminal_tab())
                .child(icon(Icon::Plus, 12.0, t.text)),
        )
        .child(el().w(1.0).h(15.0).fill(c(t.border_muted)))
        .child(
            el().key("term-launch-dd")
                .h(25.0)
                .w(18.0)
                .center()
                .hover_fill(c(t.bg_hover))
                .cursor(Cursor::Pointer)
                .help(s.i18n.t(s.locale, "uiText.launchProfileTooltip"))
                .on_layout(|s: &mut ForgeAppState, rect: [f32; 4]| {
                    s.dropdown_anchors.insert(
                        DropdownId::TerminalLaunch,
                        crate::state::AnchorRect {
                            x: rect[0],
                            y: rect[1],
                            w: rect[2],
                            h: rect[3],
                        },
                    );
                })
                .on_press(|s: &mut ForgeAppState| {
                    s.refresh_shell_profiles_if_needed();
                    s.toggle_dropdown(DropdownId::TerminalLaunch);
                })
                .child(icon(Icon::ChevronDown, 10.0, t.text_muted)),
        );

    let header_actions = row()
        .gap(3.0)
        .items_center()
        .child(
            icon_btn(
                "term-split-h",
                Icon::SplitRight,
                s.i18n.t(s.locale, "uiText.splitRightShortcut"),
                false,
                false,
                t,
            )
            .on_press(|s: &mut ForgeAppState, tx: &mut Tx| {
                s.split_active_terminal_pane(SplitDirection::Horizontal);
                if let Some(pid) = s.active_terminal_pane_id() {
                    tx.focus_when_shown(format!("term-pane-{pid}"), true);
                }
            }),
        )
        .child(
            icon_btn(
                "term-split-v",
                Icon::SplitDown,
                s.i18n.t(s.locale, "uiText.splitDownTooltip"),
                false,
                false,
                t,
            )
            .on_press(|s: &mut ForgeAppState, tx: &mut Tx| {
                s.split_active_terminal_pane(SplitDirection::Vertical);
                if let Some(pid) = s.active_terminal_pane_id() {
                    tx.focus_when_shown(format!("term-pane-{pid}"), true);
                }
            }),
        )
        .child(
            icon_btn(
                "term-search-toggle",
                Icon::Search,
                s.i18n.t(s.locale, "uiText.findInTerminalShortcut"),
                s.terminal_search_open,
                false,
                t,
            )
            .on_press(|s: &mut ForgeAppState, tx: &mut Tx| {
                s.terminal_search_open = !s.terminal_search_open;
                if s.terminal_search_open {
                    tx.focus_when_shown("term-search-input", true);
                } else {
                    set_text_edit(&mut s.terminal_search_edit, "");
                    if let Some(pid) = s.active_terminal_pane_id() {
                        s.terminal_manager.clear_search(&pid);
                    }
                    s.terminal_search_match_idx = 0;
                    s.terminal_search_match_count = 0;
                    s.terminal_revision = s.terminal_revision.wrapping_add(1);
                }
            }),
        )
        .child(
            el().key("term-more-btn")
                .h(26.0)
                .w(26.0)
                .center()
                .radius(t.radius_sm)
                .hover_fill(c(t.bg_hover))
                .cursor(Cursor::Pointer)
                .help(s.i18n.t(s.locale, "uiText.terminalActionsTooltip"))
                .on_layout(|s: &mut ForgeAppState, rect: [f32; 4]| {
                    s.dropdown_anchors.insert(
                        DropdownId::TerminalPaneContext,
                        crate::state::AnchorRect {
                            x: rect[0],
                            y: rect[1],
                            w: rect[2],
                            h: rect[3],
                        },
                    );
                })
                .on_press(|s: &mut ForgeAppState| {
                    s.terminal_pane_ctx_pane_id = s.active_terminal_pane_id();
                    s.toggle_dropdown(DropdownId::TerminalPaneContext);
                })
                .child(icon(Icon::MoreVertical, 14.0, t.text_muted)),
        )
        .child(
            icon_btn(
                "term-clear-btn",
                Icon::Trash,
                s.i18n.t(s.locale, "terminal.clearBtn"),
                false,
                false,
                t,
            )
            .on_press(|s: &mut ForgeAppState| s.clear_active_terminal()),
        )
        .child(
            icon_btn(
                "term-max-btn",
                if s.terminal_maximized {
                    Icon::ChevronDown
                } else {
                    Icon::ChevronUp
                },
                if s.terminal_maximized {
                    s.i18n.t(s.locale, "uiText.restoreTerminalHeight")
                } else {
                    s.i18n.t(s.locale, "uiText.maximizeTerminalHeight")
                },
                s.terminal_maximized,
                false,
                t,
            )
            .on_press(|s: &mut ForgeAppState| s.terminal_maximized = !s.terminal_maximized),
        )
        .child(
            icon_btn(
                "close-terminal-drawer",
                Icon::Close,
                s.i18n.t(s.locale, "uiText.closeTerminalShortcut"),
                false,
                false,
                t,
            )
            .on_press(|s: &mut ForgeAppState| {
                s.terminal_open = false;
                s.terminal_focused = false;
            }),
        );

    let header = row()
        .w_full()
        .min_w(0.0)
        .justify_between()
        .items_center()
        .gap(8.0)
        .pb(5.0)
        .border_sides([0.0, 0.0, 1.0, 0.0], c(t.border_muted))
        .child(
            row()
                .min_w(0.0)
                .gap(6.0)
                .items_center()
                .child(icon(Icon::Terminal, 13.0, t.text_accent))
                .child(tabs_row)
                .child(launch_group),
        )
        .child(header_actions);

    let mut drawer = with_shadow(
        col().key("terminal-drawer")
            .w_full()
            .h(height)
            .min_h(140.0)
            .px(8.0)
            .pb(8.0)
            .pt(2.0)
            .gap(5.0)
            .fill(c(t.bg_panel))
            .border_sides([t.panel_border_width, 0.0, 0.0, 0.0], c(t.border)),
        t,
        t.shadow_sm_offset,
    )
    .child(top_resizer)
    .child(header);

    if s.terminal_search_open {
        let count_label = if s.terminal_search_match_count > 0 {
            format!(
                "{}/{}",
                s.terminal_search_match_idx, s.terminal_search_match_count
            )
        } else if s.terminal_search_edit.text.trim().is_empty() {
            String::new()
        } else {
            "0/0".to_string()
        };

        drawer = drawer.child(
            row()
                .w_full()
                .gap(6.0)
                .items_center()
                .px(6.0)
                .py(4.0)
                .radius(t.radius_sm)
                .fill(c(t.surface_elevated))
                .border(1.0, c(t.border_muted))
                .child(
                    input_box(
                        forge_text_input(
                            &s.terminal_search_edit,
                            "term-search-input",
                            s.i18n.t(s.locale, "uiText.findInTerminalPlaceholder"),
                            12.0,
                            t,
                        )
                        .on_edit(|s: &mut ForgeAppState| &mut s.terminal_search_edit)
                        .on_submit(|s: &mut ForgeAppState, _tx| {
                            if s.terminal_search_match_count == 0 {
                                s.update_terminal_search();
                            } else {
                                s.navigate_terminal_search(true);
                            }
                        }),
                        false,
                        t,
                    )
                    .grow(1.0),
                )
                .child(
                    text(count_label)
                        .font(type_::LABEL)
                        .color(c(t.text_muted)),
                )
                .child(
                    el().key("term-search-case")
                        .px(6.0)
                        .py(2.0)
                        .radius(t.radius_sm)
                        .fill(if s.terminal_search_case_sensitive {
                            c(t.bg_selected)
                        } else {
                            c(t.surface)
                        })
                        .border(
                            1.0,
                            if s.terminal_search_case_sensitive {
                                c(t.accent)
                            } else {
                                c(t.border_muted)
                            },
                        )
                        .cursor(Cursor::Pointer)
                        .help(s.i18n.t(s.locale, "uiText.caseSensitive"))
                        .on_press(|s: &mut ForgeAppState| {
                            s.terminal_search_case_sensitive = !s.terminal_search_case_sensitive;
                            s.update_terminal_search();
                        })
                        .child(text("Aa").font(type_::LABEL).color(c(t.text))),
                )
                .child(
                    icon_btn(
                        "term-search-prev",
                        Icon::ChevronUp,
                        s.i18n.t(s.locale, "uiText.prevMatch"),
                        false,
                        s.terminal_search_match_count == 0,
                        t,
                    )
                    .on_press(|s: &mut ForgeAppState| s.navigate_terminal_search(false)),
                )
                .child(
                    icon_btn(
                        "term-search-next",
                        Icon::ChevronDown,
                        s.i18n.t(s.locale, "uiText.nextMatch"),
                        false,
                        s.terminal_search_match_count == 0,
                        t,
                    )
                    .on_press(|s: &mut ForgeAppState| s.navigate_terminal_search(true)),
                )
                .child(
                    icon_btn(
                        "term-search-close",
                        Icon::Close,
                        s.i18n.t(s.locale, "uiText.closeSearch"),
                        false,
                        false,
                        t,
                    )
                    .on_press(|s: &mut ForgeAppState| {
                        s.terminal_search_open = false;
                        set_text_edit(&mut s.terminal_search_edit, "");
                        if let Some(pid) = s.active_terminal_pane_id() {
                            s.terminal_manager.clear_search(&pid);
                        }
                        s.terminal_search_match_idx = 0;
                        s.terminal_search_match_count = 0;
                        s.terminal_revision = s.terminal_revision.wrapping_add(1);
                    }),
                ),
        );
    }

    let body = if let Some(tab) = s.active_terminal_tab() {
        let show_pane_header = tab.pane_ids().len() > 1;
        render_pane_node(s, &tab.root, &tab.focused_pane_id, show_pane_header, Vec::new(), t)
    } else {
        el().w_full().grow(1.0).min_h(0.0)
    };

    drawer.child(body)
}
