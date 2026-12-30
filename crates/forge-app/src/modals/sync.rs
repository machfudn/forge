use crate::components::dropdown::dropdown_trigger;
use crate::components::icons::{icon, Icon};
use crate::components::modal::modal_frame;
use crate::components::{forge_multiline_input, multiline_input_box, secondary_btn};
use crate::state::{c, DropdownId, ForgeAppState};
use crate::utils::{convert_ssh_to_https_url, set_text_edit};
use forge_theme::ForgeTokens;
use rune::tok::type_;
use rune::{col, row, text, El};

pub fn pull_first_modal(s: &ForgeAppState, t: ForgeTokens) -> El {
    let branch = s.current_branch.clone();
    let subtitle = s.i18n.t_with(s.locale, "pullFirstModal.subtitle", &[("branch", &branch)]);

    let body = col()
        .w_full()
        .gap(10.0)
        .child(
            row()
                .gap(8.0)
                .items_center()
                .padding(8.0)
                .radius(t.radius_sm)
                .fill(c(t.warn_bg))
                .border(1.0, c(t.warn_border))
                .child(icon(Icon::Download, 16.0, t.warning))
                .child(text(s.i18n.t(s.locale, "pullFirstModal.explanation")).font(type_::BODY).color(c(t.text)).grow(1.0).wrap()),
        )
        .child(
            row()
                .w_full()
                .gap(8.0)
                .child(
                    secondary_btn("pull-first-fetch-only", s.i18n.t(s.locale, "pullFirstModal.fetchOnlyBtn"), t)
                        .on_press(|s: &mut ForgeAppState| {
                            s.active_modal = None;
                            s.fetch_origin();
                        }),
                ),
        );

    modal_frame(
        "pull-first",
        s.i18n.t(s.locale, "pullFirstModal.title"),
        Some(subtitle),
        500.0,
        360.0,
        body,
        s.modal_error.as_deref(),
        Some(s.i18n.t(s.locale, "pullFirstModal.pullAndRetryBtn")),
        Some(Box::new(|s: &mut ForgeAppState| {
            let branch = s.current_branch.clone();
            match forge_core::git::pull(&s.repo_path, Some("origin"), Some(&branch), None, None) {
                Ok(_) => match forge_core::git::push(&s.repo_path, Some("origin"), Some(&branch), None) {
                    Ok(_) => {
                        s.active_modal = None;
                        s.refresh_repo();
                        let msg = s.i18n.t(s.locale, "app.status.pushDone").to_string();
                        s.set_status(msg, false);
                    }
                    Err(e) => s.handle_git_sync_error(&e),
                },
                Err(e) => s.handle_git_sync_error(&e),
            }
        })),
        Some(s.i18n.t(s.locale, "common.cancel")),
        t,
    )
}

pub fn pull_message_modal(s: &ForgeAppState, t: ForgeTokens) -> El {
    let branch_label = if s.modal_input_1_edit.text.trim().is_empty() {
        s.current_branch.clone()
    } else {
        s.modal_input_1_edit.text.trim().to_string()
    };
    let subtitle = s.i18n.t_with(s.locale, "pullMessageModal.subtitle", &[("branch", &branch_label)]);

    let body = col()
        .w_full()
        .gap(10.0)
        .child(
            text(s.i18n.t(s.locale, "pullMessageModal.hint"))
                .font(type_::BODY)
                .color(c(t.text_muted))
                .w_full()
                .min_w(0.0)
                .wrap(),
        )
        .child(dropdown_trigger(
            "pull-msg-branch-dd",
            DropdownId::PullMessageBranch,
            &branch_label,
            s.open_dropdown == Some(DropdownId::PullMessageBranch),
            t,
            |s| s.toggle_dropdown(DropdownId::PullMessageBranch),
        ))
        .child(
            multiline_input_box(
                forge_multiline_input(
                    &s.modal_input_2_edit,
                    "modal-input-2",
                    s.i18n.t(s.locale, "pullMessageModal.placeholder"),
                    13.0,
                    76.0,
                    t,
                )
                .on_edit(|s: &mut ForgeAppState| &mut s.modal_input_2_edit),
                76.0,
                160.0,
                false,
                t,
            ),
        );

    modal_frame(
        "pull-message",
        s.i18n.t(s.locale, "pullMessageModal.title"),
        Some(subtitle),
        480.0,
        400.0,
        body,
        s.modal_error.as_deref(),
        Some(s.i18n.t(s.locale, "pullMessageModal.confirm")),
        Some(Box::new(|s: &mut ForgeAppState| {
            let target = if s.modal_input_1_edit.text.trim().is_empty() {
                format!("origin/{}", s.current_branch)
            } else {
                s.modal_input_1_edit.text.trim().to_string()
            };
            let msg = s.modal_input_2_edit.text.trim().to_string();
            let msg_opt = if msg.is_empty() { None } else { Some(msg.as_str()) };
            match forge_core::git::merge_branch(&s.repo_path, &target, msg_opt) {
                Ok(res) => {
                    set_text_edit(&mut s.modal_input_2_edit, "");
                    s.active_modal = None;
                    s.refresh_repo();
                    s.set_status(res, false);
                }
                Err(e) => s.handle_git_sync_error(&e),
            }
        })),
        Some(s.i18n.t(s.locale, "pullMessageModal.cancel")),
        t,
    )
}

pub fn saml_auth_modal(s: &ForgeAppState, t: ForgeTokens) -> El {
    let body = col()
        .w_full()
        .gap(8.0)
        .child(
            row()
                .gap(8.0)
                .items_center()
                .padding(8.0)
                .radius(t.radius_sm)
                .fill(c(t.warn_bg))
                .border(1.0, c(t.warn_border))
                .child(icon(Icon::Lock, 16.0, t.warning))
                .child(text(s.i18n.t(s.locale, "samlModal.explanation")).font(type_::BODY).color(c(t.text)).grow(1.0).wrap()),
        )
        .child(text(s.i18n.t(s.locale, "samlModal.stepsTitle")).font(type_::TITLE).color(c(t.text)))
        .child(
            text(s.i18n.t(s.locale, "samlModal.step1"))
                .font(type_::BODY)
                .color(c(t.text))
                .w_full()
                .min_w(0.0)
                .wrap(),
        )
        .child(
            text(s.i18n.t(s.locale, "samlModal.step2"))
                .font(type_::BODY)
                .color(c(t.text))
                .w_full()
                .min_w(0.0)
                .wrap(),
        )
        .child(
            text(s.i18n.t(s.locale, "samlModal.step3"))
                .font(type_::BODY)
                .color(c(t.text))
                .w_full()
                .min_w(0.0)
                .wrap(),
        )
        .child(
            secondary_btn("saml-open-tokens", s.i18n.t(s.locale, "samlModal.openSettingsBtn"), t)
                .on_press(|_s: &mut ForgeAppState| {
                    let _ = crate::platform::open_external("https://github.com/settings/tokens");
                }),
        );

    modal_frame(
        "saml-auth",
        s.i18n.t(s.locale, "samlModal.title"),
        Some(s.i18n.t(s.locale, "samlModal.subtitle").into()),
        520.0,
        440.0,
        body,
        s.modal_error.as_deref(),
        Some(s.i18n.t(s.locale, "samlModal.retryBtn")),
        Some(Box::new(|s: &mut ForgeAppState| {
            s.active_modal = None;
            s.push_origin();
        })),
        Some(s.i18n.t(s.locale, "common.close")),
        t,
    )
}

pub fn ssh_remote_switch_modal(s: &ForgeAppState, t: ForgeTokens) -> El {
    let origin = s.remote_infos.iter().find(|r| r.name == "origin").or_else(|| s.remote_infos.first());
    let cur_url = origin.map(|r| r.url.clone()).unwrap_or_else(|| "git@github.com:user/repo.git".into());
    let suggested = convert_ssh_to_https_url(&cur_url);

    let body = col()
        .w_full()
        .gap(10.0)
        .child(
            row()
                .gap(8.0)
                .items_center()
                .padding(8.0)
                .radius(t.radius_sm)
                .fill(c(t.accent_soft))
                .border(1.0, c(t.accent))
                .child(icon(Icon::Key, 16.0, t.text_accent))
                .child(text(s.i18n.t(s.locale, "sshModal.whySwitchDesc")).font(type_::BODY).color(c(t.text)).grow(1.0).wrap()),
        )
        .child(
            col()
                .w_full()
                .padding(8.0)
                .gap(4.0)
                .fill(c(t.bg_subtle))
                .border(1.0, c(t.border))
                .child(text(s.i18n.t(s.locale, "sshModal.currentRemote")).font(type_::LABEL).color(c(t.text_muted)))
                .child(text(cur_url).font(type_::BODY).color(c(t.text)))
                .child(text(s.i18n.t(s.locale, "sshModal.targetRemote")).font(type_::LABEL).color(c(t.text_accent)))
                .child(text(suggested.clone()).font(type_::BODY).color(c(t.text))),
        );

    modal_frame(
        "ssh-remote-switch",
        s.i18n.t(s.locale, "sshModal.title"),
        Some(s.i18n.t(s.locale, "sshModal.subtitle").into()),
        540.0,
        440.0,
        body,
        s.modal_error.as_deref(),
        Some(s.i18n.t(s.locale, "sshModal.switchBtn")),
        Some(Box::new(move |s: &mut ForgeAppState| {
            match forge_core::git::set_remote_url(&s.repo_path, "origin", &suggested) {
                Ok(_) => {
                    s.active_modal = None;
                    s.refresh_repo();
                    let msg = s.i18n.t(s.locale, "sshModal.switchSuccess").to_string();
                    s.set_status(msg, false);
                }
                Err(e) => s.modal_error = Some(e),
            }
        })),
        Some(s.i18n.t(s.locale, "common.cancel")),
        t,
    )
}

pub fn workflow_scope_modal(s: &ForgeAppState, t: ForgeTokens) -> El {
    let body = col()
        .w_full()
        .gap(8.0)
        .child(
            row()
                .gap(8.0)
                .items_center()
                .padding(8.0)
                .radius(t.radius_sm)
                .fill(c(t.warn_bg))
                .border(1.0, c(t.warn_border))
                .child(icon(Icon::Actions, 16.0, t.warning))
                .child(text(s.i18n.t(s.locale, "workflowModal.explanation")).font(type_::BODY).color(c(t.text)).grow(1.0).wrap()),
        )
        .child(text(s.i18n.t(s.locale, "workflowModal.stepsTitle")).font(type_::TITLE).color(c(t.text)))
        .child(
            text(s.i18n.t(s.locale, "workflowModal.step1"))
                .font(type_::BODY)
                .color(c(t.text))
                .w_full()
                .min_w(0.0)
                .wrap(),
        )
        .child(
            text(s.i18n.t(s.locale, "workflowModal.step2Classic"))
                .font(type_::BODY)
                .color(c(t.text))
                .w_full()
                .min_w(0.0)
                .wrap(),
        )
        .child(
            text(s.i18n.t(s.locale, "workflowModal.step2FineGrained"))
                .font(type_::BODY)
                .color(c(t.text))
                .w_full()
                .min_w(0.0)
                .wrap(),
        )
        .child(
            secondary_btn("wf-open-tokens", s.i18n.t(s.locale, "workflowModal.openGithubTokens"), t)
                .on_press(|_s: &mut ForgeAppState| {
                    let _ = crate::platform::open_external("https://github.com/settings/tokens");
                }),
        );

    modal_frame(
        "workflow-scope",
        s.i18n.t(s.locale, "workflowModal.title"),
        Some(s.i18n.t(s.locale, "workflowModal.subtitle").into()),
        540.0,
        460.0,
        body,
        s.modal_error.as_deref(),
        Some(s.i18n.t(s.locale, "workflowModal.retryPush")),
        Some(Box::new(|s: &mut ForgeAppState| {
            s.active_modal = None;
            s.push_origin();
        })),
        Some(s.i18n.t(s.locale, "common.close")),
        t,
    )
}
