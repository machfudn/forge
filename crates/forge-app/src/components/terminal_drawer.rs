use crate::components::icons::{icon, Icon};
use crate::components::{dropdown::dropdown_trigger, icon_btn, primary_btn, secondary_btn, with_shadow};
use crate::state::{c, DropdownId, ForgeAppState};
use crate::utils::set_text_edit;
use forge_theme::ForgeTokens;
use rune::tok::type_;
use rune::{col, el, row, text, text_input, El, ScrollSpec};

struct AnsiSpan {
    text: String,
    color: Option<[f32; 4]>,
}

fn parse_ansi_line(raw: &str, t: ForgeTokens) -> Vec<AnsiSpan> {
    let mut out = Vec::new();
    let mut current_color: Option<[f32; 4]> = None;
    let mut rest = raw;
    while let Some(esc) = rest.find("\x1b[") {
        if esc > 0 {
            out.push(AnsiSpan {
                text: rest[..esc].to_string(),
                color: current_color,
            });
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
            out.push(AnsiSpan {
                text: rest.to_string(),
                color: current_color,
            });
            return out;
        }
    }
    if !rest.is_empty() {
        out.push(AnsiSpan {
            text: rest.to_string(),
            color: current_color,
        });
    }
    if out.is_empty() {
        out.push(AnsiSpan {
            text: String::new(),
            color: None,
        });
    }
    out
}

pub fn terminal_drawer(s: &ForgeAppState, t: ForgeTokens) -> El {
    let height = if s.terminal_maximized { 380.0 } else { 210.0 };

    let mut output_col = col().gap(2.0).w_full();
    if s.terminal_lines.is_empty() {
        output_col = output_col.child(
            text(s.i18n.t(s.locale, "terminal.emptyHint"))
                .font(type_::BODY)
                .color(c(t.text_muted)),
        );
    } else {
        for (idx, line) in s.terminal_lines.iter().enumerate() {
            let spans = parse_ansi_line(line, t);
            let mut line_row = row().key(format!("term-line-{idx}")).w_full().gap(0.0);
            for span in spans {
                let col_rgba = span.color.unwrap_or(t.text);
                line_row = line_row.child(text(span.text).font(type_::BODY).color(c(col_rgba)));
            }
            output_col = output_col.child(line_row);
        }
    }

    let header = row()
        .w_full()
        .justify_between()
        .items_center()
        .pb(6.0)
        .border_sides([0.0, 0.0, 1.0, 0.0], c(t.border_muted))
        .child(
            row()
                .gap(8.0)
                .items_center()
                .child(icon(Icon::Terminal, 14.0, t.text_accent))
                .child(text(s.i18n.t(s.locale, "terminal.title")).font(type_::TITLE).color(c(t.text)))
                .child(dropdown_trigger(
                    "term-shell-dd",
                    DropdownId::TerminalShell,
                    &s.terminal_shell,
                    s.open_dropdown == Some(DropdownId::TerminalShell),
                    t,
                    |s| s.toggle_dropdown(DropdownId::TerminalShell),
                )),
        )
        .child(
            row()
                .gap(6.0)
                .items_center()
                .child(
                    secondary_btn("term-quick-status", "git status", t)
                        .on_press(|s: &mut ForgeAppState| s.run_terminal_sample("git status -s")),
                )
                .child(
                    secondary_btn("term-clear-btn", s.i18n.t(s.locale, "terminal.clearBtn"), t)
                        .on_press(|s: &mut ForgeAppState| s.terminal_lines.clear()),
                )
                .child(
                    icon_btn(
                        "term-max-btn",
                        if s.terminal_maximized { Icon::ChevronDown } else { Icon::ChevronUp },
                        "Toggle terminal height",
                        s.terminal_maximized,
                        false,
                        t,
                    )
                    .on_press(|s: &mut ForgeAppState| s.terminal_maximized = !s.terminal_maximized),
                )
                .child(
                    icon_btn("close-terminal-drawer", Icon::Close, "Close terminal", false, false, t)
                        .on_press(|s: &mut ForgeAppState| s.terminal_open = false),
                ),
        );

    let input_bar = row()
        .w_full()
        .gap(8.0)
        .items_center()
        .child(
            el().grow(1.0)
                .padding(6.0)
                .radius(t.radius_sm)
                .fill(c(t.bg_input))
                .border(t.control_border_width, c(t.border))
                .child(
                    text_input(&s.terminal_input_edit, rune::TextStyle::new(13.0, 400.0))
                        .key("term-cmd-input")
                        .single_line()
                        .placeholder(s.i18n.t(s.locale, "terminal.inputPlaceholder"), c(t.text_muted))
                        .on_edit(|s: &mut ForgeAppState| &mut s.terminal_input_edit)
                        .on_submit(|s: &mut ForgeAppState, _tx| {
                            let cmd = s.terminal_input_edit.text.trim().to_string();
                            if !cmd.is_empty() {
                                s.run_terminal_sample(&cmd);
                                set_text_edit(&mut s.terminal_input_edit, "");
                            }
                        }),
                ),
        )
        .child(
            primary_btn("term-run-cmd-btn", s.i18n.t(s.locale, "terminal.runBtn"), false, t)
                .on_press(|s: &mut ForgeAppState| {
                    let cmd = s.terminal_input_edit.text.trim().to_string();
                    if !cmd.is_empty() {
                        s.run_terminal_sample(&cmd);
                        set_text_edit(&mut s.terminal_input_edit, "");
                    }
                }),
        );

    with_shadow(
        col().key("terminal-drawer")
            .w_full()
            .h(height)
            .padding(10.0)
            .gap(8.0)
            .fill(c(t.bg_panel))
            .border_sides([t.panel_border_width, 0.0, 0.0, 0.0], c(t.border)),
        t,
        t.shadow_sm_offset,
    )
        .child(header)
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
