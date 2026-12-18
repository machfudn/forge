pub mod command_palette;
pub mod commit_graph;
pub mod context_menu;
pub mod dropdown;
pub mod modal;
pub mod option_card;
pub mod terminal_drawer;
pub mod toast;

use crate::state::{c, ForgeAppState};
use forge_theme::ForgeTokens;
use rune::tok::type_;
use rune::{el, text, El, Shadow};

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
    let mut box_el = el()
        .key(key.into())
        .px(10.0)
        .py(5.0)
        .radius(t.radius_sm)
        .fill(bg)
        .border(t.control_border_width, c(t.border));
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
        .border(t.control_border_width, border_col);
    if !disabled {
        btn = with_shadow(btn, t, t.shadow_sm_offset);
    }
    btn.child(text(label.into()).font(type_::BODY).color(fg))
}

pub fn secondary_btn(
    key: impl Into<String>,
    label: impl Into<String>,
    t: ForgeTokens,
) -> El {
    el().key(key.into())
        .px(10.0)
        .py(5.0)
        .radius(t.radius_sm)
        .fill(c(t.surface_elevated))
        .border(t.control_border_width, c(t.border))
        .child(text(label.into()).font(type_::BODY).color(c(t.text)))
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
        .border(t.control_border_width, c(t.border));
    with_shadow(btn, t, t.shadow_sm_offset)
        .child(text(label.into()).font(type_::BODY).color(c([1.0, 1.0, 1.0, 1.0])))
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

pub fn provider_icon(provider: &str, t: ForgeTokens) -> El {
    let badge = match provider {
        "github" => "GH",
        "gitlab" => "GL",
        "bitbucket" => "BB",
        "azure" => "AZ",
        "local" => "DIR",
        _ => "GIT",
    };
    el().key("provider-icon")
        .px(5.0)
        .py(2.0)
        .radius(t.radius_sm)
        .fill(c(t.bg_subtle))
        .border(1.0, c(t.border))
        .child(text(badge).font(type_::LABEL).color(c(t.text)))
}

pub fn command_palette_overlay(s: &ForgeAppState, t: ForgeTokens) -> El {
    command_palette::command_palette_overlay(s, t)
}

pub fn context_menu_overlay(s: &ForgeAppState, t: ForgeTokens) -> El {
    context_menu::context_menu_overlay(s, t)
}
