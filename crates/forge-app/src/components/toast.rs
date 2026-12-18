use crate::components::icons::{icon, Icon};
use crate::components::{secondary_btn, with_shadow};
use crate::state::{c, ForgeAppState, ModalKind};
use forge_i18n::errors::{localize_git_error, GitErrorKind};
use forge_theme::ForgeTokens;
use rune::tok::type_;
use rune::{col, el, row, text, Cursor, El};

pub fn toast_banner(s: &ForgeAppState, t: ForgeTokens) -> El {
    let parsed = localize_git_error(&s.status_message, s.locale);
    let is_error = s.status_is_error
        || parsed.kind != GitErrorKind::Unknown
        || s.status_message.to_ascii_lowercase().contains("error")
        || s.status_message.to_ascii_lowercase().contains("failed");

    let border_col = if is_error { c(t.deleted) } else { c(t.accent) };
    let bg = if is_error { c(t.danger_bg) } else { c(t.surface_elevated) };

    let mut actions = row().gap(6.0).items_center();
    if parsed.kind == GitErrorKind::MergeConflict {
        actions = actions.child(
            secondary_btn("toast-open-conflict", s.i18n.t(s.locale, "changes.resolveConflictBtn"), t)
                .on_press(|s: &mut ForgeAppState| {
                    if let Some(cf) = s.files.iter().find(|f| f.is_conflict).map(|f| f.path.clone()) {
                        s.open_conflict_editor(&cf);
                    } else {
                        s.active_modal = Some(ModalKind::ConflictEditor);
                    }
                }),
        );
    }
    actions = actions.child(
        el().key("toast-dismiss")
            .size(24.0, 24.0)
            .center()
            .radius(t.radius_sm)
            .fill(c(t.surface))
            .hover_fill(c(t.bg_subtle))
            .border(1.0, c(t.border))
            .cursor(Cursor::Pointer)
            .on_press(|s: &mut ForgeAppState| {
                s.status_message.clear();
                s.status_is_error = false;
            })
            .child(icon(Icon::Close, 12.0, t.text)),
    );

    with_shadow(
        el().key("toast-banner")
            .absolute(16.0, s.window_size[1] - 96.0)
            .max_w(460.0)
            .padding(10.0)
            .radius(t.radius_md)
            .fill(bg)
            .border(t.panel_border_width, border_col),
        t,
        t.shadow_md_offset,
    )
        .child(
            row()
                .w_full()
                .gap(10.0)
                .items_center()
                .justify_between()
                .child(
                    col()
                        .gap(2.0)
                        .grow(1.0)
                        .child(
                            text(if is_error { "Error" } else { "Notice" })
                                .font(type_::LABEL)
                                .color(border_col),
                        )
                        .child(text(parsed.localized).font(type_::BODY).color(c(t.text))),
                )
                .child(actions),
        )
}
