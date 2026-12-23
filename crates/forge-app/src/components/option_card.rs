use crate::components::{badge_pill, with_shadow};
use crate::state::{c, ForgeAppState};
use forge_theme::ForgeTokens;
use rune::tok::type_;
use rune::{col, el, row, text, El};

pub fn option_card<F>(
    key: impl Into<String>,
    title: &str,
    description: &str,
    badge: Option<(&str, bool)>, // (label, is_warning)
    selected: bool,
    t: ForgeTokens,
    on_select: F,
) -> El
where
    F: Fn(&mut ForgeAppState) + 'static,
{
    let bg = if selected {
        c(t.bg_selected)
    } else {
        c(t.surface_elevated)
    };
    let border_col = if selected { c(t.accent) } else { c(t.border) };
    let badge_dot = if selected { "●" } else { "○" };

    let mut title_row = row()
        .w_full()
        .gap(8.0)
        .items_center()
        .justify_between()
        .child(text(title.to_string()).font(type_::BODY).color(c(t.text)));

    if let Some((b_label, is_warn)) = badge {
        if is_warn {
            title_row = title_row.child(badge_pill(
                b_label,
                t.warn_bg,
                t.warning,
                t.warn_border,
                t,
            ));
        } else {
            title_row = title_row.child(badge_pill(
                b_label,
                t.accent_soft,
                t.text_accent,
                t.accent,
                t,
            ));
        }
    }

    let mut card = el()
        .key(key.into())
        .w_full()
        .padding(12.0)
        .radius(t.radius_md)
        .fill(bg)
        .border(if selected { 2.0 } else { t.control_border_width }, border_col)
        .on_press(on_select);

    if selected && t.shadow_sm_offset > 0.0 {
        card = with_shadow(card, t, t.shadow_sm_offset);
    }

    card.child(
        row()
            .w_full()
            .gap(10.0)
            .items_center()
            .child(
                text(badge_dot)
                    .font(type_::BODY)
                    .color(if selected { c(t.accent) } else { c(t.text_muted) }),
            )
            .child(
                col()
                    .gap(3.0)
                    .w_full()
                    .child(title_row)
                    .child(text(description.to_string()).font(type_::LABEL).color(c(t.text_muted))),
            ),
    )
}
