use crate::components::icons::Icon;
use crate::components::{icon_btn, primary_btn, secondary_btn, with_shadow};
use crate::state::{c, ForgeAppState};
use forge_theme::ForgeTokens;
use rune::tok::type_;
use rune::{col, el, row, text, El, ScrollSpec};

/// Responsive, skin-aware modal dialog frame with backdrop click-outside and Escape dismissal.
pub fn modal_frame(
    key: impl Into<String>,
    title: impl Into<String>,
    subtitle: Option<String>,
    width: f32,
    max_height: f32,
    body: El,
    error: Option<&str>,
    primary_label: Option<&str>,
    on_primary: Option<Box<dyn Fn(&mut ForgeAppState) + 'static>>,
    secondary_label: Option<&str>,
    t: ForgeTokens,
) -> El {
    let key_str = key.into();
    let title_str = title.into();
    let title_a11y = title_str.clone();

    let mut header = col().w_full().min_w(0.0).gap(4.0).child(
        row()
            .w_full()
            .min_w(0.0)
            .justify_between()
            .items_center()
            .gap(10.0)
            .child(text(title_str).font(type_::TITLE).color(c(t.text)).truncate())
            .child(
                icon_btn(
                    "modal-close-btn",
                    Icon::Close,
                    "Close",
                    false,
                    false,
                    t,
                ).on_press(
                    |s: &mut ForgeAppState| {
                        s.active_modal = None;
                        s.modal_error = None;
                    },
                ),
            ),
    );
    if let Some(sub) = subtitle {
        if !sub.is_empty() {
            header = header.child(
                text(sub)
                    .font(type_::BODY)
                    .color(c(t.text_muted))
                    .w_full()
                    .min_w(0.0)
                    .wrap(),
            );
        }
    }

    let mut footer_row = row().w_full().flex_wrap().justify_end().items_center().gap(8.0);
    if let Some(sec) = secondary_label {
        footer_row = footer_row.child(
            secondary_btn("modal-cancel-btn", sec, t).on_press(|s: &mut ForgeAppState| {
                s.active_modal = None;
                s.modal_error = None;
            }),
        );
    }
    if let (Some(prim), Some(cb)) = (primary_label, on_primary) {
        footer_row = footer_row.child(
            primary_btn("modal-primary-btn", prim, false, t)
                .default_button()
                .on_press(move |s: &mut ForgeAppState| {
                    cb(s);
                }),
        );
    }

    let mut dialog = with_shadow(
        col()
            .key("modal-dialog")
            .role("dialog")
            .label(title_a11y)
            .modal(true, |s: &mut ForgeAppState| {
                s.active_modal = None;
                s.modal_error = None;
            })
            .w_full()
            .min_w(0.0)
            .max_w(width)
            .max_h(max_height)
            .padding(18.0)
            .gap(12.0)
            .radius(t.radius_lg)
            .fill(c(t.surface))
            .border(t.panel_border_width, c(t.border)),
        t,
        t.shadow_lg_offset,
    )
        .child(
            el().w_full()
                .min_w(0.0)
                .pb(10.0)
                .border_sides([0.0, 0.0, t.panel_border_width, 0.0], c(t.border))
                .child(header),
        )
        .child(
            col()
                .w_full()
                .min_w(0.0)
                .shrink()
                .min_h(0.0)
                .max_h((max_height - 135.0).max(160.0))
                .scroll(ScrollSpec::default())
                .gap(10.0)
                .child(body),
        );

    if let Some(err) = error {
        if !err.is_empty() {
            dialog = dialog.child(
                el().key("modal-error-text")
                    .w_full()
                    .padding(8.0)
                    .radius(t.radius_sm)
                    .fill(c(t.danger_bg))
                    .border(1.0, c(t.danger_border))
                    .child(text(err.to_string()).font(type_::BODY).color(c(t.deleted))),
            );
        }
    }

    if secondary_label.is_some() || primary_label.is_some() {
        dialog = dialog.child(
            el().w_full()
                .pt(10.0)
                .border_sides([1.0, 0.0, 0.0, 0.0], c(t.border_muted))
                .child(footer_row),
        );
    }

    el().key(format!("{key_str}-overlay"))
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .padding(12.0)
        .center()
        .on_escape(|s: &mut ForgeAppState, _tx| {
            s.active_modal = None;
            s.modal_error = None;
        })
        .child(
            el().key(format!("{key_str}-backdrop"))
                .absolute(0.0, 0.0)
                .w_full()
                .h_full()
                .fill(c(t.bg_overlay)),
        )
        .child(dialog)
}
