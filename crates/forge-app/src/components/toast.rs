use crate::components::icons::{icon, Icon};
use crate::components::{primary_btn, secondary_btn, with_shadow};
use crate::state::{c, ForgeAppState, ModalKind, SettingsTab, ToastAction};
use forge_i18n::errors::{localize_git_error, GitErrorKind};
use forge_theme::ForgeTokens;
use rune::tok::type_;
use rune::{col, el, row, text, Cursor, El};

pub fn toast_banner(s: &ForgeAppState, win_size: (f32, f32), t: ForgeTokens) -> El {
    let raw_msg = &s.toast_message;
    let parsed = localize_git_error(raw_msg, s.locale);
    let is_error = s.toast_is_error
        || parsed.kind != GitErrorKind::Unknown
        || raw_msg.to_ascii_lowercase().contains("error")
        || raw_msg.to_ascii_lowercase().contains("failed");

    let border_col = if is_error {
        c(t.deleted)
    } else if s.toast_action_kind == Some(ToastAction::OpenUpdates) {
        c(t.accent)
    } else if s.toast_action_kind == Some(ToastAction::PushTags) {
        c(t.warning)
    } else {
        c(t.added)
    };
    let bg = if is_error {
        c(t.danger_bg)
    } else {
        c(t.surface_elevated)
    };
    let header_text = if is_error {
        s.i18n.t(s.locale, "toast.headerError")
    } else if s.toast_action_kind == Some(ToastAction::OpenUpdates) {
        s.i18n.t(s.locale, "toast.headerUpdate")
    } else {
        s.i18n.t(s.locale, "toast.headerNotice")
    };
    let body_text = if is_error {
        parsed.localized
    } else {
        raw_msg.clone()
    };

    let mut actions = row().gap(6.0).items_center().shrink_by(0.0);
    if s.toast_action_kind == Some(ToastAction::ResolveConflict)
        || parsed.kind == GitErrorKind::MergeConflict
    {
        actions = actions.child(
            secondary_btn(
                "toast-open-conflict",
                s.i18n.t(s.locale, "changes.resolveConflictBtn"),
                t,
            )
            .on_press(|s: &mut ForgeAppState| {
                s.dismiss_toast();
                if let Some(cf) = s
                    .files
                    .iter()
                    .find(|f| f.is_conflict)
                    .map(|f| f.path.clone())
                {
                    s.open_conflict_editor(&cf);
                } else {
                    s.active_modal = Some(ModalKind::ConflictEditor);
                }
            }),
        );
    } else if s.toast_action_kind == Some(ToastAction::OpenUpdates) {
        actions = actions.child(
            primary_btn(
                "toast-open-updates",
                s.i18n.t(s.locale, "app.status.viewReleaseNotesBtn"),
                false,
                t,
            )
            .on_press(|s: &mut ForgeAppState| {
                s.dismiss_toast();
                s.open_settings_modal(SettingsTab::Updates);
            }),
        );
    } else if s.toast_action_kind == Some(ToastAction::PushTags) {
        actions = actions.child(
            secondary_btn(
                "toast-push-tags",
                s.i18n.t(s.locale, "app.status.pushTagsActionBtn"),
                t,
            )
            .on_press(|s: &mut ForgeAppState| {
                s.dismiss_toast();
                s.open_push_tags_modal();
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
                s.dismiss_toast();
            })
            .child(icon(Icon::Close, 12.0, t.text)),
    );

    let max_toast_w = (win_size.0 - 32.0).clamp(220.0, 460.0);
    let toast_y = (win_size.1 - 108.0).max(56.0);

    with_shadow(
        el().key("toast-banner")
            .absolute(16.0, toast_y)
            .w_full()
            .max_w(max_toast_w)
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
            .min_w(0.0)
            .gap(10.0)
            .items_center()
            .justify_between()
            .child(
                col()
                    .gap(2.0)
                    .min_w(0.0)
                    .grow(1.0)
                    .shrink()
                    .child(
                        text(header_text)
                            .font(type_::LABEL)
                            .color(border_col)
                            .truncate(),
                    )
                    .child(
                        text(body_text)
                            .font(type_::BODY)
                            .color(c(t.text))
                            .w_full()
                            .min_w(0.0)
                            .wrap()
                            .wrap_anywhere(),
                    ),
            )
            .child(actions),
    )
}
