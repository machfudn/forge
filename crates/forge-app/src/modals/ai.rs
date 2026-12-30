use crate::components::modal::modal_frame;
use crate::components::{control_btn, forge_multiline_input, multiline_input_box, secondary_btn};
use crate::state::{c, ForgeAppState, SettingsTab};
use forge_theme::ForgeTokens;
use rune::tok::type_;
use rune::{col, el, row, text, El, Key, KeyEvent, ScrollSpec};

pub fn ai_assistant_modal(s: &ForgeAppState, t: ForgeTokens) -> El {
    let modes = row()
        .w_full()
        .flex_wrap()
        .gap(6.0)
        .child(
            control_btn("ai-mode-ask", s.i18n.t(s.locale, "ai.modeAsk"), s.ai_task == "custom_ask", t)
                .on_press(|s: &mut ForgeAppState| s.ai_task = "custom_ask".into()),
        )
        .child(
            control_btn("ai-mode-commit", s.i18n.t(s.locale, "ai.generateCommitBtn"), s.ai_task == "commit_message", t)
                .on_press(|s: &mut ForgeAppState| s.ai_task = "commit_message".into()),
        )
        .child(
            control_btn("ai-mode-diff", s.i18n.t(s.locale, "ai.modeExplainDiff"), s.ai_task == "explain_diff", t)
                .on_press(|s: &mut ForgeAppState| s.ai_task = "explain_diff".into()),
        )
        .child(
            control_btn("ai-mode-review", s.i18n.t(s.locale, "ai.modeReview"), s.ai_task == "review_changes", t)
                .on_press(|s: &mut ForgeAppState| s.ai_task = "review_changes".into()),
        );

    let mut body = col()
        .w_full()
        .gap(10.0)
        .child(modes)
        .child(
            row()
                .w_full()
                .justify_between()
                .items_center()
                .child(text(s.i18n.t(s.locale, "ai.promptLabel")).font(type_::LABEL).color(c(t.text)))
                .child(
                    secondary_btn("ai-open-settings", s.i18n.t(s.locale, "ai.configureBtn"), t)
                        .on_press(|s: &mut ForgeAppState| s.open_settings_modal(SettingsTab::Ai)),
                ),
        )
        .child(
            multiline_input_box(
                forge_multiline_input(
                    &s.modal_input_1_edit,
                    "ai-prompt-input",
                    s.i18n.t(s.locale, "ai.promptPlaceholder"),
                    13.0,
                    88.0,
                    t,
                )
                .autofocus()
                .on_edit(|s: &mut ForgeAppState| &mut s.modal_input_1_edit),
                88.0,
                190.0,
                false,
                t,
            ),
        );

    if s.ai_loading {
        body = body.child(
            el().w_full()
                .padding(10.0)
                .radius(t.radius_sm)
                .fill(c(t.accent_soft))
                .border(1.0, c(t.accent))
                .child(text(s.i18n.t(s.locale, "uiText.generatingAi")).font(type_::BODY).color(c(t.text_accent))),
        );
    } else if !s.ai_response.is_empty() {
        body = body.child(
            col()
                .w_full()
                .padding(10.0)
                .gap(6.0)
                .max_h(220.0)
                .scroll(ScrollSpec::default())
                .radius(t.radius_sm)
                .fill(c(t.surface_elevated))
                .border(1.0, c(t.border))
                .child(text(s.i18n.t(s.locale, "ai.responseHeader")).font(type_::LABEL).color(c(t.text_accent)))
                .child(text(s.ai_response.clone()).font(type_::BODY).color(c(t.text))),
        );
    }

    let body = body.on_key_preview(|s: &mut ForgeAppState, e: &KeyEvent, _tx| {
        if (e.mods.ctrl || e.mods.cmd) && e.key == Key::Enter {
            if !s.ai_loading {
                let prompt = s.modal_input_1_edit.text.trim().to_string();
                let task = s.ai_task.clone();
                let apply_commit = task == "commit_message";
                let waker = s.ui_waker.clone();
                s.start_ai_task_async(&task, &prompt, apply_commit, waker);
            }
            return true;
        }
        false
    });

    modal_frame(
        "ai-assistant",
        s.i18n.t(s.locale, "ai.assistantTitle"),
        None,
        640.0,
        560.0,
        body,
        s.modal_error.as_deref(),
        Some(if s.ai_loading { s.i18n.t(s.locale, "uiText.sending") } else { s.i18n.t(s.locale, "ai.sendBtn") }),
        Some(Box::new(|s: &mut ForgeAppState| {
            if s.ai_loading {
                return;
            }
            let prompt = s.modal_input_1_edit.text.trim().to_string();
            let task = s.ai_task.clone();
            let apply_commit = task == "commit_message";
            let waker = s.ui_waker.clone();
            s.start_ai_task_async(&task, &prompt, apply_commit, waker);
        })),
        Some(s.i18n.t(s.locale, "common.close")),
        t,
    )
}

