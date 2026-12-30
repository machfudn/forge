pub mod command_palette;
pub mod commit_graph;
pub mod context_menu;
pub mod dropdown;
pub mod icons;
pub mod image_diff;
pub mod modal;
pub mod option_card;
pub mod terminal_drawer;
pub mod terminal_view;
pub mod toast;

use crate::state::{c, ForgeAppState};
use forge_theme::ForgeTokens;
use icons::{icon, Icon};
use rune::tok::type_;
use rune::{col, el, row, text, text_input, Cursor, El, ScrollSpec, Shadow, TextEdit, TextStyle};

/// Applies a skin-aware box shadow (hard offset for Neobrutalism/Riso, soft blur otherwise).
pub fn with_shadow(mut el: El, t: ForgeTokens, offset: f32) -> El {
    if offset > 0.0 {
        el = el.box_shadow(Shadow {
            x: offset,
            y: offset,
            blur: if t.hard_shadow { 0.0 } else { offset * 2.5 },
            spread: 0.0,
            color: c(t.shadow_color),
            inset: false,
        });
    }
    el
}

pub fn control_btn(
    key: impl Into<String>,
    label: impl Into<String>,
    active: bool,
    t: ForgeTokens,
) -> El {
    control_btn_opt_icon(key, None, label, active, false, t)
}

pub fn control_btn_tooltip(
    key: impl Into<String>,
    label: impl Into<String>,
    active: bool,
    tooltip: impl Into<String>,
    t: ForgeTokens,
) -> El {
    control_btn_opt_icon(key, None, label, active, false, t).help(tooltip.into())
}

pub fn control_btn_icon(
    key: impl Into<String>,
    ic: Icon,
    label: impl Into<String>,
    active: bool,
    t: ForgeTokens,
) -> El {
    control_btn_opt_icon(key, Some(ic), label, active, false, t)
}

pub fn control_btn_icon_disabled(
    key: impl Into<String>,
    ic: Icon,
    label: impl Into<String>,
    active: bool,
    disabled: bool,
    t: ForgeTokens,
) -> El {
    control_btn_opt_icon(key, Some(ic), label, active, disabled, t)
}

fn control_btn_opt_icon(
    key: impl Into<String>,
    ic: Option<Icon>,
    label: impl Into<String>,
    active: bool,
    disabled: bool,
    t: ForgeTokens,
) -> El {
    let bg = if disabled {
        c(t.bg_subtle)
    } else if active {
        c(t.bg_selected)
    } else {
        c(t.surface_elevated)
    };
    let fg_rgba = if disabled {
        t.text_muted
    } else if active {
        t.text_accent
    } else {
        t.text
    };
    let fg = c(fg_rgba);
    let border_col = if disabled {
        c(t.border_muted)
    } else if active {
        c(t.accent)
    } else {
        c(t.border)
    };
    let mut box_el = el()
        .key(key.into())
        .px(10.0)
        .py(5.0)
        .radius(t.radius_sm)
        .fill(bg)
        .border(t.control_border_width, border_col)
        .focusable(!disabled);
    if disabled {
        box_el = box_el.disabled(true).opacity(0.55).cursor(Cursor::NotAllowed);
    } else {
        box_el = box_el
            .hover_fill(if active { c(t.bg_selected) } else { c(t.bg_subtle) })
            .hover_border(c(t.border_strong))
            .cursor(Cursor::Pointer);
        if active && t.hard_shadow {
            box_el = with_shadow(box_el, t, t.shadow_sm_offset);
        }
    }
    if let Some(ic_kind) = ic {
        box_el.child(
            row()
                .gap(6.0)
                .items_center()
                .child(icon(ic_kind, 13.0, fg_rgba))
                .child(text(label.into()).font(type_::BODY).color(fg)),
        )
    } else {
        box_el.child(text(label.into()).font(type_::BODY).color(fg))
    }
}

pub fn primary_btn(
    key: impl Into<String>,
    label: impl Into<String>,
    disabled: bool,
    t: ForgeTokens,
) -> El {
    let bg = if disabled { c(t.bg_subtle) } else { c(t.accent) };
    let fg = if disabled { c(t.text_muted) } else { c(t.on_accent) };
    let border_col = if disabled { c(t.border_muted) } else { c(t.border) };
    let mut btn = el()
        .key(key.into())
        .px(12.0)
        .py(6.0)
        .radius(t.radius_sm)
        .fill(bg)
        .border(t.control_border_width, border_col)
        .focusable(!disabled);
    if disabled {
        btn = btn.disabled(true).opacity(0.5).cursor(Cursor::NotAllowed);
    } else {
        btn = with_shadow(btn, t, t.shadow_sm_offset)
            .hover_fill(c(t.accent_hover))
            .cursor(Cursor::Pointer);
    }
    btn.child(text(label.into()).font(type_::BODY).color(fg))
}

pub fn secondary_btn(
    key: impl Into<String>,
    label: impl Into<String>,
    t: ForgeTokens,
) -> El {
    secondary_btn_state(key, label, false, t)
}

pub fn secondary_btn_icon(
    key: impl Into<String>,
    ic: Icon,
    label: impl Into<String>,
    t: ForgeTokens,
) -> El {
    let mut btn = el()
        .key(key.into())
        .px(10.0)
        .py(5.0)
        .radius(t.radius_sm)
        .fill(c(t.surface_elevated))
        .border(t.control_border_width, c(t.border))
        .focusable(true);
    if t.hard_shadow {
        btn = with_shadow(btn, t, t.shadow_sm_offset);
    }
    btn.hover_fill(c(t.bg_subtle))
        .hover_border(c(t.border_strong))
        .cursor(Cursor::Pointer)
        .child(
            row()
                .gap(5.0)
                .items_center()
                .child(icon(ic, 12.0, t.text_secondary))
                .child(text(label.into()).font(type_::BODY).color(c(t.text))),
        )
}

pub fn secondary_btn_state(
    key: impl Into<String>,
    label: impl Into<String>,
    disabled: bool,
    t: ForgeTokens,
) -> El {
    let mut btn = el()
        .key(key.into())
        .px(10.0)
        .py(5.0)
        .radius(t.radius_sm)
        .fill(if disabled { c(t.bg_subtle) } else { c(t.surface_elevated) })
        .border(t.control_border_width, if disabled { c(t.border_muted) } else { c(t.border) })
        .focusable(!disabled);
    if disabled {
        btn = btn.disabled(true).opacity(0.5).cursor(Cursor::NotAllowed);
    } else {
        if t.hard_shadow {
            btn = with_shadow(btn, t, t.shadow_sm_offset);
        }
        btn = btn
            .hover_fill(c(t.bg_subtle))
            .hover_border(c(t.border_strong))
            .cursor(Cursor::Pointer);
    }
    btn.child(
        text(label.into())
            .font(type_::BODY)
            .color(if disabled { c(t.text_muted) } else { c(t.text) }),
    )
}

pub fn secondary_btn_tooltip(
    key: impl Into<String>,
    label: impl Into<String>,
    tooltip: impl Into<String>,
    disabled: bool,
    t: ForgeTokens,
) -> El {
    let tip = tooltip.into();
    let btn = secondary_btn_state(key, label, disabled, t);
    if disabled {
        el().shrink_by(0.0).cursor(Cursor::NotAllowed).help(tip).child(btn)
    } else {
        btn.help(tip)
    }
}

pub fn icon_btn(
    key: impl Into<String>,
    ic: Icon,
    a11y_label: &str,
    active: bool,
    disabled: bool,
    t: ForgeTokens,
) -> El {
    let bg = if disabled {
        c(t.bg_subtle)
    } else if active {
        c(t.bg_selected)
    } else {
        c(t.surface_elevated)
    };
    let fg = if disabled {
        t.text_muted
    } else if active {
        t.text_accent
    } else {
        t.text
    };
    let border_col = if disabled {
        c(t.border_muted)
    } else if active {
        c(t.accent)
    } else {
        c(t.border)
    };

    let mut btn = el()
        .key(key.into())
        .label(a11y_label)
        .size(28.0, 28.0)
        .center()
        .radius(t.radius_sm)
        .fill(bg)
        .border(t.control_border_width, border_col)
        .focusable(!disabled);
    if disabled {
        btn = btn
            .disabled(true)
            .opacity(0.5)
            .cursor(Cursor::NotAllowed)
            .child(icon(ic, 14.0, fg));
        return el()
            .shrink_by(0.0)
            .cursor(Cursor::NotAllowed)
            .help(a11y_label)
            .child(btn);
    }
    if t.hard_shadow {
        btn = with_shadow(btn, t, t.shadow_sm_offset);
    }
    btn.hover_fill(if active { c(t.bg_selected) } else { c(t.bg_subtle) })
        .hover_border(c(t.border_strong))
        .cursor(Cursor::Pointer)
        .help(a11y_label)
        .child(icon(ic, 14.0, fg))
}

pub fn danger_btn(
    key: impl Into<String>,
    label: impl Into<String>,
    t: ForgeTokens,
) -> El {
    let btn = el()
        .key(key.into())
        .px(12.0)
        .py(6.0)
        .radius(t.radius_sm)
        .fill(c(t.danger_solid))
        .hover_fill(c(t.danger_hover))
        .border(t.control_border_width, c(t.border))
        .cursor(Cursor::Pointer)
        .focusable(true);
    with_shadow(btn, t, t.shadow_sm_offset)
        .child(text(label.into()).font(type_::BODY).color(c([1.0, 1.0, 1.0, 1.0])))
}

pub fn link_btn(
    key: impl Into<String>,
    label: impl Into<String>,
    t: ForgeTokens,
) -> El {
    el().key(key.into())
        .px(4.0)
        .py(2.0)
        .radius(t.radius_sm)
        .hover_fill(c(t.bg_hover))
        .cursor(Cursor::Pointer)
        .focusable(true)
        .child(text(label.into()).font(type_::LABEL).color(c(t.text_accent)))
}

pub const BADGE_TEXT: TextStyle = TextStyle::new(10.5, 600.0);

pub fn badge_pill(
    label: impl Into<String>,
    bg: [f32; 4],
    fg: [f32; 4],
    border_col: [f32; 4],
    t: ForgeTokens,
) -> El {
    let full = label.into();
    row()
        .min_w(0.0)
        .max_w(220.0)
        .shrink()
        .h(20.0)
        .px(6.0)
        .py(2.0)
        .items_center()
        .justify_center()
        .radius(t.radius_sm)
        .fill(c(bg))
        .border(1.0, c(border_col))
        .help_when_truncated(full.clone())
        .child(
            text(full)
                .font(BADGE_TEXT)
                .color(c(fg))
                .min_w(0.0)
                .shrink()
                .truncate(),
        )
}

pub fn blend_rgba(a: [f32; 4], b: [f32; 4], weight_b: f32) -> [f32; 4] {
    let wb = weight_b.clamp(0.0, 1.0);
    let wa = 1.0 - wb;
    [
        a[0] * wa + b[0] * wb,
        a[1] * wa + b[1] * wb,
        a[2] * wa + b[2] * wb,
        a[3] * wa + b[3] * wb,
    ]
}

/// Computes `(bg, fg, border)` for a History branch/tag badge from its commit graph lane color,
/// matching Svelte's `--branch-color` / `--tag-color` while keeping light-mode text contrast readable.
pub fn graph_badge_colors(
    lane_rgba: [f32; 4],
    is_current: bool,
    t: ForgeTokens,
) -> ([f32; 4], [f32; 4], [f32; 4]) {
    let is_light_bg = (t.surface[0] + t.surface[1] + t.surface[2]) / 3.0 > 0.5;
    let tint = if is_current { 0.22 } else { 0.13 };
    let bg = blend_rgba(t.surface, lane_rgba, tint);
    let fg = if is_light_bg {
        blend_rgba(lane_rgba, t.text, 0.34)
    } else {
        lane_rgba
    };
    let border = if is_light_bg {
        blend_rgba(lane_rgba, t.text, 0.12)
    } else {
        lane_rgba
    };
    (bg, fg, border)
}

/// Compact graph-colored branch/remote/tag badge with crisp square corners, icon & middle ellipsis truncation.
/// `max_w` caps the badge width (e.g. `150.0` in history rows, `240.0` in detail header).
pub fn graph_ref_badge_capped(
    label: impl Into<String>,
    kind: &str,
    is_current: bool,
    lane_rgba: [f32; 4],
    max_w: f32,
    t: ForgeTokens,
) -> El {
    let full = label.into();
    let (bg, fg, border) = graph_badge_colors(lane_rgba, is_current, t);
    let ic = match kind {
        "tag" => Icon::Tag,
        "remote" => Icon::Cloud,
        _ => Icon::Branch,
    };
    row()
        .max_w(max_w)
        .min_w(0.0)
        .shrink()
        .h(20.0)
        .px(6.0)
        .py(2.0)
        .gap(3.5)
        .items_center()
        .radius(t.radius_sm)
        .fill(c(bg))
        .border(if is_current { 1.5 } else { 1.0 }, c(border))
        .help_when_truncated(full.clone())
        .child(icon(ic, 9.5, fg).shrink_by(0.0))
        .child(
            text(full)
                .font(BADGE_TEXT)
                .color(c(fg))
                .min_w(0.0)
                .shrink()
                .truncate_middle(),
        )
}

/// Compact badge with a leading vector icon for repo status chips and commit detail metadata.
pub fn icon_chip(
    label: impl Into<String>,
    ic: Icon,
    bg: [f32; 4],
    fg: [f32; 4],
    border_col: [f32; 4],
    t: ForgeTokens,
) -> El {
    let full = label.into();
    row()
        .max_w(180.0)
        .min_w(0.0)
        .shrink()
        .h(19.0)
        .px(6.0)
        .gap(3.5)
        .items_center()
        .clip_soft(0.0)
        .radius(t.radius_sm)
        .fill(c(bg))
        .border(1.0, c(border_col))
        .help_when_truncated(full.clone())
        .child(icon(ic, 10.0, fg).shrink_by(0.0))
        .child(
            text(full)
                .font(BADGE_TEXT)
                .color(c(fg))
                .min_w(0.0)
                .shrink()
                .truncate(),
        )
}

/// File status badge matching Svelte `.file-status-badge` (`+` icon for A/?, CONFLICT for conflicts,
/// semantic diff tokens, borderless).
pub fn file_status_badge(status: &str, is_conflict: bool, t: ForgeTokens) -> El {
    if is_conflict {
        return el()
            .key("badge-conflict")
            .min_w(16.0)
            .min_h(16.0)
            .px(5.0)
            .py(1.0)
            .center()
            .radius(t.radius_sm)
            .fill(c(t.diff_del_bg))
            .child(text("CONFLICT").font(type_::LABEL).color(c(t.diff_del_text)));
    }
    let code = status.trim();
    let ch = code.chars().next().unwrap_or('M');
    match ch {
        'A' | '?' => el()
            .min_w(16.0)
            .min_h(16.0)
            .px(4.0)
            .py(1.0)
            .center()
            .radius(t.radius_sm)
            .fill(c(t.diff_add_bg))
            .child(icon(Icon::Plus, 10.0, t.diff_add_text)),
        'D' => el()
            .min_w(16.0)
            .min_h(16.0)
            .px(5.0)
            .py(1.0)
            .center()
            .radius(t.radius_sm)
            .fill(c(t.diff_del_bg))
            .child(text(code.to_string()).font(type_::LABEL).color(c(t.diff_del_text))),
        'R' | 'C' => el()
            .min_w(16.0)
            .min_h(16.0)
            .px(5.0)
            .py(1.0)
            .center()
            .radius(t.radius_sm)
            .fill(c(t.accent_soft))
            .child(text(code.to_string()).font(type_::LABEL).color(c(t.text_accent))),
        'U' => el()
            .min_w(16.0)
            .min_h(16.0)
            .px(5.0)
            .py(1.0)
            .center()
            .radius(t.radius_sm)
            .fill(c(t.diff_del_bg))
            .child(text(code.to_string()).font(type_::LABEL).color(c(t.diff_del_text))),
        _ => el()
            .min_w(16.0)
            .min_h(16.0)
            .px(5.0)
            .py(1.0)
            .center()
            .radius(t.radius_sm)
            .fill(c(t.warn_bg))
            .child(text(code.to_string()).font(type_::LABEL).color(c(t.warning))),
    }
}

/// Compact counter/status badge using `t.radius_sm` so all text/status badges match the boxy skin geometry.
pub fn round_pill(
    label: impl Into<String>,
    bg: [f32; 4],
    fg: [f32; 4],
    t: ForgeTokens,
) -> El {
    let full = label.into();
    row()
        .h(18.0)
        .min_w(0.0)
        .max_w(180.0)
        .px(6.0)
        .items_center()
        .justify_center()
        .shrink_by(0.0)
        .clip_soft(0.0)
        .radius(t.radius_sm)
        .fill(c(bg))
        .border(1.0, c(blend_rgba(bg, fg, 0.22)))
        .help_when_truncated(full.clone())
        .child(
            text(full)
                .font(BADGE_TEXT)
                .color(c(fg))
                .min_w(0.0)
                .shrink()
                .truncate(),
        )
}

pub fn status_dot(size: f32, color_rgba: [f32; 4], t: ForgeTokens) -> El {
    el().size(size, size)
        .radius(t.radius_pill)
        .fill(c(color_rgba))
}

pub fn avatar_badge(initial: &str, size: f32, warn: bool, t: ForgeTokens) -> El {
    let dot_col = if warn { t.warning } else { t.added };
    el().size(size, size)
        .radius(t.radius_pill)
        .fill(c(t.accent_soft))
        .border(1.0, c(t.border))
        .center()
        .child(text(initial.to_string()).font(type_::LABEL).color(c(t.text_accent)))
        .child(
            el().absolute(size - 6.0, size - 6.0)
                .size(7.0, 7.0)
                .radius(t.radius_pill)
                .fill(c(dot_col))
                .border(1.0, c(t.bg_panel)),
        )
}

pub fn avatar_chip(
    login: &str,
    pixels: Option<&rune::Pixels>,
    size: f32,
    warn: bool,
    t: ForgeTokens,
) -> El {
    let dot_col = if warn { t.warning } else { t.added };
    if let Some(px) = pixels {
        el().size(size, size)
            .radius(t.radius_pill)
            .border(1.0, c(t.border))
            .child(
                el().size(size, size)
                    .radius(t.radius_pill)
                    .pixels_fit(px, rune::SurfaceFit::Fit),
            )
            .child(
                el().absolute(size - 6.0, size - 6.0)
                    .size(7.0, 7.0)
                    .radius(t.radius_pill)
                    .fill(c(dot_col))
                    .border(1.0, c(t.bg_panel)),
            )
    } else {
        let initial = login
            .chars()
            .next()
            .unwrap_or('?')
            .to_uppercase()
            .to_string();
        avatar_badge(&initial, size, warn, t)
    }
}

pub fn app_icon(pixels: Option<&rune::Pixels>, size: f32, t: ForgeTokens) -> El {
    if let Some(px) = pixels {
        el().size(size, size)
            .radius(3.0)
            .pixels_fit(px, rune::SurfaceFit::Fit)
    } else {
        icon(Icon::GitHub, size, t.text_secondary)
    }
}

pub fn commit_avatar_badge(
    author: &str,
    pixels: Option<&rune::Pixels>,
    size: f32,
    ring_color: [f32; 4],
    is_head: bool,
    t: ForgeTokens,
) -> El {
    let inner = if let Some(px) = pixels {
        el().size(size, size)
            .radius(t.radius_pill)
            .fill(c(t.surface_elevated))
            .border(1.5, c(ring_color))
            .child(
                el().size(size, size)
                    .radius(t.radius_pill)
                    .pixels_fit(px, rune::SurfaceFit::Fit),
            )
    } else {
        let initial = author
            .trim()
            .chars()
            .next()
            .unwrap_or('?')
            .to_uppercase()
            .to_string();
        el().size(size, size)
            .radius(t.radius_pill)
            .fill(c(t.surface_elevated))
            .border(1.5, c(ring_color))
            .center()
            .child(text(initial).font(type_::LABEL).color(c(t.text)))
    };

    if is_head {
        el().size(size + 4.0, size + 4.0)
            .radius(t.radius_pill)
            .border(1.5, c(ring_color))
            .center()
            .child(inner)
    } else {
        inner
    }
}

pub fn provider_icon(
    provider: &str,
    app_logo: Option<&rune::Pixels>,
    size: f32,
    t: ForgeTokens,
) -> El {
    if provider == "github" {
        return app_icon(app_logo, size, t);
    }
    let ic = match provider {
        "gitlab" => Icon::GitLab,
        "bitbucket" => Icon::Bitbucket,
        "azure" => Icon::Azure,
        "missing" => Icon::AlertTriangle,
        _ => Icon::LocalRepo,
    };
    let fg = match provider {
        "missing" => t.warning,
        "gitlab" => [0.99, 0.43, 0.15, 1.0],
        "bitbucket" => [0.15, 0.52, 1.0, 1.0],
        "azure" => [0.0, 0.47, 0.84, 1.0],
        _ => t.text_secondary,
    };
    icon(ic, size, fg)
}

pub fn checkbox_row<F>(
    key: impl Into<String>,
    label: &str,
    checked: bool,
    t: ForgeTokens,
    on_toggle: F,
) -> El
where
    F: Fn(&mut ForgeAppState) + 'static,
{
    let box_el = el()
        .size(16.0, 16.0)
        .center()
        .radius(t.radius_sm)
        .fill(if checked { c(t.accent) } else { c(t.bg_input) })
        .border(t.control_border_width, c(t.border))
        .child(if checked {
            icon(Icon::Check, 11.0, t.on_accent)
        } else {
            el().size(11.0, 11.0)
        });

    row()
        .key(key.into())
        .gap(8.0)
        .items_center()
        .px(4.0)
        .py(3.0)
        .radius(t.radius_sm)
        .hover_fill(c(t.bg_hover))
        .cursor(Cursor::Pointer)
        .focusable(true)
        .on_press(on_toggle)
        .child(box_el)
        .child(text(label.to_string()).font(type_::BODY).color(c(t.text)))
}

pub fn radio_row<F>(
    key: impl Into<String>,
    label: &str,
    selected: bool,
    t: ForgeTokens,
    on_select: F,
) -> El
where
    F: Fn(&mut ForgeAppState) + 'static,
{
    let outer = el()
        .size(15.0, 15.0)
        .center()
        .radius(t.radius_pill)
        .fill(c(t.bg_input))
        .border(t.control_border_width, if selected { c(t.accent) } else { c(t.border) })
        .child(if selected {
            el().size(7.0, 7.0)
                .radius(t.radius_pill)
                .fill(c(t.accent))
        } else {
            el().size(7.0, 7.0)
        });

    row()
        .key(key.into())
        .w_full()
        .gap(8.0)
        .items_center()
        .px(4.0)
        .py(3.0)
        .radius(t.radius_sm)
        .hover_fill(c(t.bg_hover))
        .cursor(Cursor::Pointer)
        .focusable(true)
        .on_press(on_select)
        .child(outer)
        .child(text(label.to_string()).font(type_::BODY).color(c(t.text)))
}

pub fn input_box(child: El, error_or_warn: bool, t: ForgeTokens) -> El {
    el().w_full()
        .min_w(0.0)
        .shrink()
        .radius(t.radius_sm)
        .fill(c(t.bg_input))
        .border(
            t.control_border_width,
            if error_or_warn { c(t.warning) } else { c(t.border) },
        )
        .hover_border(c(t.border_strong))
        .cursor(Cursor::Text)
        .child(child)
}

/// Full-width single-line text input styled from theme tokens so the entire input box is clickable and readable.
pub fn forge_text_input(
    edit: &TextEdit,
    key: impl Into<String>,
    placeholder: impl Into<String>,
    font_size: f32,
    t: ForgeTokens,
) -> El {
    let key_s = key.into();
    let ph_s = placeholder.into();
    let a11y_label = if ph_s.is_empty() {
        key_s.clone()
    } else {
        ph_s.clone()
    };
    text_input(edit, TextStyle::new(font_size, 400.0))
        .key(key_s)
        .label(a11y_label)
        .single_line()
        .w_full()
        .min_w(0.0)
        .px(8.0)
        .py(6.0)
        .color(c(t.text))
        .placeholder(ph_s, c(t.text_muted))
}

/// Full-width multi-line text input styled from theme tokens.
pub fn forge_multiline_input(
    edit: &TextEdit,
    key: impl Into<String>,
    placeholder: impl Into<String>,
    font_size: f32,
    min_h: f32,
    t: ForgeTokens,
) -> El {
    let key_s = key.into();
    let ph_s = placeholder.into();
    let a11y_label = if ph_s.is_empty() {
        key_s.clone()
    } else {
        ph_s.clone()
    };
    text_input(edit, TextStyle::new(font_size, 400.0))
        .key(key_s)
        .label(a11y_label)
        .return_inserts_newline(true)
        .reveal_caret_on_focus(true)
        .wrap()
        .wrap_anywhere()
        .w_full()
        .min_w(0.0)
        .min_h(min_h)
        .px(8.0)
        .py(6.0)
        .color(c(t.text))
        .placeholder(ph_s, c(t.text_muted))
}

fn multiline_input_box_inner(
    scroll_key: Option<String>,
    field: El,
    min_h: f32,
    max_h: f32,
    error_or_warn: bool,
    t: ForgeTokens,
) -> El {
    let inset = 2.0 * t.control_border_width;
    let inner_min_h = (min_h - inset).max(20.0);
    let inner_max_h = (max_h - inset).max(inner_min_h);
    let mut viewport = col()
        .w_full()
        .min_w(0.0)
        .shrink()
        .min_h(inner_min_h)
        .max_h(inner_max_h)
        .scroll(ScrollSpec::default())
        .scroll_margin(6.0)
        .child(field);
    if let Some(k) = scroll_key {
        viewport = viewport.key(k);
    }

    col()
        .w_full()
        .min_w(0.0)
        .shrink_by(0.0)
        .min_h(min_h)
        .radius(t.radius_sm)
        .fill(c(t.bg_input))
        .border(
            t.control_border_width,
            if error_or_warn { c(t.warning) } else { c(t.border) },
        )
        .hover_border(c(t.border_strong))
        .cursor(Cursor::Text)
        .child(viewport)
}

/// Bounded scrollable container for multi-line `forge_multiline_input` fields so they can hold
/// arbitrarily many lines without clipping surrounding controls or widening horizontally.
pub fn multiline_input_box(
    field: El,
    min_h: f32,
    max_h: f32,
    error_or_warn: bool,
    t: ForgeTokens,
) -> El {
    multiline_input_box_inner(None, field, min_h, max_h, error_or_warn, t)
}

/// Bounded scrollable container with a stable key on its internal scroll viewport so scroll offset
/// survives dynamic sibling changes around the field.
pub fn multiline_input_box_keyed(
    scroll_key: impl Into<String>,
    field: El,
    min_h: f32,
    max_h: f32,
    error_or_warn: bool,
    t: ForgeTokens,
) -> El {
    multiline_input_box_inner(Some(scroll_key.into()), field, min_h, max_h, error_or_warn, t)
}

pub fn command_palette_overlay(s: &ForgeAppState, t: ForgeTokens) -> El {
    command_palette::command_palette_overlay(s, t)
}

pub fn context_menu_overlay(s: &ForgeAppState, t: ForgeTokens) -> El {
    context_menu::context_menu_overlay(s, t)
}
