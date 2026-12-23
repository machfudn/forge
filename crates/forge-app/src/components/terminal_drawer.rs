use crate::components::icons::{icon, Icon};
use crate::components::{
    badge_pill, dropdown::dropdown_trigger, forge_text_input, icon_btn, input_box, primary_btn,
    secondary_btn, status_dot, with_shadow,
};
use crate::state::{c, DropdownId, ForgeAppState};
use crate::utils::set_text_edit;
use forge_theme::ForgeTokens;
use rune::tok::type_;
use rune::{col, el, row, text, Cursor, Drag, El, Key, KeyEvent, Phase, ScrollSpec, Tx};

fn parse_ansi_line_spans(raw: &str, t: ForgeTokens) -> (String, Vec<rune::Span>) {
    let mut plain = String::with_capacity(raw.len());
    let mut spans = Vec::new();
    let mut current_color: Option<[f32; 4]> = None;
    let mut rest = raw;
    while let Some(esc) = rest.find("\x1b[") {
        if esc > 0 {
            let chunk = &rest[..esc];
            let start = plain.len();
            plain.push_str(chunk);
            let end = plain.len();
            if let Some(col_fg) = current_color {
                if start < end {
                    spans.push(rune::Span::new(start, end).color(c(col_fg)));
                }
            }
        }
        let after = &rest[esc + 2..];
        if let Some(m_pos) = after.find('m') {
            let code = &after[..m_pos];
            current_color = match code {
                "0" | "" => None,
                "31" | "91" => Some(t.deleted),
                "32" | "92" => Some(t.added),
                "33" | "93" => Some(t.warning),
                "34" | "94" | "36" | "96" => Some(t.accent),
                _ => current_color,
            };
            rest = &after[m_pos + 1..];
        } else {
            let start = plain.len();
            plain.push_str(rest);
            let end = plain.len();
            if let Some(col_fg) = current_color {
                if start < end {
                    spans.push(rune::Span::new(start, end).color(c(col_fg)));
                }
            }
            return (plain, spans);
        }
    }
    if !rest.is_empty() {
        let start = plain.len();
        plain.push_str(rest);
        let end = plain.len();
        if let Some(col_fg) = current_color {
            if start < end {
                spans.push(rune::Span::new(start, end).color(c(col_fg)));
            }
        }
    }
    (plain, spans)
}

pub fn terminal_drawer(s: &ForgeAppState, win_size: (f32, f32), t: ForgeTokens) -> El {
    let max_h = (win_size.1 - 180.0).max(180.0);
    let height = if s.terminal_maximized {
        (max_h * 0.78).clamp(240.0, max_h)
    } else {
        s.terminal_height.clamp(130.0, max_h)
    };

    let active_tab = s.active_terminal_tab();
    let active_lines: Vec<String> = active_tab
        .map(|tab| tab.lines.clone())
        .unwrap_or_else(|| s.terminal_lines.clone());
    let active_running = active_tab.is_some_and(|tab| tab.running);
    let active_cwd = active_tab
        .map(|tab| tab.cwd.clone())
        .filter(|cwd| !cwd.is_empty())
        .unwrap_or_else(|| s.repo_path.clone());
    let active_shell = active_tab
        .map(|tab| tab.shell_kind.clone())
        .unwrap_or_else(|| s.terminal_shell.clone());
    let search_q = s.terminal_search_edit.text.trim().to_ascii_lowercase();

    let output_col = rune::memo(
        "terminal-output",
        (
            s.terminal_revision,
            s.active_terminal_idx,
            search_q.clone(),
            s.skin as u8,
            s.theme_mode as u8,
            s.locale as u8,
        ),
        || {
            let mut output_col = col().gap(2.0).w_full().min_w(0.0);
            if active_lines.is_empty() {
                output_col = output_col.child(
                    text(s.i18n.t(s.locale, "terminal.emptyHint"))
                        .font(type_::BODY)
                        .color(c(t.text_muted))
                        .w_full()
                        .min_w(0.0)
                        .wrap(),
                );
            } else {
                let mut shown = 0usize;
                for (idx, line) in active_lines.iter().enumerate() {
                    if !search_q.is_empty() && !line.to_ascii_lowercase().contains(&search_q) {
                        continue;
                    }
                    shown += 1;
                    let (plain, spans) = parse_ansi_line_spans(line, t);
                    let mut line_txt = text(plain).key(format!("term-line-{idx}")).font(type_::BODY).color(c(t.text));
                    if !spans.is_empty() {
                        line_txt = line_txt.spans(spans);
                    }
                    output_col = output_col.child(line_txt);
                }
                if shown == 0 && !search_q.is_empty() {
                    output_col = output_col.child(
                        text("No matching terminal output lines")
                            .font(type_::BODY)
                            .color(c(t.text_muted)),
                    );
                }
            }
            output_col
        },
    );

    let top_resizer = el()
        .key("terminal-resizer")
        .w_full()
        .h(7.0)
        .center()
        .hover_fill(c(t.accent_soft))
        .cursor(Cursor::ResizeRow)
        .on_drag(|s: &mut ForgeAppState, drag: &mut Drag, _tx: &mut Tx| {
            match drag.phase {
                Phase::Down => {
                    s.terminal_maximized = false;
                    drag.data = s.terminal_height;
                }
                Phase::Move => {
                    let max_t = (s.window_size[1] - 180.0).max(180.0);
                    s.terminal_height = (drag.data - drag.dy).clamp(130.0, max_t);
                }
                Phase::Up => {
                    if !drag.cancelled() {
                        s.persist_prefs();
                    } else {
                        s.terminal_height = drag.data;
                    }
                }
            }
        })
        .child(el().w(44.0).h(2.0).radius(t.radius_pill).fill(c(t.border_muted)));

    let mut tabs_row = row().min_w(0.0).flex_wrap().gap(4.0).items_center();
    for (idx, tab) in s.terminal_tabs.iter().enumerate() {
        let is_active = idx == s.active_terminal_idx;
        let mut inner = row()
            .gap(6.0)
            .items_center()
            .child(status_dot(
                6.0,
                if tab.running {
                    t.warning
                } else if tab.exit_code.is_some_and(|code| code != 0) {
                    t.deleted
                } else {
                    t.added
                },
                t,
            ))
            .child(
                text(tab.title.clone())
                    .font(type_::LABEL)
                    .color(if is_active { c(t.text) } else { c(t.text_muted) }),
            );
        if s.terminal_tabs.len() > 1 {
            inner = inner.child(
                el().key(format!("term-tab-close-{idx}"))
                    .px(3.0)
                    .radius(t.radius_sm)
                    .hover_fill(c(t.danger_bg))
                    .cursor(Cursor::Pointer)
                    .on_press(move |s: &mut ForgeAppState| s.close_terminal_tab(idx))
                    .child(icon(Icon::Close, 10.0, t.text_muted)),
            );
        }
        tabs_row = tabs_row.child(
            el().key(format!("term-tab-{idx}"))
                .h(24.0)
                .px(8.0)
                .center()
                .radius(t.radius_sm)
                .fill(if is_active { c(t.bg_selected) } else { c(t.surface_elevated) })
                .hover_fill(c(t.bg_hover))
                .border(1.0, if is_active { c(t.accent) } else { c(t.border_muted) })
                .cursor(Cursor::Pointer)
                .on_press(move |s: &mut ForgeAppState| {
                    s.active_terminal_idx = idx;
                    if let Some(tab) = s.terminal_tabs.get(idx) {
                        s.terminal_lines = tab.lines.clone();
                        s.terminal_shell = tab.shell_kind.clone();
                    }
                    s.terminal_revision = s.terminal_revision.wrapping_add(1);
                })
                .child(inner),
        );
    }
    tabs_row = tabs_row.child(
        icon_btn("term-tab-add", Icon::Plus, "New terminal tab", false, false, t)
            .on_press(|s: &mut ForgeAppState| s.add_terminal_tab()),
    );

    let cwd_copy = active_cwd.clone();
    let cwd_click_copy = active_cwd.clone();
    let out_copy = active_lines.join("\n");
    let mut header_actions = row()
        .flex_wrap()
        .gap(4.0)
        .items_center()
        .child(
            icon_btn("term-copy-cwd", Icon::Folder, "Copy working directory", false, false, t)
                .on_press(move |s: &mut ForgeAppState, tx: &mut Tx| {
                    tx.copy(cwd_copy.clone());
                    s.set_status("Copied terminal working directory", false);
                }),
        )
        .child(
            icon_btn("term-copy-output", Icon::Copy, "Copy terminal output", false, false, t)
                .on_press(move |s: &mut ForgeAppState, tx: &mut Tx| {
                    tx.copy(out_copy.clone());
                    s.set_status("Copied terminal output", false);
                }),
        )
        .child(
            icon_btn(
                "term-search-toggle",
                Icon::Search,
                "Search terminal output",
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
                }
            }),
        )
        .child(
            secondary_btn("term-quick-status", "git status", t).on_press(|s: &mut ForgeAppState| {
                let waker = s.ui_waker.clone();
                s.run_terminal_cmd_async("git status -s", waker);
            }),
        );

    if active_running {
        header_actions = header_actions.child(
            secondary_btn("term-kill-btn", "Kill", t)
                .on_press(|s: &mut ForgeAppState| s.kill_active_terminal()),
        );
    }

    header_actions = header_actions
        .child(
            icon_btn(
                "term-clear-btn",
                Icon::Trash,
                s.i18n.t(s.locale, "terminal.clearBtn"),
                false,
                false,
                t,
            )
            .on_press(|s: &mut ForgeAppState| {
                if let Some(tab) = s.active_terminal_tab_mut() {
                    tab.lines.clear();
                }
                s.terminal_lines.clear();
                s.terminal_revision = s.terminal_revision.wrapping_add(1);
            }),
        )
        .child(
            icon_btn(
                "term-max-btn",
                if s.terminal_maximized {
                    Icon::ChevronDown
                } else {
                    Icon::ChevronUp
                },
                "Toggle terminal height",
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
                "Close terminal",
                false,
                false,
                t,
            )
            .on_press(|s: &mut ForgeAppState| s.terminal_open = false),
        );

    let header = row()
        .w_full()
        .min_w(0.0)
        .flex_wrap()
        .justify_between()
        .items_center()
        .gap(8.0)
        .pb(6.0)
        .border_sides([0.0, 0.0, 1.0, 0.0], c(t.border_muted))
        .child(
            row()
                .min_w(0.0)
                .flex_wrap()
                .gap(8.0)
                .items_center()
                .child(icon(Icon::Terminal, 14.0, t.text_accent))
                .child(text(s.i18n.t(s.locale, "terminal.title")).font(type_::TITLE).color(c(t.text)))
                .child(dropdown_trigger(
                    "term-shell-dd",
                    DropdownId::TerminalShell,
                    &active_shell,
                    s.open_dropdown == Some(DropdownId::TerminalShell),
                    t,
                    |s| s.toggle_dropdown(DropdownId::TerminalShell),
                ))
                .child(tabs_row)
                .child(
                    el().key("term-cwd-pill")
                        .max_w(220.0)
                        .min_w(0.0)
                        .px(6.0)
                        .py(2.0)
                        .radius(t.radius_sm)
                        .fill(c(t.surface))
                        .hover_fill(c(t.bg_hover))
                        .border(1.0, c(t.border_muted))
                        .cursor(Cursor::Pointer)
                        .on_press(move |s: &mut ForgeAppState, tx: &mut Tx| {
                            tx.copy(cwd_click_copy.clone());
                            s.set_status("Copied terminal working directory", false);
                        })
                        .child(
                            text(active_cwd)
                                .font(type_::LABEL)
                                .color(c(t.text_muted))
                                .truncate_middle(),
                        ),
                ),
        )
        .child(header_actions);

    let input_bar = row()
        .w_full()
        .min_w(0.0)
        .gap(8.0)
        .items_center()
        .child(badge_pill("$", t.bg_subtle, t.text_accent, t.border_muted, t))
        .child(
            input_box(
                forge_text_input(
                    &s.terminal_input_edit,
                    "term-cmd-input",
                    s.i18n.t(s.locale, "terminal.inputPlaceholder"),
                    13.0,
                    t,
                )
                .on_edit(|s: &mut ForgeAppState| &mut s.terminal_input_edit)
                .on_submit(|s: &mut ForgeAppState, _tx| {
                    let cmd = s.terminal_input_edit.text.trim().to_string();
                    if !cmd.is_empty() {
                        let waker = s.ui_waker.clone();
                        s.run_terminal_cmd_async(&cmd, waker);
                        set_text_edit(&mut s.terminal_input_edit, "");
                    }
                })
                .on_key_up(|s: &mut ForgeAppState, e: &KeyEvent, _tx| match e.key {
                    Key::Up => {
                        s.terminal_history_prev();
                        true
                    }
                    Key::Down => {
                        s.terminal_history_next();
                        true
                    }
                    Key::Tab => {
                        s.terminal_tab_complete();
                        true
                    }
                    _ => false,
                }),
                false,
                t,
            )
            .grow(1.0),
        )
        .child(
            primary_btn("term-run-cmd-btn", s.i18n.t(s.locale, "terminal.runBtn"), active_running, t)
                .on_press(|s: &mut ForgeAppState| {
                    let cmd = s.terminal_input_edit.text.trim().to_string();
                    if !cmd.is_empty() {
                        let waker = s.ui_waker.clone();
                        s.run_terminal_cmd_async(&cmd, waker);
                        set_text_edit(&mut s.terminal_input_edit, "");
                    }
                }),
        );

    let mut drawer = with_shadow(
        col().key("terminal-drawer")
            .w_full()
            .h(height)
            .min_h(130.0)
            .px(10.0)
            .pb(10.0)
            .pt(2.0)
            .gap(6.0)
            .fill(c(t.bg_panel))
            .border_sides([t.panel_border_width, 0.0, 0.0, 0.0], c(t.border)),
        t,
        t.shadow_sm_offset,
    )
        .child(top_resizer)
        .child(header);

    if s.terminal_search_open {
        drawer = drawer.child(
            row()
                .w_full()
                .gap(6.0)
                .items_center()
                .child(
                    input_box(
                        forge_text_input(
                            &s.terminal_search_edit,
                            "term-search-input",
                            "Filter terminal output...",
                            12.0,
                            t,
                        )
                        .on_edit(|s: &mut ForgeAppState| &mut s.terminal_search_edit),
                        false,
                        t,
                    )
                    .grow(1.0),
                )
                .child(
                    secondary_btn("term-search-clear", "Clear", t)
                        .on_press(|s: &mut ForgeAppState| set_text_edit(&mut s.terminal_search_edit, "")),
                ),
        );
    }

    let mut quick_chips = row().w_full().min_w(0.0).flex_wrap().gap(6.0).items_center();
    for (qi, qcmd) in [
        "git status -s",
        "git diff --stat",
        "git log -n 5 --oneline",
        "git branch -vv",
    ]
    .iter()
    .enumerate()
    {
        let cmd_str = (*qcmd).to_string();
        quick_chips = quick_chips.child(
            el().key(format!("term-quick-chip-{qi}"))
                .px(8.0)
                .py(3.0)
                .radius(t.radius_pill)
                .fill(c(t.surface_elevated))
                .hover_fill(c(t.bg_selected))
                .border(1.0, c(t.border_muted))
                .cursor(if active_running { Cursor::NotAllowed } else { Cursor::Pointer })
                .disabled(active_running)
                .on_press(move |s: &mut ForgeAppState| {
                    let waker = s.ui_waker.clone();
                    s.run_terminal_cmd_async(&cmd_str, waker);
                })
                .child(text(*qcmd).font(type_::LABEL).color(c(t.text_secondary))),
        );
    }

    drawer
        .child(quick_chips)
        .child(
            col()
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .padding(6.0)
                .fill(c(t.bg_input))
                .border(1.0, c(t.border_muted))
                .scroll(ScrollSpec::default())
                .child(output_col),
        )
        .child(input_bar)
}
