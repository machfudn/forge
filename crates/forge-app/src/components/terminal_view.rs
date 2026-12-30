use crate::components::icons::{icon, Icon};
use crate::components::status_dot;
use crate::state::{c, ForgeAppState, SplitDirection};
use forge_core::terminal::{SelectionType, TermCell, TermColor, TermSnapshot, TerminalCursorStyle};
use forge_theme::{ForgeTokens, Rgba, TerminalPalette};
use rune::tok::type_;
use rune::{col, el, row, text, Color, Cursor, Drag, El, Family, Key, KeyEvent, Phase, Span, TextStyle, Tx};

fn xterm_256_to_rgba(idx: u8, pal: &TerminalPalette) -> Rgba {
    if idx < 16 {
        return pal.ansi[idx as usize];
    }
    if idx >= 232 {
        let gray = (8u16 + (idx as u16 - 232) * 10) as f32 / 255.0;
        return [gray, gray, gray, 1.0];
    }
    let v = idx - 16;
    let r_i = v / 36;
    let g_i = (v % 36) / 6;
    let b_i = v % 6;
    let ch = |n: u8| -> f32 {
        if n == 0 {
            0.0
        } else {
            (55u16 + n as u16 * 40) as f32 / 255.0
        }
    };
    [ch(r_i), ch(g_i), ch(b_i), 1.0]
}

fn resolve_term_color(col: TermColor, pal: &TerminalPalette, is_fg: bool) -> Rgba {
    let mut out = match col {
        TermColor::DefaultFg => pal.fg,
        TermColor::DefaultBg => pal.bg,
        TermColor::Indexed(i) => xterm_256_to_rgba(i, pal),
        TermColor::Rgb(r, g, b) => [r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0, 1.0],
    };
    if is_fg {
        out[3] = 1.0;
    }
    out
}

fn cell_colors(cell: &TermCell, pal: &TerminalPalette) -> (Rgba, Rgba) {
    let mut fg = resolve_term_color(cell.fg, pal, true);
    let mut bg = resolve_term_color(cell.bg, pal, false);
    if cell.inverse {
        std::mem::swap(&mut fg, &mut bg);
    }
    if cell.dim {
        fg[3] = 0.65;
    }
    (fg, bg)
}

fn rgba_to_rune(r: Rgba) -> Color {
    c(r)
}

fn same_rgba(a: Rgba, b: Rgba) -> bool {
    (a[0] - b[0]).abs() < 0.002
        && (a[1] - b[1]).abs() < 0.002
        && (a[2] - b[2]).abs() < 0.002
        && (a[3] - b[3]).abs() < 0.002
}

/// Converts a `rune::KeyEvent` into raw VT/ANSI bytes to write into the PTY.
pub fn key_event_to_pty_bytes(e: &KeyEvent, app_cursor_mode: bool) -> Option<Vec<u8>> {
    let ctrl = e.mods.ctrl;
    let alt = e.mods.alt;
    let shift = e.mods.shift;

    let mut bytes: Vec<u8> = match &e.key {
        Key::Enter => vec![b'\r'],
        Key::Backspace => {
            if alt {
                vec![0x1b, 0x7f]
            } else {
                vec![0x7f]
            }
        }
        Key::Tab => {
            if shift {
                b"\x1b[Z".to_vec()
            } else {
                vec![b'\t']
            }
        }
        Key::Escape => vec![0x1b],
        Key::Up => {
            if app_cursor_mode {
                b"\x1bOA".to_vec()
            } else {
                b"\x1b[A".to_vec()
            }
        }
        Key::Down => {
            if app_cursor_mode {
                b"\x1bOB".to_vec()
            } else {
                b"\x1b[B".to_vec()
            }
        }
        Key::Right => {
            if app_cursor_mode {
                b"\x1bOC".to_vec()
            } else {
                b"\x1b[C".to_vec()
            }
        }
        Key::Left => {
            if app_cursor_mode {
                b"\x1bOD".to_vec()
            } else {
                b"\x1b[D".to_vec()
            }
        }
        Key::Home => {
            if app_cursor_mode {
                b"\x1bOH".to_vec()
            } else {
                b"\x1b[H".to_vec()
            }
        }
        Key::End => {
            if app_cursor_mode {
                b"\x1bOF".to_vec()
            } else {
                b"\x1b[F".to_vec()
            }
        }
        Key::PageUp => b"\x1b[5~".to_vec(),
        Key::PageDown => b"\x1b[6~".to_vec(),
        Key::Delete => b"\x1b[3~".to_vec(),
        Key::Insert => b"\x1b[2~".to_vec(),
        Key::Function(n) => match n {
            1 => b"\x1bOP".to_vec(),
            2 => b"\x1bOQ".to_vec(),
            3 => b"\x1bOR".to_vec(),
            4 => b"\x1bOS".to_vec(),
            5 => b"\x1b[15~".to_vec(),
            6 => b"\x1b[17~".to_vec(),
            7 => b"\x1b[18~".to_vec(),
            8 => b"\x1b[19~".to_vec(),
            9 => b"\x1b[20~".to_vec(),
            10 => b"\x1b[21~".to_vec(),
            11 => b"\x1b[23~".to_vec(),
            12 => b"\x1b[24~".to_vec(),
            _ => return None,
        },
        Key::Text(s) => {
            if ctrl && !alt && s.chars().count() == 1 {
                if let Some(ch) = s.chars().next() {
                    let lower = ch.to_ascii_lowercase();
                    let ctrl_byte = match lower {
                        'a'..='z' => Some((lower as u8) - b'a' + 1),
                        '@' | ' ' => Some(0x00),
                        '[' => Some(0x1b),
                        '\\' => Some(0x1c),
                        ']' => Some(0x1d),
                        '^' => Some(0x1e),
                        '_' => Some(0x1f),
                        _ => None,
                    };
                    if let Some(b) = ctrl_byte {
                        return Some(vec![b]);
                    }
                }
            }
            if alt && s.len() == 1 {
                let mut v = vec![0x1b];
                v.extend_from_slice(s.as_bytes());
                return Some(v);
            }
            s.as_bytes().to_vec()
        }
        _ => return None,
    };

    if alt && !matches!(e.key, Key::Backspace | Key::Text(_)) && !bytes.starts_with(&[0x1b]) {
        bytes.insert(0, 0x1b);
    }
    Some(bytes)
}

fn cell_metrics(font_size: f32) -> (f32, f32) {
    let fs = font_size.clamp(10.0, 22.0);
    let cell_w = (fs * 0.60).max(6.0);
    let cell_h = (fs * 1.38).max(14.0);
    (cell_w, cell_h)
}

fn term_text_style(font_size: f32, cell_h: f32, font_family: &str) -> TextStyle {
    let fam = if font_family.trim().is_empty() {
        Family::SystemMono
    } else {
        Family::intern(font_family)
    };
    TextStyle::new(font_size, 400.0)
        .family(fam)
        .lh(cell_h)
}

pub fn terminal_pane_view(
    s: &ForgeAppState,
    pane_id: &str,
    is_focused: bool,
    show_pane_header: bool,
    t: ForgeTokens,
) -> El {
    let pal = t.terminal_palette(s.skin, s.theme_mode);
    let font_size = s.terminal_settings.font_size.clamp(10.0, 22.0);
    let cursor_style = s.terminal_settings.cursor_style;
    let (cell_w, cell_h) = cell_metrics(font_size);
    let (font_family_name, _is_auto_font) = s.pane_effective_font(pane_id);
    let snap: Option<TermSnapshot> = s.terminal_manager.snapshot(pane_id);
    let pane_meta = s.terminal_panes.get(pane_id);
    let running = pane_meta.is_some_and(|p| p.running);
    let exit_code = pane_meta.and_then(|p| p.exit_code);
    let exit_nonzero = exit_code.is_some_and(|code| code != 0);
    let pane_title = pane_meta
        .map(|p| {
            if !p.title.trim().is_empty() {
                p.title.clone()
            } else {
                p.shell_label.clone()
            }
        })
        .unwrap_or_else(|| "Terminal".to_string());
    let pane_key = format!("term-pane-{pane_id}");
    let pane_id_owned = pane_id.to_string();
    let app_cursor_mode = snap.as_ref().is_some_and(|sn| sn.app_cursor_mode);
    let bracketed_paste = snap.as_ref().is_some_and(|sn| sn.bracketed_paste);

    let pad_x = 8.0f32;
    let pad_y = 6.0f32;
    let has_scrollback = snap.as_ref().is_some_and(|sn| sn.history_size > 0);
    let pad_right = if has_scrollback { 16.0f32 } else { pad_x };

    let mut bg_layer = el().absolute(0.0, 0.0).w_full().h_full();
    let mut overlay_layer = el().absolute(0.0, 0.0).w_full().h_full();
    let mut content = col().w_full().grow(1.0).min_h(0.0).min_w(0.0).gap(0.0);

    if let Some(ref sn) = snap {
        let style = term_text_style(font_size, cell_h, &font_family_name);
        let draw_block_cursor = cursor_style == TerminalCursorStyle::Block && is_focused && sn.cursor.visible;

        // 1. Selection & search match highlights
        for &(row_i, cs, ce) in &sn.selection_ranges {
            let x = pad_x + cs as f32 * cell_w;
            let y = pad_y + row_i as f32 * cell_h;
            let w = (ce.saturating_sub(cs) + 1) as f32 * cell_w;
            bg_layer = bg_layer.child(
                el().absolute(x, y)
                    .size(w, cell_h)
                    .fill(rgba_to_rune(pal.selection_bg)),
            );
        }
        for h in &sn.search_highlights {
            let x = pad_x + h.col_start as f32 * cell_w;
            let y = pad_y + h.row as f32 * cell_h;
            let w = (h.col_end.saturating_sub(h.col_start) + 1) as f32 * cell_w;
            let col_bg = if h.is_active {
                pal.match_active_bg
            } else {
                pal.match_bg
            };
            bg_layer = bg_layer.child(
                el().absolute(x, y)
                    .size(w, cell_h)
                    .fill(rgba_to_rune(col_bg)),
            );
        }

        // 2. Non-default cell backgrounds & ANSI-colored text spans (with inverse Block cursor)
        for r in 0..sn.rows {
            let row_start = r * sn.cols;
            let row_end = (row_start + sn.cols).min(sn.cells.len());
            if row_start >= row_end {
                continue;
            }
            let row_cells = &sn.cells[row_start..row_end];
            let mut line_text = String::with_capacity(sn.cols);
            let mut spans: Vec<Span> = Vec::new();
            let mut run_fg: Option<Rgba> = None;
            let mut run_start = 0usize;

            let mut bg_run_col: Option<Rgba> = None;
            let mut bg_run_start = 0usize;

            for (col_i, cell) in row_cells.iter().enumerate() {
                let is_block_cursor_cell =
                    draw_block_cursor && r == sn.cursor.row && col_i == sn.cursor.col;
                let (mut fg, mut bg) = cell_colors(cell, &pal);
                if is_block_cursor_cell {
                    bg = pal.cursor;
                    fg = pal.cursor_text;
                }
                let is_default_bg =
                    !is_block_cursor_cell && same_rgba(bg, pal.bg) && !cell.inverse;
                if is_default_bg {
                    if let Some(bc) = bg_run_col.take() {
                        let x = pad_x + bg_run_start as f32 * cell_w;
                        let y = pad_y + r as f32 * cell_h;
                        let w = (col_i - bg_run_start) as f32 * cell_w;
                        bg_layer = bg_layer.child(
                            el().absolute(x, y).size(w, cell_h).fill(rgba_to_rune(bc)),
                        );
                    }
                } else if bg_run_col.is_none_or(|prev| !same_rgba(prev, bg)) {
                    if let Some(bc) = bg_run_col.take() {
                        let x = pad_x + bg_run_start as f32 * cell_w;
                        let y = pad_y + r as f32 * cell_h;
                        let w = (col_i - bg_run_start) as f32 * cell_w;
                        bg_layer = bg_layer.child(
                            el().absolute(x, y).size(w, cell_h).fill(rgba_to_rune(bc)),
                        );
                    }
                    bg_run_col = Some(bg);
                    bg_run_start = col_i;
                }

                if cell.wide_spacer {
                    continue;
                }
                let ch = if cell.c == '\0' { ' ' } else { cell.c };
                let cur_byte = line_text.len();
                line_text.push(ch);

                if run_fg.is_none_or(|prev| !same_rgba(prev, fg)) {
                    if let Some(prev_fg) = run_fg.take() {
                        if run_start < cur_byte {
                            spans.push(Span::new(run_start, cur_byte).color(rgba_to_rune(prev_fg)));
                        }
                    }
                    run_fg = Some(fg);
                    run_start = cur_byte;
                }
            }
            if let Some(bc) = bg_run_col.take() {
                let x = pad_x + bg_run_start as f32 * cell_w;
                let y = pad_y + r as f32 * cell_h;
                let w = (row_cells.len() - bg_run_start) as f32 * cell_w;
                bg_layer = bg_layer.child(
                    el().absolute(x, y).size(w, cell_h).fill(rgba_to_rune(bc)),
                );
            }
            if let Some(prev_fg) = run_fg {
                if run_start < line_text.len() {
                    spans.push(Span::new(run_start, line_text.len()).color(rgba_to_rune(prev_fg)));
                }
            }

            if line_text.trim_end().is_empty() && !(draw_block_cursor && r == sn.cursor.row) {
                content = content.child(el().w_full().h(cell_h));
            } else {
                let mut t_el = text(line_text)
                    .font(style)
                    .color(rgba_to_rune(pal.fg))
                    .h(cell_h);
                if !spans.is_empty() {
                    t_el = t_el.spans(spans);
                }
                content = content.child(t_el);
            }
        }

        // 3. Non-block cursor overlays (Bar & Underline never obscure glyphs)
        if sn.cursor.visible && is_focused {
            let cx = pad_x + sn.cursor.col as f32 * cell_w;
            let cy = pad_y + sn.cursor.row as f32 * cell_h;
            match cursor_style {
                TerminalCursorStyle::Block => {
                    // Rendered behind glyph with inverse foreground above.
                }
                TerminalCursorStyle::Bar => {
                    overlay_layer = overlay_layer.child(
                        el().absolute(cx, cy)
                            .size(2.0, cell_h)
                            .fill(rgba_to_rune(pal.cursor)),
                    );
                }
                TerminalCursorStyle::Underline => {
                    overlay_layer = overlay_layer.child(
                        el().absolute(cx, cy + cell_h - 2.0)
                            .size(cell_w, 2.0)
                            .fill(rgba_to_rune(pal.cursor)),
                    );
                }
            }
        }
    } else {
        content = content.child(
            text("Starting shell session...")
                .font(term_text_style(font_size, cell_h, &font_family_name))
                .color(c(t.text_muted)),
        );
    }

    let pid_layout = pane_id_owned.clone();
    let pid_press = pane_id_owned.clone();
    let pid_drag = pane_id_owned.clone();
    let pid_wheel = pane_id_owned.clone();
    let pid_key = pane_id_owned.clone();

    let mut body_el = el()
        .key(pane_key)
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .min_w(0.0)
        .fill(rgba_to_rune(pal.bg))
        .clip_soft(0.0)
        .focusable(true)
        .cursor(Cursor::Text)
        .on_layout(move |s: &mut ForgeAppState, rect: [f32; 4]| {
            let inner_w = (rect[2] - pad_x - pad_right).max(cell_w * 10.0);
            let inner_h = (rect[3] - pad_y * 2.0).max(cell_h * 4.0);
            let cols = (inner_w / cell_w).floor().clamp(10.0, 400.0) as u16;
            let rows = (inner_h / cell_h).floor().clamp(4.0, 200.0) as u16;
            let _ = s.terminal_manager.resize(&pid_layout, cols, rows);
            if let Some(p) = s.terminal_panes.get_mut(&pid_layout) {
                p.cols = cols;
                p.rows = rows;
            }
        })
        .on_press(move |s: &mut ForgeAppState, tx: &mut Tx| {
            s.focus_terminal_pane(&pid_press);
            s.terminal_manager.clear_selection(&pid_press);
            s.terminal_revision = s.terminal_revision.wrapping_add(1);
            tx.focus_when_shown(format!("term-pane-{pid_press}"), true);
        })
        .on_drag(move |s: &mut ForgeAppState, drag: &mut Drag, _tx: &mut Tx| {
            let col = ((drag.x - pad_x) / cell_w).floor().max(0.0) as usize;
            let row = ((drag.y - pad_y) / cell_h).floor().max(0.0) as usize;
            match drag.phase {
                Phase::Down => {
                    s.focus_terminal_pane(&pid_drag);
                    s.terminal_manager
                        .start_selection(&pid_drag, col, row, SelectionType::Simple);
                }
                Phase::Move | Phase::Up => {
                    s.terminal_manager.update_selection(&pid_drag, col, row);
                }
            }
            s.terminal_revision = s.terminal_revision.wrapping_add(1);
        })
        .on_wheel(move |s: &mut ForgeAppState, ev: rune::WheelEvent, _tx: &mut Tx| {
            // In rune, `ev.dy > 0` moves content down (scrolling UP into history).
            // In alacritty_terminal, positive `Scroll::Delta(n)` scrolls UP into history.
            let lines = (ev.dy / cell_h).round() as i32;
            let lines = if lines == 0 && ev.dy.abs() > 0.0 {
                if ev.dy > 0.0 { 1 } else { -1 }
            } else {
                lines
            };
            if lines != 0 {
                s.terminal_manager.scroll_display(&pid_wheel, lines);
                s.terminal_revision = s.terminal_revision.wrapping_add(1);
                true
            } else {
                false
            }
        })
        .on_key(move |s: &mut ForgeAppState, e: &KeyEvent, tx: &mut Tx| {
            // Focus guard: let global app chords bubble out.
            if e.key == Key::Function(11) && !e.mods.ctrl && !e.mods.cmd && !e.mods.alt {
                return false;
            }
            if e.key == Key::Escape
                && !e.mods.ctrl
                && !e.mods.cmd
                && !e.mods.alt
                && (s.terminal_search_open
                    || s.terminal_maximized
                    || s.command_palette_open
                    || s.active_modal.is_some())
            {
                return false;
            }
            if (e.mods.ctrl || e.mods.cmd) && !e.mods.alt {
                if let Key::Text(txt) = &e.key {
                    let lower = txt.to_ascii_lowercase();
                    if lower == "`"
                        || (lower == "f" && !e.mods.shift)
                        || (lower == "k" && !e.mods.shift)
                        || (lower == "l" && !e.mods.shift)
                        || (lower == "w" && !e.mods.shift)
                        || (lower == "5" && e.mods.shift)
                        || (lower == "t" && e.mods.shift)
                        || (lower == "m" && e.mods.shift)
                        || (lower == "p" && e.mods.shift)
                    {
                        return false;
                    }
                    // Smart Ctrl+C / Ctrl+Shift+C: copy if selection exists, else send SIGINT
                    if lower == "c" {
                        if let Some(sel) = s.terminal_manager.selected_text(&pid_key) {
                            tx.copy(sel);
                            s.terminal_manager.clear_selection(&pid_key);
                            let msg = s.i18n.t(s.locale, "statusMsg.copiedTerminalSelection").to_string();
                            s.set_status(msg, false);
                            s.terminal_revision = s.terminal_revision.wrapping_add(1);
                            return true;
                        }
                        if e.mods.shift {
                            return true;
                        }
                    }
                    // Ctrl+V / Ctrl+Shift+V: async paste from clipboard
                    if lower == "v" {
                        let pid_paste = pid_key.clone();
                        tx.read_clipboard(move |st: &mut ForgeAppState, clip: &rune::ClipboardContent, _tx| {
                            let pasted = clip.text();
                            if !pasted.is_empty() {
                                let payload = if bracketed_paste {
                                    format!("\x1b[200~{pasted}\x1b[201~")
                                } else {
                                    pasted.to_string()
                                };
                                let _ = st.terminal_manager.write_bytes(&pid_paste, payload.as_bytes());
                                st.terminal_revision = st.terminal_revision.wrapping_add(1);
                            }
                        });
                        return true;
                    }
                }
                if e.key == Key::PageUp || e.key == Key::PageDown {
                    return false;
                }
            }
            if let Some(bytes) = key_event_to_pty_bytes(e, app_cursor_mode) {
                let _ = s.terminal_manager.write_bytes(&pid_key, &bytes);
                s.terminal_revision = s.terminal_revision.wrapping_add(1);
                true
            } else {
                false
            }
        })
        .child(bg_layer)
        .child(
            el().w_full()
                .h_full()
                .pl(pad_x)
                .pr(pad_right)
                .py(pad_y)
                .child(content),
        )
        .child(overlay_layer);

    if !running {
        if let Some(code) = exit_code {
            let pid_restart = pane_id_owned.clone();
            let profile_opt = pane_meta.map(|p| p.shell_profile_id.clone());
            let cwd_opt = pane_meta.map(|p| p.cwd.clone());
            body_el = body_el.child(
                el().absolute(pad_x, pad_y)
                    .px(10.0)
                    .py(5.0)
                    .radius(t.radius_sm)
                    .fill(c(t.surface_elevated))
                    .border(1.0, c(if code == 0 { t.border } else { t.danger_border }))
                    .cursor(Cursor::Pointer)
                    .on_press(move |s: &mut ForgeAppState| {
                        s.spawn_terminal_pane(
                            pid_restart.clone(),
                            profile_opt.as_deref(),
                            cwd_opt.clone(),
                        );
                    })
                    .child({
                        let code_s = code.to_string();
                        text(s.i18n.t_with(s.locale, "uiText.processExitedRestart", &[("code", &code_s)]))
                            .font(TextStyle::new(11.5, 500.0))
                            .color(c(if code == 0 { t.text_muted } else { t.deleted }))
                    }),
            );
        }
    }

    if let Some(ref sn) = snap {
        if sn.history_size > 0 {
            let total_lines = (sn.rows + sn.history_size).max(1) as f32;
            let header_offset = if show_pane_header { 22.0 } else { 0.0 };
            let drawer_h = if s.terminal_maximized {
                ((s.window_size[1] - 160.0).max(180.0) * 0.82)
                    .clamp(260.0, (s.window_size[1] - 160.0).max(180.0))
            } else {
                s.terminal_height
                    .clamp(140.0, (s.window_size[1] - 160.0).max(180.0))
            };
            let approx_pane_h = (pane_meta
                .map(|p| p.rows as f32 * cell_h + pad_y * 2.0)
                .unwrap_or(drawer_h - 46.0 - header_offset))
            .max(60.0);
            let track_h = (approx_pane_h - 8.0).max(36.0);
            let thumb_h = ((sn.rows as f32 / total_lines) * track_h).clamp(24.0, track_h);
            let travel = (track_h - thumb_h).max(0.0);
            let frac_from_top = ((sn.history_size.saturating_sub(sn.display_offset)) as f32
                / sn.history_size as f32)
                .clamp(0.0, 1.0);
            let thumb_y = frac_from_top * travel;

            let history_size = sn.history_size;
            let pid_scroll = pane_id_owned.clone();
            let sb_track = el()
                .key(format!("term-scrollbar-{pane_id}"))
                .w(8.0)
                .h_full()
                .radius(t.radius_pill)
                .fill(c([0.5, 0.5, 0.5, 0.08]))
                .hover_fill(c([0.5, 0.5, 0.5, 0.16]))
                .cursor(Cursor::Pointer)
                .on_drag(move |s: &mut ForgeAppState, drag: &mut Drag, _tx: &mut Tx| {
                    if matches!(drag.phase, Phase::Down | Phase::Move | Phase::Up) {
                        let ratio = if travel > 0.0 {
                            ((drag.y - thumb_h * 0.5) / travel).clamp(0.0, 1.0)
                        } else {
                            1.0
                        };
                        let target_offset = ((1.0 - ratio) * history_size as f32).round() as usize;
                        s.terminal_manager
                            .set_display_offset(&pid_scroll, target_offset);
                        s.terminal_revision = s.terminal_revision.wrapping_add(1);
                    }
                })
                .child(
                    el().absolute(1.5, thumb_y)
                        .w(5.0)
                        .h(thumb_h)
                        .radius(t.radius_pill)
                        .fill(c(if sn.display_offset > 0 {
                            t.accent
                        } else {
                            t.text_muted
                        })),
                );
            body_el = body_el.child(
                row()
                    .absolute(0.0, 0.0)
                    .w_full()
                    .h_full()
                    .justify_end()
                    .py(4.0)
                    .pr(2.0)
                    .child(sb_track),
            );
        }

        if sn.display_offset > 0 {
            let pid_bottom = pane_id_owned.clone();
            let right_offset = if sn.history_size > 0 { 16.0 } else { 10.0 };
            let jump_btn = el()
                .key(format!("term-scroll-bottom-{pane_id}"))
                .px(8.0)
                .py(4.0)
                .radius(t.radius_pill)
                .fill(c(t.surface_elevated))
                .hover_fill(c(t.bg_selected))
                .border(1.0, c(t.accent))
                .cursor(Cursor::Pointer)
                .help("Jump to bottom")
                .on_press(move |s: &mut ForgeAppState| {
                    s.terminal_manager.scroll_to_bottom(&pid_bottom);
                    s.terminal_revision = s.terminal_revision.wrapping_add(1);
                })
                .child(
                    row()
                        .gap(3.0)
                        .items_center()
                        .child(icon(Icon::ArrowDown, 11.0, t.text_accent))
                        .child(
                            text(format!("{}", sn.display_offset))
                                .font(TextStyle::new(10.5, 600.0))
                                .color(c(t.text_accent)),
                        ),
                );
            body_el = body_el.child(
                row()
                    .absolute(0.0, 0.0)
                    .w_full()
                    .h_full()
                    .justify_end()
                    .items_end()
                    .pr(right_offset)
                    .pb(10.0)
                    .child(jump_btn),
            );
        }
    }

    if !show_pane_header {
        return body_el;
    }

    let pid_focus_hdr = pane_id_owned.clone();
    let pid_split_r = pane_id_owned.clone();
    let pid_split_d = pane_id_owned.clone();
    let pid_close = pane_id_owned;
    let dot_col = if running {
        t.added
    } else if exit_nonzero {
        t.deleted
    } else {
        t.text_muted
    };

    let pane_header = row()
        .key(format!("term-pane-hdr-{pane_id}"))
        .w_full()
        .h(22.0)
        .px(7.0)
        .items_center()
        .justify_between()
        .gap(6.0)
        .fill(if is_focused {
            c(t.bg_subtle)
        } else {
            c(t.bg_panel)
        })
        .border_sides(
            [if is_focused { 2.0 } else { 0.0 }, 0.0, 1.0, 0.0],
            if is_focused {
                c(t.accent)
            } else {
                c(t.border_muted)
            },
        )
        .cursor(Cursor::Pointer)
        .on_press(move |s: &mut ForgeAppState, tx: &mut Tx| {
            s.focus_terminal_pane(&pid_focus_hdr);
            tx.focus_when_shown(format!("term-pane-{pid_focus_hdr}"), true);
        })
        .child(
            row()
                .min_w(0.0)
                .gap(5.0)
                .items_center()
                .child(status_dot(5.0, dot_col, t))
                .child(
                    text(pane_title)
                        .font(type_::LABEL)
                        .color(if is_focused { c(t.text) } else { c(t.text_muted) })
                        .truncate(),
                ),
        )
        .child(
            row()
                .gap(2.0)
                .items_center()
                .child(
                    el().key(format!("term-pane-split-r-{pane_id}"))
                        .w(18.0)
                        .h(18.0)
                        .center()
                        .radius(t.radius_sm)
                        .hover_fill(c(t.bg_hover))
                        .cursor(Cursor::Pointer)
                        .help(s.i18n.t(s.locale, "uiText.splitRight"))
                        .on_press(move |s: &mut ForgeAppState, tx: &mut Tx| {
                            s.focus_terminal_pane(&pid_split_r);
                            s.split_active_terminal_pane(SplitDirection::Horizontal);
                            if let Some(new_id) = s.active_terminal_pane_id() {
                                tx.focus_when_shown(format!("term-pane-{new_id}"), true);
                            }
                        })
                        .child(icon(Icon::SplitRight, 11.0, t.text_muted)),
                )
                .child(
                    el().key(format!("term-pane-split-d-{pane_id}"))
                        .w(18.0)
                        .h(18.0)
                        .center()
                        .radius(t.radius_sm)
                        .hover_fill(c(t.bg_hover))
                        .cursor(Cursor::Pointer)
                        .help(s.i18n.t(s.locale, "uiText.splitDown"))
                        .on_press(move |s: &mut ForgeAppState, tx: &mut Tx| {
                            s.focus_terminal_pane(&pid_split_d);
                            s.split_active_terminal_pane(SplitDirection::Vertical);
                            if let Some(new_id) = s.active_terminal_pane_id() {
                                tx.focus_when_shown(format!("term-pane-{new_id}"), true);
                            }
                        })
                        .child(icon(Icon::SplitDown, 11.0, t.text_muted)),
                )
                .child(
                    el().key(format!("term-pane-close-{pane_id}"))
                        .w(18.0)
                        .h(18.0)
                        .center()
                        .radius(t.radius_sm)
                        .hover_fill(c(t.danger_bg))
                        .cursor(Cursor::Pointer)
                        .help(s.i18n.t(s.locale, "uiText.closePane"))
                        .on_press(move |s: &mut ForgeAppState| {
                            s.close_terminal_pane(&pid_close);
                        })
                        .child(icon(Icon::Close, 10.0, t.text_muted)),
                ),
        );

    col()
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .min_w(0.0)
        .gap(0.0)
        .border(if is_focused { 1.0 } else { 0.5 }, if is_focused { c(t.accent) } else { c(t.border_muted) })
        .child(pane_header)
        .child(body_el)
}
