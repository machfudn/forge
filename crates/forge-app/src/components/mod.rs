pub mod command_palette;
pub mod commit_graph;
pub mod context_menu;
pub mod dropdown;
pub mod icons;
pub mod modal;
pub mod option_card;
pub mod terminal_drawer;
pub mod toast;

use crate::state::{c, ForgeAppState};
use forge_theme::ForgeTokens;
use icons::{icon, Icon};
use rune::tok::type_;
use rune::{el, row, text, Cursor, El, Shadow};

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
    let bg = if active {
        c(t.bg_selected)
    } else {
        c(t.surface_elevated)
    };
    let fg = if active {
        c(t.text_accent)
    } else {
        c(t.text)
    };
    let border_col = if active { c(t.accent) } else { c(t.border) };
    let mut box_el = el()
        .key(key.into())
        .px(10.0)
        .py(5.0)
        .radius(t.radius_sm)
        .fill(bg)
        .hover_fill(if active { c(t.bg_selected) } else { c(t.bg_subtle) })
        .hover_border(c(t.border_strong))
        .border(t.control_border_width, border_col)
        .cursor(Cursor::Pointer)
        .focusable(true);
    if active && t.hard_shadow {
        box_el = with_shadow(box_el, t, t.shadow_sm_offset);
    }
    box_el.child(text(label.into()).font(type_::BODY).color(fg))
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
        btn = btn.disabled(true).opacity(0.5).cursor(Cursor::NotAllowed);
    } else {
        if t.hard_shadow {
            btn = with_shadow(btn, t, t.shadow_sm_offset);
        }
        btn = btn
            .hover_fill(if active { c(t.bg_selected) } else { c(t.bg_subtle) })
            .hover_border(c(t.border_strong))
            .cursor(Cursor::Pointer);
    }
    btn.child(icon(ic, 14.0, fg))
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

pub fn badge_pill(
    label: impl Into<String>,
    bg: [f32; 4],
    fg: [f32; 4],
    border_col: [f32; 4],
    t: ForgeTokens,
) -> El {
    el().px(6.0)
        .py(2.0)
        .radius(t.radius_sm)
        .fill(c(bg))
        .border(1.0, c(border_col))
        .child(text(label.into()).font(type_::LABEL).color(c(fg)))
}

/// Round pill honoring Svelte's `skins.css` round exceptions (`.count-pill`, `.picker-pill-meta`).
pub fn round_pill(
    label: impl Into<String>,
    bg: [f32; 4],
    fg: [f32; 4],
    t: ForgeTokens,
) -> El {
    el().px(6.0)
        .py(1.0)
        .radius(t.radius_pill)
        .fill(c(bg))
        .child(text(label.into()).font(type_::LABEL).color(c(fg)))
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

pub fn provider_icon(provider: &str, t: ForgeTokens) -> El {
    let ic = match provider {
        "github" => Icon::GitHub,
        "gitlab" => Icon::GitLab,
        "bitbucket" => Icon::Bitbucket,
        "azure" => Icon::Azure,
        "missing" => Icon::AlertTriangle,
        _ => Icon::LocalRepo,
    };
    let fg = if provider == "missing" {
        t.warning
    } else {
        t.text_secondary
    };
    icon(ic, 14.0, fg)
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
        .px(8.0)
        .py(6.0)
        .radius(t.radius_sm)
        .fill(c(t.bg_input))
        .border(
            t.control_border_width,
            if error_or_warn { c(t.warning) } else { c(t.border) },
        )
        .hover_border(c(t.border_strong))
        .child(child)
}

pub fn command_palette_overlay(s: &ForgeAppState, t: ForgeTokens) -> El {
    command_palette::command_palette_overlay(s, t)
}

pub fn context_menu_overlay(s: &ForgeAppState, t: ForgeTokens) -> El {
    context_menu::context_menu_overlay(s, t)
}
