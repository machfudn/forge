use crate::components::icons::{icon, Icon};
use crate::components::modal::modal_frame;
use crate::components::{
    badge_pill, checkbox_row, control_btn, input_box, secondary_btn, with_shadow,
};
use crate::state::{c, ForgeAppState, InspectTab, SettingsTab};
use crate::utils::set_text_edit;
use forge_core::ai::AiProviderKind;
use forge_i18n::Locale;
use forge_theme::{ForgeTokens, Skin, ThemeMode};
use rune::tok::type_;
use rune::{col, el, row, text, text_input, Cursor, El, ScrollSpec};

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
            input_box(
                text_input(&s.modal_input_1_edit, rune::TextStyle::new(13.0, 400.0))
                    .key("ai-prompt-input")
                    .return_inserts_newline(true)
                    .placeholder(s.i18n.t(s.locale, "ai.promptPlaceholder"), c(t.text_muted))
                    .on_edit(|s: &mut ForgeAppState| &mut s.modal_input_1_edit),
                false,
                t,
            )
            .min_h(88.0),
        );

    if !s.ai_response.is_empty() {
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

    modal_frame(
        "ai-assistant",
        s.i18n.t(s.locale, "ai.assistantTitle"),
        None,
        640.0,
        560.0,
        body,
        s.modal_error.as_deref(),
        Some(s.i18n.t(s.locale, "ai.sendBtn")),
        Some(Box::new(|s: &mut ForgeAppState| {
            let prompt = s.modal_input_1_edit.text.trim().to_string();
            let task = s.ai_task.clone();
            match s.ai_manager.run_task(&task, &prompt, Some(&s.repo_path), None) {
                Ok(res) => {
                    s.ai_response = res.content.clone();
                    if task == "commit_message" {
                        let (sum, desc) = forge_core::ai::parse_commit_suggestion(&res.content);
                        if let Some(su) = sum {
                            set_text_edit(&mut s.commit_summary_edit, &su);
                        }
                        if let Some(de) = desc {
                            s.show_description = true;
                            set_text_edit(&mut s.commit_body_edit, &de);
                        }
                    }
                    s.modal_error = None;
                }
                Err(e) => {
                    s.modal_error = Some(e);
                }
            }
        })),
        Some(s.i18n.t(s.locale, "common.close")),
        t,
    )
}

pub fn file_inspect_modal(s: &ForgeAppState, t: ForgeTokens) -> El {
    let tabs = row()
        .w_full()
        .gap(6.0)
        .child(
            control_btn("inspect-tab-blame", s.i18n.t(s.locale, "inspect.tabBlame"), s.inspect_tab == InspectTab::Blame, t)
                .on_press(|s: &mut ForgeAppState| s.inspect_tab = InspectTab::Blame),
        )
        .child(
            control_btn("inspect-tab-history", s.i18n.t(s.locale, "inspect.tabFileHistory"), s.inspect_tab == InspectTab::FileHistory, t)
                .on_press(|s: &mut ForgeAppState| s.inspect_tab = InspectTab::FileHistory),
        );

    let mut content = col().w_full().h(360.0).gap(2.0).scroll(ScrollSpec::default());
    match s.inspect_tab {
        InspectTab::Blame => {
            if s.blame_lines.is_empty() {
                content = content.child(text(s.i18n.t(s.locale, "inspect.emptyBlame")).font(type_::BODY).color(c(t.text_muted)));
            } else {
                for (i, bl) in s.blame_lines.iter().take(250).enumerate() {
                    content = content.child(
                        row()
                            .key(format!("blame-ln-{i}"))
                            .w_full()
                            .px(6.0)
                            .py(2.0)
                            .gap(8.0)
                            .fill(if i % 2 == 0 { c(t.surface) } else { c(t.bg_panel) })
                            .child(text(format!("{:>4}", bl.line_no)).font(type_::LABEL).color(c(t.text_muted)))
                            .child(text(bl.short_sha.clone()).font(type_::LABEL).color(c(t.text_accent)))
                            .child(text(bl.author.clone()).font(type_::LABEL).color(c(t.text_secondary)))
                            .child(text(bl.content.clone()).font(type_::LABEL).color(c(t.text))),
                    );
                }
            }
        }
        InspectTab::FileHistory => {
            if s.file_history_commits.is_empty() {
                content = content.child(text(s.i18n.t(s.locale, "inspect.emptyHistory")).font(type_::BODY).color(c(t.text_muted)));
            } else {
                for (i, cm) in s.file_history_commits.iter().enumerate() {
                    content = content.child(
                        row()
                            .key(format!("fhist-{i}"))
                            .w_full()
                            .padding(8.0)
                            .gap(8.0)
                            .radius(t.radius_sm)
                            .fill(c(t.surface_elevated))
                            .border(1.0, c(t.border_muted))
                            .child(text(cm.short_sha.clone()).font(type_::LABEL).color(c(t.text_accent)))
                            .child(text(cm.summary.clone()).font(type_::BODY).color(c(t.text)))
                            .child(text(cm.author.clone()).font(type_::LABEL).color(c(t.text_muted))),
                    );
                }
            }
        }
    }

    let body = col().w_full().gap(10.0).child(tabs).child(content);
    modal_frame(
        "file-inspect",
        s.inspect_file_path.clone(),
        None,
        780.0,
        580.0,
        body,
        s.modal_error.as_deref(),
        None,
        None,
        Some(s.i18n.t(s.locale, "common.close")),
        t,
    )
}

pub fn pull_requests_modal(s: &ForgeAppState, t: ForgeTokens) -> El {
    let tabs = row()
        .w_full()
        .justify_between()
        .items_center()
        .child(
            row()
                .gap(6.0)
                .child(
                    control_btn(
                        "pr-tab-prs",
                        s.i18n.t_with(s.locale, "hgModal.prsTab", &[("count", &s.pull_requests.len().to_string())]),
                        s.pr_tab == 0,
                        t,
                    )
                    .on_press(|s: &mut ForgeAppState| s.pr_tab = 0),
                )
                .child(
                    control_btn(
                        "pr-tab-issues",
                        s.i18n.t_with(s.locale, "hgModal.issuesTab", &[("count", &s.issues.len().to_string())]),
                        s.pr_tab == 1,
                        t,
                    )
                    .on_press(|s: &mut ForgeAppState| s.pr_tab = 1),
                ),
        )
        .child(
            row()
                .gap(6.0)
                .child(
                    secondary_btn("pr-refresh-btn", s.i18n.t(s.locale, "common.refresh"), t)
                        .on_press(|s: &mut ForgeAppState| {
                            let tab = s.pr_tab;
                            s.open_pr_modal(tab);
                        }),
                )
                .child(if s.active_account.is_none() {
                    secondary_btn("pr-auth-btn", s.i18n.t(s.locale, "app.signInGithub"), t)
                        .on_press(|s: &mut ForgeAppState| s.open_accounts_modal())
                } else {
                    el().size(1.0, 1.0)
                }),
        );

    let mut content = col().w_full().h(350.0).gap(6.0).scroll(ScrollSpec::default());
    if s.pr_tab == 0 {
        if s.pull_requests.is_empty() {
            content = content.child(
                el().w_full()
                    .padding(24.0)
                    .center()
                    .child(text(s.i18n.t(s.locale, "hgModal.noOpenPrs")).font(type_::BODY).color(c(t.text_muted))),
            );
        } else {
            for (i, pr) in s.pull_requests.iter().enumerate() {
                let pr_num = pr.number;
                let pr_url = pr.html_url.clone();
                let pr_head = pr.head_branch.clone();
                content = content.child(
                    row()
                        .key(format!("pr-item-{i}"))
                        .w_full()
                        .padding(10.0)
                        .justify_between()
                        .items_center()
                        .radius(t.radius_sm)
                        .fill(c(t.surface_elevated))
                        .hover_fill(c(t.bg_hover))
                        .border(1.0, c(t.border_muted))
                        .child(
                            col()
                                .gap(3.0)
                                .grow(1.0)
                                .child(text(format!("#{} {}", pr.number, pr.title)).font(type_::BODY).color(c(t.text)))
                                .child(
                                    row()
                                        .gap(6.0)
                                        .items_center()
                                        .child(text(format!("@{} · {} → {}", pr.author, pr.head_branch, pr.base_branch)).font(type_::LABEL).color(c(t.text_muted))),
                                ),
                        )
                        .child(
                            row()
                                .gap(6.0)
                                .items_center()
                                .child(badge_pill(pr_head, t.accent_soft, t.text_accent, t.accent, t))
                                .child(
                                    secondary_btn(format!("pr-checkout-{i}"), s.i18n.t(s.locale, "hgModal.checkoutPrBtn"), t)
                                        .on_press(move |s: &mut ForgeAppState| {
                                            match forge_core::git::github::checkout_pull_request(&s.repo_path, pr_num, None, None) {
                                                Ok(_) => {
                                                    s.active_modal = None;
                                                    s.refresh_repo();
                                                    s.set_status(format!("Checked out PR #{pr_num}"), false);
                                                }
                                                Err(e) => s.modal_error = Some(e),
                                            }
                                        }),
                                )
                                .child(
                                    el().key(format!("pr-ext-{i}"))
                                        .size(26.0, 26.0)
                                        .center()
                                        .radius(t.radius_sm)
                                        .fill(c(t.surface))
                                        .hover_fill(c(t.bg_hover))
                                        .border(1.0, c(t.border_muted))
                                        .cursor(Cursor::Pointer)
                                        .on_press(move |_s: &mut ForgeAppState| {
                                            let _ = crate::platform::open_external(&pr_url);
                                        })
                                        .child(icon(Icon::ExternalLink, 12.0, t.text_muted)),
                                ),
                        ),
                );
            }
        }
    } else if s.issues.is_empty() {
        content = content.child(
            el().w_full()
                .padding(24.0)
                .center()
                .child(text(s.i18n.t(s.locale, "hgModal.noOpenIssues")).font(type_::BODY).color(c(t.text_muted))),
        );
    } else {
        for (i, iss) in s.issues.iter().enumerate() {
            let iss_url = iss.html_url.clone();
            content = content.child(
                row()
                    .key(format!("issue-item-{i}"))
                    .w_full()
                    .padding(10.0)
                    .justify_between()
                    .items_center()
                    .radius(t.radius_sm)
                    .fill(c(t.surface_elevated))
                    .hover_fill(c(t.bg_hover))
                    .border(1.0, c(t.border_muted))
                    .child(
                        col()
                            .gap(2.0)
                            .grow(1.0)
                            .child(text(format!("#{} {}", iss.number, iss.title)).font(type_::BODY).color(c(t.text)))
                            .child(text(format!("@{} · {} comments", iss.author, iss.comments_count)).font(type_::LABEL).color(c(t.text_muted))),
                    )
                    .child(
                        el().key(format!("iss-ext-{i}"))
                            .size(26.0, 26.0)
                            .center()
                            .radius(t.radius_sm)
                            .fill(c(t.surface))
                            .hover_fill(c(t.bg_hover))
                            .border(1.0, c(t.border_muted))
                            .cursor(Cursor::Pointer)
                            .on_press(move |_s: &mut ForgeAppState| {
                                let _ = crate::platform::open_external(&iss_url);
                            })
                            .child(icon(Icon::ExternalLink, 12.0, t.text_muted)),
                    ),
            );
        }
    }

    let body = col().w_full().gap(10.0).child(tabs).child(content);
    modal_frame(
        "pull-requests",
        s.i18n.t(s.locale, "hgModal.titlePrFallback"),
        None,
        740.0,
        580.0,
        body,
        s.modal_error.as_deref(),
        None,
        None,
        Some(s.i18n.t(s.locale, "common.close")),
        t,
    )
}

pub fn create_tag_modal(s: &ForgeAppState, t: ForgeTokens) -> El {
    let body = col()
        .w_full()
        .gap(10.0)
        .child(text(s.i18n.t(s.locale, "hgModal.tagNameLabel")).font(type_::LABEL).color(c(t.text)))
        .child(input_box(
            text_input(&s.modal_input_1_edit, rune::TextStyle::new(13.0, 400.0))
                .key("tag-name-input")
                .single_line()
                .placeholder(s.i18n.t(s.locale, "hgModal.tagNamePlaceholder"), c(t.text_muted))
                .on_edit(|s: &mut ForgeAppState| &mut s.modal_input_1_edit),
            false,
            t,
        ))
        .child(text(s.i18n.t(s.locale, "hgModal.targetCommit")).font(type_::LABEL).color(c(t.text_muted)))
        .child(input_box(
            text_input(&s.modal_input_2_edit, rune::TextStyle::new(13.0, 400.0))
                .key("tag-target-input")
                .single_line()
                .placeholder("HEAD", c(t.text_muted))
                .on_edit(|s: &mut ForgeAppState| &mut s.modal_input_2_edit),
            false,
            t,
        ));

    modal_frame(
        "create-tag",
        s.i18n.t(s.locale, "hgModal.titleTag"),
        None,
        460.0,
        360.0,
        body,
        s.modal_error.as_deref(),
        Some(s.i18n.t(s.locale, "hgModal.createTagBtn")),
        Some(Box::new(|s: &mut ForgeAppState| {
            let name = s.modal_input_1_edit.text.trim().to_string();
            let target = s.modal_input_2_edit.text.trim().to_string();
            if name.is_empty() {
                s.modal_error = Some("Tag name is required".into());
                return;
            }
            let tgt = if target.is_empty() { None } else { Some(target.as_str()) };
            match forge_core::git::create_tag(&s.repo_path, &name, tgt) {
                Ok(_) => {
                    set_text_edit(&mut s.modal_input_1_edit, "");
                    s.active_modal = None;
                    s.refresh_repo();
                    let msg = s.i18n.t_with(s.locale, "hgModal.tagCreatedStatus", &[("name", &name)]);
                    s.set_status(msg, false);
                }
                Err(e) => s.modal_error = Some(e),
            }
        })),
        Some(s.i18n.t(s.locale, "common.cancel")),
        t,
    )
}

pub fn rename_tag_modal(s: &ForgeAppState, t: ForgeTokens) -> El {
    let old_tag = s.rename_tag_target.clone();
    let body = col()
        .w_full()
        .gap(10.0)
        .child(text(format!("Rename tag: {old_tag}")).font(type_::BODY).color(c(t.text_muted)))
        .child(input_box(
            text_input(&s.modal_input_1_edit, rune::TextStyle::new(13.0, 400.0))
                .key("rename-tag-input")
                .single_line()
                .on_edit(|s: &mut ForgeAppState| &mut s.modal_input_1_edit),
            false,
            t,
        ));

    modal_frame(
        "rename-tag",
        s.i18n.t(s.locale, "hgModal.titleRenameTag"),
        None,
        440.0,
        320.0,
        body,
        s.modal_error.as_deref(),
        Some(s.i18n.t(s.locale, "common.save")),
        Some(Box::new(move |s: &mut ForgeAppState| {
            let new_name = s.modal_input_1_edit.text.trim().to_string();
            if new_name.is_empty() {
                s.modal_error = Some("Tag name is required".into());
                return;
            }
            match forge_core::git::rename_tag(&s.repo_path, &old_tag, &new_name) {
                Ok(m) => {
                    s.active_modal = None;
                    s.refresh_repo();
                    s.set_status(m, false);
                }
                Err(e) => s.modal_error = Some(e),
            }
        })),
        Some(s.i18n.t(s.locale, "common.cancel")),
        t,
    )
}

pub fn squash_commits_modal(s: &ForgeAppState, t: ForgeTokens) -> El {
    let body = col()
        .w_full()
        .gap(10.0)
        .child(
            text(format!("Squashing the latest {} commits into one commit.", s.squash_count))
                .font(type_::BODY)
                .color(c(t.text_muted)),
        )
        .child(text(s.i18n.t(s.locale, "changes.summaryFieldLabel")).font(type_::LABEL).color(c(t.text)))
        .child(input_box(
            text_input(&s.modal_input_1_edit, rune::TextStyle::new(13.0, 400.0))
                .key("squash-summary-input")
                .single_line()
                .on_edit(|s: &mut ForgeAppState| &mut s.modal_input_1_edit),
            false,
            t,
        ))
        .child(text(s.i18n.t(s.locale, "changes.descLabel")).font(type_::LABEL).color(c(t.text)))
        .child(
            input_box(
                text_input(&s.modal_input_2_edit, rune::TextStyle::new(12.0, 400.0))
                    .key("squash-desc-input")
                    .return_inserts_newline(true)
                    .on_edit(|s: &mut ForgeAppState| &mut s.modal_input_2_edit),
                false,
                t,
            )
            .min_h(72.0),
        );

    modal_frame(
        "squash-commits",
        s.i18n.t(s.locale, "hgModal.titleSquash"),
        None,
        520.0,
        440.0,
        body,
        s.modal_error.as_deref(),
        Some(s.i18n.t(s.locale, "hgModal.titleSquash")),
        Some(Box::new(|s: &mut ForgeAppState| {
            let sum = s.modal_input_1_edit.text.trim().to_string();
            let desc = s.modal_input_2_edit.text.trim().to_string();
            let desc_opt = if desc.is_empty() { None } else { Some(desc.as_str()) };
            match forge_core::git::squash_commits(&s.repo_path, s.squash_count, &sum, desc_opt) {
                Ok(m) => {
                    s.active_modal = None;
                    s.refresh_repo();
                    s.set_status(m, false);
                }
                Err(e) => s.modal_error = Some(e),
            }
        })),
        Some(s.i18n.t(s.locale, "common.cancel")),
        t,
    )
}

pub fn reword_commit_modal(s: &ForgeAppState, t: ForgeTokens) -> El {
    let sha = s.reword_target_sha.clone();
    let body = col()
        .w_full()
        .gap(10.0)
        .child(text(format!("Commit: {}", sha.chars().take(7).collect::<String>())).font(type_::LABEL).color(c(t.text_accent)))
        .child(text(s.i18n.t(s.locale, "changes.summaryFieldLabel")).font(type_::LABEL).color(c(t.text)))
        .child(input_box(
            text_input(&s.modal_input_1_edit, rune::TextStyle::new(13.0, 400.0))
                .key("reword-summary-input")
                .single_line()
                .on_edit(|s: &mut ForgeAppState| &mut s.modal_input_1_edit),
            false,
            t,
        ))
        .child(text(s.i18n.t(s.locale, "changes.descLabel")).font(type_::LABEL).color(c(t.text)))
        .child(
            input_box(
                text_input(&s.modal_input_2_edit, rune::TextStyle::new(12.0, 400.0))
                    .key("reword-desc-input")
                    .return_inserts_newline(true)
                    .on_edit(|s: &mut ForgeAppState| &mut s.modal_input_2_edit),
                false,
                t,
            )
            .min_h(72.0),
        );

    modal_frame(
        "reword-commit",
        s.i18n.t(s.locale, "hgModal.titleReword"),
        None,
        520.0,
        420.0,
        body,
        s.modal_error.as_deref(),
        Some(s.i18n.t(s.locale, "common.save")),
        Some(Box::new(move |s: &mut ForgeAppState| {
            let sum = s.modal_input_1_edit.text.trim().to_string();
            let desc = s.modal_input_2_edit.text.trim().to_string();
            let full = if desc.is_empty() { sum } else { format!("{sum}\n\n{desc}") };
            match forge_core::git::reword_commit(&s.repo_path, &sha, &full) {
                Ok(m) => {
                    s.active_modal = None;
                    s.refresh_repo();
                    s.set_status(m, false);
                }
                Err(e) => s.modal_error = Some(e),
            }
        })),
        Some(s.i18n.t(s.locale, "common.cancel")),
        t,
    )
}

pub fn interactive_rebase_modal(s: &ForgeAppState, t: ForgeTokens) -> El {
    let mut list = col().w_full().gap(4.0).max_h(320.0).scroll(ScrollSpec::default());
    if let Some(plan) = &s.rebase_plan {
        for (i, entry) in plan.entries.iter().enumerate() {
            let act = entry.action.as_str();
            list = list.child(
                row()
                    .key(format!("rebase-row-{i}"))
                    .w_full()
                    .padding(8.0)
                    .justify_between()
                    .items_center()
                    .radius(t.radius_sm)
                    .fill(c(t.surface_elevated))
                    .border(1.0, c(t.border_muted))
                    .child(
                        row()
                            .gap(8.0)
                            .items_center()
                            .child(text(entry.sha.chars().take(7).collect::<String>()).font(type_::LABEL).color(c(t.text_accent)))
                            .child(text(entry.message.clone()).font(type_::BODY).color(c(t.text))),
                    )
                    .child(
                        row()
                            .gap(4.0)
                            .child(
                                secondary_btn(format!("rb-act-{i}"), act, t)
                                    .on_press(move |s: &mut ForgeAppState| {
                                        if let Some(p) = &mut s.rebase_plan {
                                            if let Some(e) = p.entries.get(i) {
                                                let next = match e.action {
                                                    forge_core::git::RebaseAction::Pick => forge_core::git::RebaseAction::Squash,
                                                    forge_core::git::RebaseAction::Squash => forge_core::git::RebaseAction::Fixup,
                                                    forge_core::git::RebaseAction::Fixup => forge_core::git::RebaseAction::Drop,
                                                    _ => forge_core::git::RebaseAction::Pick,
                                                };
                                                p.set_action(i, next);
                                            }
                                        }
                                    }),
                            )
                            .child(
                                secondary_btn(format!("rb-up-{i}"), "↑", t)
                                    .on_press(move |s: &mut ForgeAppState| {
                                        if let Some(p) = &mut s.rebase_plan {
                                            p.move_up(i);
                                        }
                                    }),
                            )
                            .child(
                                secondary_btn(format!("rb-dn-{i}"), "↓", t)
                                    .on_press(move |s: &mut ForgeAppState| {
                                        if let Some(p) = &mut s.rebase_plan {
                                            p.move_down(i);
                                        }
                                    }),
                            ),
                    ),
            );
        }
    } else {
        list = list.child(text(s.i18n.t(s.locale, "interactiveRebase.noCommits")).font(type_::BODY).color(c(t.text_muted)));
    }

    modal_frame(
        "interactive-rebase",
        s.i18n.t(s.locale, "interactiveRebase.title"),
        None,
        700.0,
        540.0,
        list,
        s.modal_error.as_deref(),
        Some(s.i18n.t(s.locale, "interactiveRebase.startBtn")),
        Some(Box::new(|s: &mut ForgeAppState| {
            if let Some(plan) = &s.rebase_plan {
                let steps: Vec<forge_core::git::RebaseStep> = plan
                    .entries
                    .iter()
                    .map(|e| forge_core::git::RebaseStep {
                        sha: e.sha.clone(),
                        action: e.action.as_str().to_string(),
                        message: None,
                    })
                    .collect();
                match forge_core::git::interactive_rebase(&s.repo_path, &plan.onto_ref, steps) {
                    Ok(_) => {
                        s.active_modal = None;
                        s.refresh_repo();
                        let msg = s.i18n.t(s.locale, "interactiveRebase.success").to_string();
                        s.set_status(msg, false);
                    }
                    Err(e) => s.modal_error = Some(e),
                }
            }
        })),
        Some(s.i18n.t(s.locale, "common.cancel")),
        t,
    )
}

pub fn settings_modal(s: &ForgeAppState, t: ForgeTokens) -> El {
    let nav = col()
        .w(176.0)
        .gap(4.0)
        .pr(12.0)
        .border_sides([0.0, t.panel_border_width, 0.0, 0.0], c(t.border_muted))
        .child(
            control_btn("settings-tab-git", s.i18n.t(s.locale, "settings.tabGit"), s.settings_tab == SettingsTab::Git, t)
                .w_full()
                .on_press(|s: &mut ForgeAppState| s.settings_tab = SettingsTab::Git),
        )
        .child(
            control_btn("settings-tab-appearance", s.i18n.t(s.locale, "settings.tabAppearance"), s.settings_tab == SettingsTab::Appearance, t)
                .w_full()
                .on_press(|s: &mut ForgeAppState| s.settings_tab = SettingsTab::Appearance),
        )
        .child(
            control_btn("settings-tab-safety", s.i18n.t(s.locale, "settings.tabSafety"), s.settings_tab == SettingsTab::Safety, t)
                .w_full()
                .on_press(|s: &mut ForgeAppState| s.settings_tab = SettingsTab::Safety),
        )
        .child(
            control_btn("settings-tab-updates", s.i18n.t(s.locale, "settings.tabUpdates"), s.settings_tab == SettingsTab::Updates, t)
                .w_full()
                .on_press(|s: &mut ForgeAppState| s.settings_tab = SettingsTab::Updates),
        )
        .child(
            control_btn("settings-tab-ai", s.i18n.t(s.locale, "settings.tabAi"), s.settings_tab == SettingsTab::Ai, t)
                .w_full()
                .on_press(|s: &mut ForgeAppState| s.settings_tab = SettingsTab::Ai),
        );

    let mut panel = col().grow(1.0).gap(10.0).min_h(0.0).scroll(ScrollSpec::default());
    match s.settings_tab {
        SettingsTab::Git => {
            panel = panel
                .child(
                    row()
                        .w_full()
                        .justify_between()
                        .items_center()
                        .child(text(s.i18n.t(s.locale, "settings.localRepoSection")).font(type_::TITLE).color(c(t.text)))
                        .child(if s.active_account.is_some() {
                            secondary_btn("settings-sync-author", "Sync from GitHub Account", t)
                                .on_press(|s: &mut ForgeAppState| {
                                    if let Some(acc) = &s.active_account {
                                        let name = acc.name.clone().unwrap_or_else(|| acc.login.clone());
                                        let email = acc.email.clone().unwrap_or_else(|| format!("{}@users.noreply.github.com", acc.login));
                                        set_text_edit(&mut s.settings_name_edit, &name);
                                        set_text_edit(&mut s.settings_email_edit, &email);
                                    }
                                })
                        } else {
                            el().size(1.0, 1.0)
                        }),
                )
                .child(text(s.i18n.t(s.locale, "settings.repoNameLabel")).font(type_::LABEL).color(c(t.text_muted)))
                .child(input_box(
                    text_input(&s.settings_name_edit, rune::TextStyle::new(13.0, 400.0))
                        .key("settings-repo-name")
                        .single_line()
                        .on_edit(|s: &mut ForgeAppState| &mut s.settings_name_edit),
                    false,
                    t,
                ))
                .child(text(s.i18n.t(s.locale, "settings.repoEmailLabel")).font(type_::LABEL).color(c(t.text_muted)))
                .child(input_box(
                    text_input(&s.settings_email_edit, rune::TextStyle::new(13.0, 400.0))
                        .key("settings-repo-email")
                        .single_line()
                        .on_edit(|s: &mut ForgeAppState| &mut s.settings_email_edit),
                    false,
                    t,
                ))
                .child(
                    el().w_full().pt(6.0).border_sides([1.0, 0.0, 0.0, 0.0], c(t.border_muted)).child(
                        text(s.i18n.t(s.locale, "settings.globalSection")).font(type_::TITLE).color(c(t.text)),
                    ),
                )
                .child(text(s.i18n.t(s.locale, "settings.globalNameLabel")).font(type_::LABEL).color(c(t.text_muted)))
                .child(input_box(
                    text_input(&s.settings_global_name_edit, rune::TextStyle::new(13.0, 400.0))
                        .key("settings-global-name")
                        .single_line()
                        .on_edit(|s: &mut ForgeAppState| &mut s.settings_global_name_edit),
                    false,
                    t,
                ))
                .child(text(s.i18n.t(s.locale, "settings.globalEmailLabel")).font(type_::LABEL).color(c(t.text_muted)))
                .child(input_box(
                    text_input(&s.settings_global_email_edit, rune::TextStyle::new(13.0, 400.0))
                        .key("settings-global-email")
                        .single_line()
                        .on_edit(|s: &mut ForgeAppState| &mut s.settings_global_email_edit),
                    false,
                    t,
                ));
        }
        SettingsTab::Appearance => {
            let mut skin_grid = row().w_full().flex_wrap().gap(8.0);
            for sk in Skin::ALL {
                let active = s.skin == sk;
                let preview = ForgeTokens::for_theme(sk, s.theme_mode);
                let mut card = col()
                    .key(format!("skin-opt-{}", sk.label()))
                    .w(118.0)
                    .padding(8.0)
                    .gap(6.0)
                    .radius(preview.radius_sm)
                    .fill(c(preview.bg_panel))
                    .border(
                        if active { 2.0 } else { preview.control_border_width },
                        if active { c(t.accent) } else { c(preview.border) },
                    )
                    .cursor(Cursor::Pointer)
                    .on_press(move |s: &mut ForgeAppState| {
                        s.skin = sk;
                        s.persist_prefs();
                    })
                    .child(
                        row()
                            .w_full()
                            .gap(4.0)
                            .items_center()
                            .child(el().w(18.0).h(12.0).radius(preview.radius_sm).fill(c(preview.bg_sidebar)).border(1.0, c(preview.border)))
                            .child(el().w(18.0).h(12.0).radius(preview.radius_sm).fill(c(preview.accent)))
                            .child(el().w(18.0).h(12.0).radius(preview.radius_sm).fill(c(preview.bg_selected))),
                    )
                    .child(text(sk.label()).font(type_::LABEL).color(c(preview.text)));
                if preview.hard_shadow {
                    card = with_shadow(card, preview, preview.shadow_sm_offset);
                }
                skin_grid = skin_grid.child(card);
            }

            let mode_label = match s.theme_mode {
                ThemeMode::Dark => s.i18n.t(s.locale, "settings.themeDark"),
                ThemeMode::Light => s.i18n.t(s.locale, "settings.themeLight"),
            };

            panel = panel
                .child(text(s.i18n.t(s.locale, "settings.languageLabel")).font(type_::LABEL).color(c(t.text)))
                .child(
                    row()
                        .gap(6.0)
                        .child(
                            control_btn("settings-lang-en-btn", "English", matches!(s.locale, Locale::En), t)
                                .on_press(|s: &mut ForgeAppState| {
                                    s.locale = Locale::En;
                                    s.persist_prefs();
                                }),
                        )
                        .child(
                            control_btn("settings-lang-id-btn", "Bahasa Indonesia", matches!(s.locale, Locale::Id), t)
                                .on_press(|s: &mut ForgeAppState| {
                                    s.locale = Locale::Id;
                                    s.persist_prefs();
                                }),
                        ),
                )
                .child(text(s.i18n.t(s.locale, "desktop.skinLabel")).font(type_::LABEL).color(c(t.text)))
                .child(skin_grid)
                .child(
                    row()
                        .w_full()
                        .justify_between()
                        .items_center()
                        .pt(6.0)
                        .child(text(s.i18n.t(s.locale, "desktop.themeMode")).font(type_::BODY).color(c(t.text)))
                        .child(
                            row()
                                .gap(6.0)
                                .child(
                                    secondary_btn("settings-skin-btn", s.skin.label(), t)
                                        .on_press(|s: &mut ForgeAppState| {
                                            s.skin = s.skin.next();
                                            s.persist_prefs();
                                        }),
                                )
                                .child(
                                    secondary_btn("settings-theme-mode-btn", mode_label, t)
                                        .on_press(|s: &mut ForgeAppState| {
                                            s.theme_mode = s.theme_mode.toggle();
                                            s.persist_prefs();
                                        }),
                                ),
                        ),
                );
        }
        SettingsTab::Safety => {
            panel = panel
                .child(text(s.i18n.t(s.locale, "settings.safetySection")).font(type_::TITLE).color(c(t.text)))
                .child(checkbox_row(
                    "safety-confirm-discard",
                    s.i18n.t(s.locale, "settings.confirmDiscardLabel"),
                    s.prefs.confirm_discard,
                    t,
                    |s| {
                        s.prefs.confirm_discard = !s.prefs.confirm_discard;
                        s.persist_prefs();
                    },
                ))
                .child(checkbox_row(
                    "safety-confirm-force",
                    s.i18n.t(s.locale, "settings.confirmForcePushLabel"),
                    s.prefs.confirm_force_push,
                    t,
                    |s| {
                        s.prefs.confirm_force_push = !s.prefs.confirm_force_push;
                        s.persist_prefs();
                    },
                ))
                .child(checkbox_row(
                    "safety-desktop-notif",
                    "Enable desktop notifications",
                    s.prefs.desktop_notifications,
                    t,
                    |s| {
                        s.prefs.desktop_notifications = !s.prefs.desktop_notifications;
                        s.persist_prefs();
                    },
                ));
        }
        SettingsTab::Updates => {
            panel = panel
                .child(text(s.i18n.t(s.locale, "settings.updatesSection")).font(type_::TITLE).color(c(t.text)))
                .child(text(format!("{}: v{}", s.i18n.t(s.locale, "settings.currentVersion"), env!("CARGO_PKG_VERSION"))).font(type_::BODY).color(c(t.text)))
                .child(
                    row()
                        .gap(6.0)
                        .child(
                            control_btn("upd-ch-stable", "Stable", s.update_channel == "stable", t)
                                .on_press(|s: &mut ForgeAppState| {
                                    s.update_channel = "stable".into();
                                    s.persist_prefs();
                                }),
                        )
                        .child(
                            control_btn("upd-ch-beta", "Beta", s.update_channel == "beta", t)
                                .on_press(|s: &mut ForgeAppState| {
                                    s.update_channel = "beta".into();
                                    s.persist_prefs();
                                }),
                        ),
                )
                .child(
                    secondary_btn("settings-check-updates", s.i18n.t(s.locale, "settings.checkUpdatesBtn"), t)
                        .on_press(|s: &mut ForgeAppState| {
                            let ch = match s.update_channel.as_str() {
                                "beta" => forge_core::updater::UpdateChannel::Beta,
                                _ => forge_core::updater::UpdateChannel::Stable,
                            };
                            match forge_core::updater::check_app_update(ch, forge_core::updater::TargetPackageMode::Auto, None) {
                                Ok(info) => {
                                    let msg = if info.has_update {
                                        format!("Update available: v{}", info.latest_version)
                                    } else {
                                        "You are on the latest version".into()
                                    };
                                    s.update_info = Some(info);
                                    s.set_status(msg, false);
                                }
                                Err(e) => s.modal_error = Some(e),
                            }
                        }),
                );
        }
        SettingsTab::Ai => {
            panel = panel
                .child(text(s.i18n.t(s.locale, "ai.settingsSection")).font(type_::TITLE).color(c(t.text)))
                .child(
                    row()
                        .gap(6.0)
                        .child(
                            control_btn("ai-prov-openai", "OpenAI-Compatible", s.ai_provider_kind == AiProviderKind::OpenaiCompatible, t)
                                .on_press(|s: &mut ForgeAppState| s.ai_provider_kind = AiProviderKind::OpenaiCompatible),
                        )
                        .child(
                            control_btn("ai-prov-anthropic", "Anthropic", s.ai_provider_kind == AiProviderKind::Anthropic, t)
                                .on_press(|s: &mut ForgeAppState| s.ai_provider_kind = AiProviderKind::Anthropic),
                        ),
                )
                .child(text(s.i18n.t(s.locale, "ai.endpointLabel")).font(type_::LABEL).color(c(t.text_muted)))
                .child(input_box(
                    text_input(&s.ai_endpoint_edit, rune::TextStyle::new(12.0, 400.0))
                        .key("ai-endpoint-input")
                        .single_line()
                        .placeholder(s.i18n.t(s.locale, "ai.endpointPlaceholder"), c(t.text_muted))
                        .on_edit(|s: &mut ForgeAppState| &mut s.ai_endpoint_edit),
                    false,
                    t,
                ))
                .child(text(s.i18n.t(s.locale, "ai.modelLabel")).font(type_::LABEL).color(c(t.text_muted)))
                .child(input_box(
                    text_input(&s.ai_model_edit, rune::TextStyle::new(12.0, 400.0))
                        .key("ai-model-input")
                        .single_line()
                        .placeholder(s.i18n.t(s.locale, "ai.modelPlaceholder"), c(t.text_muted))
                        .on_edit(|s: &mut ForgeAppState| &mut s.ai_model_edit),
                    false,
                    t,
                ))
                .child(text(s.i18n.t(s.locale, "ai.apiKeyLabel")).font(type_::LABEL).color(c(t.text_muted)))
                .child(input_box(
                    text_input(&s.ai_apikey_edit, rune::TextStyle::new(12.0, 400.0))
                        .key("ai-apikey-input")
                        .single_line()
                        .placeholder(s.i18n.t(s.locale, "ai.apiKeyKeepExisting"), c(t.text_muted))
                        .on_edit(|s: &mut ForgeAppState| &mut s.ai_apikey_edit),
                    false,
                    t,
                ));
        }
    }

    let body = row().w_full().h(380.0).gap(14.0).child(nav).child(panel);
    modal_frame(
        "settings",
        s.i18n.t(s.locale, "wsModal.titleSettings"),
        None,
        740.0,
        580.0,
        body,
        s.modal_error.as_deref(),
        Some(s.i18n.t(s.locale, "settings.saveAllBtn")),
        Some(Box::new(|s: &mut ForgeAppState| {
            match s.settings_tab {
                SettingsTab::Git => {
                    let name = s.settings_name_edit.text.trim().to_string();
                    let email = s.settings_email_edit.text.trim().to_string();
                    if let Err(e) = forge_core::git::set_repo_config(&s.repo_path, &name, &email) {
                        s.modal_error = Some(e);
                        return;
                    }
                    let gname = s.settings_global_name_edit.text.trim().to_string();
                    let gemail = s.settings_global_email_edit.text.trim().to_string();
                    if !gname.is_empty() || !gemail.is_empty() {
                        if let Err(e) = forge_core::git::set_global_config(&gname, &gemail) {
                            s.modal_error = Some(e);
                            return;
                        }
                    }
                }
                SettingsTab::Ai => {
                    if let Err(e) = s.save_ai_settings() {
                        s.modal_error = Some(e);
                        return;
                    }
                }
                _ => {}
            }
            s.persist_prefs();
            s.active_modal = None;
            let msg = s.i18n.t(s.locale, "app.status.settingsSaved").to_string();
            s.set_status(msg, false);
        })),
        Some(s.i18n.t(s.locale, "common.close")),
        t,
    )
}
