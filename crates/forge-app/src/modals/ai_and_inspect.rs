use crate::components::icons::{icon, Icon};
use crate::components::modal::modal_frame;
use crate::components::{
    badge_pill, checkbox_row, control_btn, control_btn_icon, forge_multiline_input,
    forge_text_input, icon_btn, input_box, multiline_input_box, primary_btn, secondary_btn,
    with_shadow,
};
use crate::state::{c, ForgeAppState, InspectTab, SettingsTab};
use crate::utils::set_text_edit;
use forge_core::ai::AiProviderKind;
use forge_i18n::Locale;
use forge_theme::{ForgeTokens, Skin, ThemeMode};
use rune::tok::type_;
use rune::{col, el, row, text, Cursor, El, Key, KeyEvent, ScrollSpec};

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
                .child(text("Generating AI response...").font(type_::BODY).color(c(t.text_accent))),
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
        Some(if s.ai_loading { "Sending..." } else { s.i18n.t(s.locale, "ai.sendBtn") }),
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
                for (i, bl) in s.blame_lines.iter().take(1000).enumerate() {
                    content = content.child(
                        row()
                            .key(format!("blame-ln-{i}"))
                            .w_full()
                            .min_w(0.0)
                            .px(6.0)
                            .py(2.0)
                            .gap(8.0)
                            .fill(if i % 2 == 0 { c(t.surface) } else { c(t.bg_panel) })
                            .child(text(format!("{:>4}", bl.line_no)).font(type_::LABEL).color(c(t.text_muted)).shrink_by(0.0))
                            .child(text(bl.short_sha.clone()).font(type_::LABEL).color(c(t.text_accent)).shrink_by(0.0))
                            .child(text(bl.author.clone()).font(type_::LABEL).color(c(t.text_secondary)).max_w(120.0).truncate())
                            .child(text(bl.content.clone()).font(type_::LABEL).color(c(t.text)).min_w(0.0).grow(1.0).truncate()),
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
                            .child(text(cm.short_sha.clone()).font(type_::LABEL).color(c(t.text_accent)).shrink_by(0.0))
                            .child(text(cm.summary.clone()).font(type_::BODY).color(c(t.text)).min_w(0.0).grow(1.0).truncate())
                            .child(text(cm.author.clone()).font(type_::LABEL).color(c(t.text_muted)).max_w(130.0).truncate()),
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
                .child(if let Some(web_url) = s.hosting_web_url.clone() {
                    let create_url = match s.provider.as_str() {
                        "gitlab" => format!("{web_url}/-/merge_requests/new"),
                        "bitbucket" => format!("{web_url}/pull-requests/new"),
                        "azure" => format!("{web_url}/pullrequestcreate"),
                        _ => format!("{web_url}/compare"),
                    };
                    secondary_btn("pr-create-web-btn", s.i18n.t(s.locale, "hgModal.createPrBtn"), t)
                        .on_press(move |_: &mut ForgeAppState| {
                            let _ = crate::platform::open_external(&create_url);
                        })
                } else {
                    el().size(1.0, 1.0)
                })
                .child(if s.active_account.is_none() {
                    secondary_btn("pr-auth-btn", s.i18n.t(s.locale, "hgModal.signInGithub"), t)
                        .on_press(|s: &mut ForgeAppState| s.open_accounts_modal())
                } else {
                    el().size(1.0, 1.0)
                }),
        );

    let mut content = col().w_full().min_w(0.0).h(350.0).gap(6.0).scroll(ScrollSpec::default());
    if s.pr_loading {
        content = content.child(
            el().w_full().padding(24.0).center().child(
                text(s.i18n.t(s.locale, "hgModal.loadingGithub"))
                    .font(type_::BODY)
                    .color(c(t.text_muted)),
            ),
        );
    } else if s.pr_tab == 0 {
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
                let pr_head_co = pr.head_branch.clone();
                let selected = s.selected_pr_number == Some(pr_num);
                content = content.child(
                    row()
                        .key(format!("pr-item-{i}"))
                        .w_full()
                        .min_w(0.0)
                        .flex_wrap()
                        .padding(10.0)
                        .justify_between()
                        .items_center()
                        .radius(t.radius_sm)
                        .fill(if selected { c(t.bg_selected) } else { c(t.surface_elevated) })
                        .hover_fill(c(t.bg_hover))
                        .border(1.0, if selected { c(t.accent) } else { c(t.border_muted) })
                        .cursor(Cursor::Pointer)
                        .on_press(move |s: &mut ForgeAppState| s.select_pr(pr_num))
                        .child(
                            col()
                                .min_w(0.0)
                                .shrink()
                                .clip_soft(0.0)
                                .gap(3.0)
                                .grow(1.0)
                                .child(text(format!("#{} {}", pr.number, pr.title)).font(type_::BODY).color(c(t.text)).min_w(0.0).shrink().truncate())
                                .child(
                                    row()
                                        .min_w(0.0)
                                        .shrink()
                                        .gap(6.0)
                                        .items_center()
                                        .child(text(format!("@{} · {} → {}", pr.author, pr.head_branch, pr.base_branch)).font(type_::LABEL).color(c(t.text_muted)).min_w(0.0).shrink().truncate()),
                                ),
                        )
                        .child(
                            row()
                                .gap(6.0)
                                .items_center()
                                .child(badge_pill(pr_head, t.accent_soft, t.text_accent, t.accent, t))
                                .child(
                                    secondary_btn(format!("pr-checkout-{i}"), s.i18n.t(s.locale, "hgModal.checkout"), t)
                                        .on_press(move |s: &mut ForgeAppState| {
                                            let prov = match s.provider.as_str() {
                                                "gitlab" => forge_core::git::providers::HostingProvider::Gitlab,
                                                "bitbucket" => forge_core::git::providers::HostingProvider::Bitbucket,
                                                "azure" => forge_core::git::providers::HostingProvider::AzureDevops,
                                                _ => forge_core::git::providers::HostingProvider::Github,
                                            };
                                            let creds = s
                                                .active_account
                                                .as_ref()
                                                .and_then(|a| {
                                                    s.account_manager
                                                        .get_token(&a.id)
                                                        .ok()
                                                        .flatten()
                                                        .map(|tok| (a.login.clone(), tok))
                                                });
                                            match forge_core::git::providers::checkout_provider_pull_request(
                                                &s.repo_path,
                                                prov,
                                                pr_num,
                                                &pr_head_co,
                                                creds,
                                            ) {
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

            if let Some(sel_pr) = s.selected_pr_number {
                let mut comments_box = col()
                    .w_full()
                    .padding(10.0)
                    .gap(6.0)
                    .radius(t.radius_sm)
                    .fill(c(t.bg_sidebar))
                    .border(1.0, c(t.border))
                    .child(
                        row()
                            .w_full()
                            .justify_between()
                            .items_center()
                            .child(text(format!("PR #{sel_pr} Review Comments ({})", s.pr_comments.len())).font(type_::LABEL).color(c(t.text_accent)))
                            .child(
                                secondary_btn("pr-detail-close", "Hide", t).on_press(|s: &mut ForgeAppState| {
                                    s.selected_pr_number = None;
                                    s.pr_comments.clear();
                                }),
                            ),
                    );
                for (ci, cmt) in s.pr_comments.iter().enumerate() {
                    comments_box = comments_box.child(
                        col()
                            .key(format!("pr-cmt-{ci}"))
                            .w_full()
                            .padding(6.0)
                            .gap(2.0)
                            .radius(t.radius_sm)
                            .fill(c(t.surface))
                            .border(1.0, c(t.border_muted))
                            .child(text(format!("@{} · {}", cmt.user, cmt.path)).font(type_::LABEL).color(c(t.text_muted)))
                            .child(text(cmt.body.clone()).font(type_::BODY).color(c(t.text))),
                    );
                }
                comments_box = comments_box.child(
                    row()
                        .w_full()
                        .gap(6.0)
                        .items_end()
                        .child(
                            multiline_input_box(
                                forge_multiline_input(
                                    &s.pr_comment_edit,
                                    "pr-comment-input",
                                    "Reply to PR review...",
                                    12.0,
                                    44.0,
                                    t,
                                )
                                .on_edit(|s: &mut ForgeAppState| &mut s.pr_comment_edit),
                                48.0,
                                120.0,
                                false,
                                t,
                            )
                            .on_key_preview(move |s: &mut ForgeAppState, e: &KeyEvent, _tx| {
                                if (e.mods.ctrl || e.mods.cmd) && e.key == Key::Enter {
                                    s.post_pr_comment(sel_pr);
                                    return true;
                                }
                                false
                            })
                            .grow(1.0),
                        )
                        .child(
                            secondary_btn("pr-comment-send", s.i18n.t(s.locale, "ai.sendBtn"), t)
                                .on_press(move |s: &mut ForgeAppState| s.post_pr_comment(sel_pr)),
                        ),
                );
                content = content.child(comments_box);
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
                            .min_w(0.0)
                            .shrink()
                            .clip_soft(0.0)
                            .gap(2.0)
                            .grow(1.0)
                            .child(text(format!("#{} {}", iss.number, iss.title)).font(type_::BODY).color(c(t.text)).min_w(0.0).shrink().truncate())
                            .child(
                                text(if iss.comments_count == 1 {
                                    s.i18n.t_with(
                                        s.locale,
                                        "hgModal.issueMetaOne",
                                        &[("author", &iss.author), ("count", "1")],
                                    )
                                } else {
                                    s.i18n.t_with(
                                        s.locale,
                                        "hgModal.issueMetaMany",
                                        &[
                                            ("author", &iss.author),
                                            ("count", &iss.comments_count.to_string()),
                                        ],
                                    )
                                })
                                .font(type_::LABEL)
                                .color(c(t.text_muted)),
                            ),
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

    let body = col().w_full().min_w(0.0).gap(10.0).child(tabs).child(content);
    let pr_title = s.i18n.t_with(s.locale, "hgModal.titlePr", &[("repo", &s.repo_name)]);
    modal_frame(
        "pull-requests",
        pr_title,
        None,
        740.0,
        580.0,
        body,
        s.pr_error.as_deref().or(s.modal_error.as_deref()),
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
            forge_text_input(
                &s.modal_input_1_edit,
                "tag-name-input",
                s.i18n.t(s.locale, "hgModal.tagNamePlaceholder"),
                13.0,
                t,
            )
            .autofocus()
            .on_edit(|s: &mut ForgeAppState| &mut s.modal_input_1_edit),
            false,
            t,
        ))
        .child(text(s.i18n.t(s.locale, "hgModal.targetCommit")).font(type_::LABEL).color(c(t.text_muted)))
        .child(input_box(
            forge_text_input(&s.modal_input_2_edit, "tag-target-input", "HEAD", 13.0, t)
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
        .child(
            row()
                .gap(6.0)
                .items_center()
                .child(text(s.i18n.t(s.locale, "hgModal.currentTagLabel")).font(type_::LABEL).color(c(t.text_muted)))
                .child(badge_pill(old_tag.clone(), t.bg_subtle, t.text_accent, t.border_muted, t)),
        )
        .child(text(s.i18n.t(s.locale, "hgModal.newTagNameLabel")).font(type_::LABEL).color(c(t.text)))
        .child(input_box(
            forge_text_input(
                &s.modal_input_1_edit,
                "rename-tag-input",
                s.i18n.t(s.locale, "hgModal.newTagNamePlaceholder"),
                13.0,
                t,
            )
            .autofocus()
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
        Some(s.i18n.t(s.locale, "hgModal.renameTagBtn")),
        Some(Box::new(move |s: &mut ForgeAppState| {
            let new_name = s.modal_input_1_edit.text.trim().to_string();
            if new_name.is_empty() {
                s.modal_error = Some("Tag name is required".into());
                return;
            }
            match forge_core::git::rename_tag(&s.repo_path, &old_tag, &new_name) {
                Ok(_) => {
                    s.active_modal = None;
                    s.refresh_repo();
                    let msg = s.i18n.t_with(
                        s.locale,
                        "hgModal.tagRenamedStatus",
                        &[("old", &old_tag), ("new", &new_name)],
                    );
                    s.set_status(msg, false);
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
            forge_text_input(&s.modal_input_1_edit, "squash-summary-input", "", 13.0, t)
                .autofocus()
                .on_edit(|s: &mut ForgeAppState| &mut s.modal_input_1_edit),
            false,
            t,
        ))
        .child(text(s.i18n.t(s.locale, "changes.descLabel")).font(type_::LABEL).color(c(t.text)))
        .child(
            multiline_input_box(
                forge_multiline_input(&s.modal_input_2_edit, "squash-desc-input", "", 12.0, 84.0, t)
                    .on_edit(|s: &mut ForgeAppState| &mut s.modal_input_2_edit),
                84.0,
                180.0,
                false,
                t,
            ),
        );

    let body = body.on_key_preview(|s: &mut ForgeAppState, e: &KeyEvent, _tx| {
        if (e.mods.ctrl || e.mods.cmd) && e.key == Key::Enter {
            let sum = s.modal_input_1_edit.text.trim().to_string();
            let desc = s.modal_input_2_edit.text.trim().to_string();
            let desc_opt = if desc.is_empty() { None } else { Some(desc.as_str()) };
            match forge_core::git::squash_commits(&s.repo_path, s.squash_count, &sum, desc_opt) {
                Ok(m) => {
                    s.active_modal = None;
                    s.refresh_repo();
                    s.set_status(m, false);
                }
                Err(err) => s.modal_error = Some(err),
            }
            return true;
        }
        false
    });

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
            forge_text_input(&s.modal_input_1_edit, "reword-summary-input", "", 13.0, t)
                .autofocus()
                .on_edit(|s: &mut ForgeAppState| &mut s.modal_input_1_edit),
            false,
            t,
        ))
        .child(text(s.i18n.t(s.locale, "changes.descLabel")).font(type_::LABEL).color(c(t.text)))
        .child(
            multiline_input_box(
                forge_multiline_input(&s.modal_input_2_edit, "reword-desc-input", "", 12.0, 96.0, t)
                    .on_edit(|s: &mut ForgeAppState| &mut s.modal_input_2_edit),
                96.0,
                200.0,
                false,
                t,
            ),
        );

    let sha_key = sha.clone();
    let body = body.on_key_preview(move |s: &mut ForgeAppState, e: &KeyEvent, _tx| {
        if (e.mods.ctrl || e.mods.cmd) && e.key == Key::Enter {
            let sum = s.modal_input_1_edit.text.trim().to_string();
            let desc = s.modal_input_2_edit.text.trim().to_string();
            let full = if desc.is_empty() { sum } else { format!("{sum}\n\n{desc}") };
            match forge_core::git::reword_commit(&s.repo_path, &sha_key, &full) {
                Ok(m) => {
                    s.active_modal = None;
                    s.refresh_repo();
                    s.set_status(m, false);
                }
                Err(err) => s.modal_error = Some(err),
            }
            return true;
        }
        false
    });

    modal_frame(
        "reword-commit",
        s.i18n.t(s.locale, "rewordModal.title"),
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
                            .min_w(0.0)
                            .grow(1.0)
                            .gap(8.0)
                            .items_center()
                            .child(text(entry.sha.chars().take(7).collect::<String>()).font(type_::LABEL).color(c(t.text_accent)).shrink_by(0.0))
                            .child(text(entry.message.clone()).font(type_::BODY).color(c(t.text)).min_w(0.0).grow(1.0).truncate()),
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
                                                    forge_core::git::RebaseAction::Pick => forge_core::git::RebaseAction::Reword,
                                                    forge_core::git::RebaseAction::Reword => forge_core::git::RebaseAction::Squash,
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
                                icon_btn(format!("rb-up-{i}"), Icon::ChevronUp, "Move up", false, false, t)
                                    .on_press(move |s: &mut ForgeAppState| {
                                        if let Some(p) = &mut s.rebase_plan {
                                            p.move_up(i);
                                        }
                                    }),
                            )
                            .child(
                                icon_btn(format!("rb-dn-{i}"), Icon::ChevronDown, "Move down", false, false, t)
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
    let stack = s.window_size[0] < 720.0;
    let nav = if stack {
        row()
            .w_full()
            .flex_wrap()
            .gap(4.0)
            .pb(8.0)
            .border_sides([0.0, 0.0, t.panel_border_width, 0.0], c(t.border_muted))
            .child(
                control_btn_icon("settings-tab-git", Icon::Branch, s.i18n.t(s.locale, "wsModal.settings.tabGit"), s.settings_tab == SettingsTab::Git, t)
                    .on_press(|s: &mut ForgeAppState| s.settings_tab = SettingsTab::Git),
            )
            .child(
                control_btn_icon("settings-tab-appearance", Icon::Palette, s.i18n.t(s.locale, "wsModal.settings.tabAppearance"), s.settings_tab == SettingsTab::Appearance, t)
                    .on_press(|s: &mut ForgeAppState| s.settings_tab = SettingsTab::Appearance),
            )
            .child(
                control_btn_icon("settings-tab-safety", Icon::Shield, s.i18n.t(s.locale, "wsModal.settings.tabSafety"), s.settings_tab == SettingsTab::Safety, t)
                    .on_press(|s: &mut ForgeAppState| s.settings_tab = SettingsTab::Safety),
            )
            .child(
                control_btn_icon("settings-tab-updates", Icon::Download, s.i18n.t(s.locale, "wsModal.settings.tabUpdates"), s.settings_tab == SettingsTab::Updates, t)
                    .on_press(|s: &mut ForgeAppState| s.settings_tab = SettingsTab::Updates),
            )
            .child(
                control_btn_icon("settings-tab-ai", Icon::Sparkles, s.i18n.t(s.locale, "wsModal.settings.tabAi"), s.settings_tab == SettingsTab::Ai, t)
                    .on_press(|s: &mut ForgeAppState| s.settings_tab = SettingsTab::Ai),
            )
    } else {
        col()
            .w(182.0)
            .gap(4.0)
            .pr(12.0)
            .border_sides([0.0, t.panel_border_width, 0.0, 0.0], c(t.border_muted))
            .child(
                control_btn_icon("settings-tab-git", Icon::Branch, s.i18n.t(s.locale, "wsModal.settings.tabGit"), s.settings_tab == SettingsTab::Git, t)
                    .w_full()
                    .on_press(|s: &mut ForgeAppState| s.settings_tab = SettingsTab::Git),
            )
            .child(
                control_btn_icon("settings-tab-appearance", Icon::Palette, s.i18n.t(s.locale, "wsModal.settings.tabAppearance"), s.settings_tab == SettingsTab::Appearance, t)
                    .w_full()
                    .on_press(|s: &mut ForgeAppState| s.settings_tab = SettingsTab::Appearance),
            )
            .child(
                control_btn_icon("settings-tab-safety", Icon::Shield, s.i18n.t(s.locale, "wsModal.settings.tabSafety"), s.settings_tab == SettingsTab::Safety, t)
                    .w_full()
                    .on_press(|s: &mut ForgeAppState| s.settings_tab = SettingsTab::Safety),
            )
            .child(
                control_btn_icon("settings-tab-updates", Icon::Download, s.i18n.t(s.locale, "wsModal.settings.tabUpdates"), s.settings_tab == SettingsTab::Updates, t)
                    .w_full()
                    .on_press(|s: &mut ForgeAppState| s.settings_tab = SettingsTab::Updates),
            )
            .child(
                control_btn_icon("settings-tab-ai", Icon::Sparkles, s.i18n.t(s.locale, "wsModal.settings.tabAi"), s.settings_tab == SettingsTab::Ai, t)
                    .w_full()
                    .on_press(|s: &mut ForgeAppState| s.settings_tab = SettingsTab::Ai),
            )
    };

    let mut panel = col().min_w(0.0).grow(1.0).gap(10.0).min_h(0.0).scroll(ScrollSpec::default());
    match s.settings_tab {
        SettingsTab::Git => {
            panel = panel
                .child(text(s.i18n.t(s.locale, "wsModal.settings.tabGitDesc")).font(type_::LABEL).color(c(t.text_muted)))
                .child(
                    row()
                        .w_full()
                        .flex_wrap()
                        .justify_between()
                        .items_center()
                        .gap(6.0)
                        .child(
                            col()
                                .gap(2.0)
                                .child(text(s.i18n.t(s.locale, "wsModal.settings.localRepoSection")).font(type_::TITLE).color(c(t.text)))
                                .child(text(s.i18n.t(s.locale, "wsModal.settings.localRepoHint")).font(type_::LABEL).color(c(t.text_muted))),
                        )
                        .child(if s.active_account.is_some() {
                            secondary_btn("settings-sync-author", s.i18n.t(s.locale, "wsModal.auth.applyToRepoBtn"), t)
                                .on_press(|s: &mut ForgeAppState| {
                                    if let Some(acc) = &s.active_account {
                                        let name = acc.name.clone().unwrap_or_else(|| acc.login.clone());
                                        let email = acc.email.clone().unwrap_or_else(|| format!("{}@users.noreply.{}", acc.login, acc.host));
                                        set_text_edit(&mut s.settings_name_edit, &name);
                                        set_text_edit(&mut s.settings_email_edit, &email);
                                    }
                                })
                        } else {
                            el().size(1.0, 1.0)
                        }),
                )
                .child(text(s.i18n.t(s.locale, "wsModal.settings.repoNameLabel")).font(type_::LABEL).color(c(t.text_muted)))
                .child(input_box(
                    forge_text_input(
                        &s.settings_name_edit,
                        "settings-repo-name",
                        s.i18n.t(s.locale, "wsModal.settings.repoNamePlaceholder"),
                        13.0,
                        t,
                    )
                    .on_edit(|s: &mut ForgeAppState| &mut s.settings_name_edit),
                    false,
                    t,
                ))
                .child(text(s.i18n.t(s.locale, "wsModal.settings.repoEmailLabel")).font(type_::LABEL).color(c(t.text_muted)))
                .child(input_box(
                    forge_text_input(
                        &s.settings_email_edit,
                        "settings-repo-email",
                        s.i18n.t(s.locale, "wsModal.settings.repoEmailPlaceholder"),
                        13.0,
                        t,
                    )
                    .on_edit(|s: &mut ForgeAppState| &mut s.settings_email_edit),
                    false,
                    t,
                ))
                .child(if s.repo_status.is_some() {
                    let is_sha256 = s.repo_config.object_format.eq_ignore_ascii_case("sha256");
                    row()
                        .w_full()
                        .padding(8.0)
                        .justify_between()
                        .items_center()
                        .radius(t.radius_sm)
                        .fill(c(t.bg_subtle))
                        .border(1.0, c(t.border_muted))
                        .child(
                            text(s.i18n.t(s.locale, "wsModal.init.objectFormatLabel"))
                                .font(type_::LABEL)
                                .color(c(t.text_muted)),
                        )
                        .child(badge_pill(
                            if is_sha256 { "SHA-256" } else { "SHA-1" },
                            if is_sha256 { t.accent_soft } else { t.surface_elevated },
                            if is_sha256 { t.text_accent } else { t.text },
                            if is_sha256 { t.accent } else { t.border },
                            t,
                        ))
                } else {
                    el().size(1.0, 1.0)
                })
                .child(
                    col()
                        .w_full()
                        .pt(8.0)
                        .gap(2.0)
                        .border_sides([1.0, 0.0, 0.0, 0.0], c(t.border_muted))
                        .child(text(s.i18n.t(s.locale, "wsModal.settings.globalGitSection")).font(type_::TITLE).color(c(t.text)))
                        .child(text(s.i18n.t(s.locale, "wsModal.settings.globalGitHint")).font(type_::LABEL).color(c(t.text_muted))),
                )
                .child(text(s.i18n.t(s.locale, "wsModal.settings.globalNameLabel")).font(type_::LABEL).color(c(t.text_muted)))
                .child(input_box(
                    forge_text_input(
                        &s.settings_global_name_edit,
                        "settings-global-name",
                        s.i18n.t(s.locale, "wsModal.settings.globalNamePlaceholder"),
                        13.0,
                        t,
                    )
                    .on_edit(|s: &mut ForgeAppState| &mut s.settings_global_name_edit),
                    false,
                    t,
                ))
                .child(text(s.i18n.t(s.locale, "wsModal.settings.globalEmailLabel")).font(type_::LABEL).color(c(t.text_muted)))
                .child(input_box(
                    forge_text_input(
                        &s.settings_global_email_edit,
                        "settings-global-email",
                        s.i18n.t(s.locale, "wsModal.settings.globalEmailPlaceholder"),
                        13.0,
                        t,
                    )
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
                ThemeMode::Dark => s.i18n.t(s.locale, "wsModal.settings.themeDark"),
                ThemeMode::Light => s.i18n.t(s.locale, "wsModal.settings.themeLight"),
            };

            let ed_cur = s.external_editor_edit.text.trim().to_string();
            let is_system_ed = ed_cur.is_empty() || ed_cur == "system";
            let matched_ed = s
                .available_editors
                .iter()
                .find(|e| e.id.eq_ignore_ascii_case(&ed_cur));
            let is_custom_ed = !is_system_ed && matched_ed.is_none();

            let mut editor_chips = row()
                .w_full()
                .flex_wrap()
                .gap(6.0)
                .child(
                    control_btn(
                        "editor-opt-system",
                        s.i18n.t(s.locale, "wsModal.settings.editorSystemShort"),
                        is_system_ed,
                        t,
                    )
                    .on_press(|s: &mut ForgeAppState| {
                        set_text_edit(&mut s.external_editor_edit, "system");
                        s.prefs.external_editor = "system".into();
                        s.persist_prefs();
                    }),
                );
            for (ei, ed) in s.available_editors.iter().enumerate() {
                let id_s = ed.id.clone();
                let active = ed.id.eq_ignore_ascii_case(&ed_cur);
                let lbl = if ed.is_installed {
                    ed.label.clone()
                } else {
                    format!("{} ({})", ed.label, s.i18n.t(s.locale, "wsModal.settings.editorStatusNotInstalled"))
                };
                editor_chips = editor_chips.child(
                    control_btn(format!("editor-chip-{ei}"), lbl, active, t).on_press(
                        move |s: &mut ForgeAppState| {
                            set_text_edit(&mut s.external_editor_edit, &id_s);
                            s.prefs.external_editor = id_s.clone();
                            s.persist_prefs();
                        },
                    ),
                );
            }
            editor_chips = editor_chips.child(
                control_btn(
                    "editor-opt-custom",
                    s.i18n.t(s.locale, "wsModal.settings.editorCustom"),
                    is_custom_ed,
                    t,
                )
                .on_press(|s: &mut ForgeAppState| {
                    if s.external_editor_edit.text.trim() == "system" {
                        set_text_edit(&mut s.external_editor_edit, "");
                    }
                }),
            );

            let mut ed_status = col()
                .w_full()
                .padding(8.0)
                .gap(4.0)
                .radius(t.radius_sm)
                .fill(c(t.bg_subtle))
                .border(1.0, c(t.border_muted));
            if is_system_ed {
                ed_status = ed_status
                    .child(text(s.i18n.t(s.locale, "wsModal.settings.editorSystemDesc")).font(type_::LABEL).color(c(t.text)))
                    .child(text(s.i18n.t(s.locale, "wsModal.settings.editorSystemNoteFolder")).font(type_::LABEL).color(c(t.text_muted)));
            } else if let Some(ed) = matched_ed {
                let mut badge_row = row().gap(6.0).items_center();
                badge_row = badge_row.child(badge_pill(
                    if ed.is_installed {
                        s.i18n.t(s.locale, "wsModal.settings.editorStatusInstalled")
                    } else {
                        s.i18n.t(s.locale, "wsModal.settings.editorStatusNotInstalled")
                    },
                    if ed.is_installed { t.diff_add_bg } else { t.warn_bg },
                    if ed.is_installed { t.diff_add_text } else { t.warning },
                    t.border_muted,
                    t,
                ));
                badge_row = badge_row.child(badge_pill(
                    if ed.supports_folders {
                        s.i18n.t(s.locale, "wsModal.settings.editorSupportsFolder")
                    } else {
                        s.i18n.t(s.locale, "wsModal.settings.editorFileOnly")
                    },
                    t.bg_panel,
                    t.text_muted,
                    t.border_muted,
                    t,
                ));
                ed_status = ed_status.child(badge_row);
                if let Some(p) = &ed.path {
                    ed_status = ed_status.child(
                        text(s.i18n.t_with(
                            s.locale,
                            "wsModal.settings.editorDetectedPath",
                            &[("path", p)],
                        ))
                        .font(type_::LABEL)
                        .color(c(t.text_muted))
                        .truncate(),
                    );
                } else if !ed.is_installed {
                    ed_status = ed_status.child(
                        text(s.i18n.t(s.locale, "wsModal.settings.editorNotInstalledHint"))
                            .font(type_::LABEL)
                            .color(c(t.warning)),
                    );
                }
            } else {
                ed_status = ed_status
                    .child(text(s.i18n.t(s.locale, "wsModal.settings.editorStatusCustom")).font(type_::LABEL).color(c(t.text_accent)))
                    .child(text(s.i18n.t(s.locale, "wsModal.settings.editorCustomDesc")).font(type_::LABEL).color(c(t.text_muted)));
            }

            panel = panel
                .child(text(s.i18n.t(s.locale, "wsModal.settings.tabAppearanceDesc")).font(type_::LABEL).color(c(t.text_muted)))
                .child(text(s.i18n.t(s.locale, "wsModal.settings.languageLabel")).font(type_::LABEL).color(c(t.text)))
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
                        .flex_wrap()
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
                )
                .child(
                    el().w_full().pt(8.0).border_sides([1.0, 0.0, 0.0, 0.0], c(t.border_muted)).child(
                        text(s.i18n.t(s.locale, "wsModal.settings.externalEditorSection"))
                            .font(type_::TITLE)
                            .color(c(t.text)),
                    ),
                )
                .child(editor_chips)
                .child(ed_status)
                .child(
                    row()
                        .w_full()
                        .gap(6.0)
                        .items_center()
                        .child(
                            input_box(
                                forge_text_input(
                                    &s.external_editor_edit,
                                    "settings-external-editor",
                                    s.i18n.t(s.locale, "wsModal.settings.customEditorPlaceholder"),
                                    12.0,
                                    t,
                                )
                                .on_edit(|s: &mut ForgeAppState| &mut s.external_editor_edit),
                                false,
                                t,
                            )
                            .grow(1.0),
                        )
                        .child(
                            secondary_btn(
                                "settings-editor-rescan",
                                s.i18n.t(s.locale, "common.refresh"),
                                t,
                            )
                            .on_press(|s: &mut ForgeAppState| s.detect_editors_async()),
                        ),
                );
        }
        SettingsTab::Safety => {
            panel = panel
                .child(text(s.i18n.t(s.locale, "wsModal.settings.tabSafetyDesc")).font(type_::LABEL).color(c(t.text_muted)))
                .child(text(s.i18n.t(s.locale, "wsModal.settings.safetySection")).font(type_::TITLE).color(c(t.text)))
                .child(checkbox_row(
                    "safety-confirm-discard",
                    s.i18n.t(s.locale, "wsModal.settings.confirmDiscardLabel"),
                    s.prefs.confirm_discard,
                    t,
                    |s| {
                        s.prefs.confirm_discard = !s.prefs.confirm_discard;
                        s.persist_prefs();
                    },
                ))
                .child(text(s.i18n.t(s.locale, "wsModal.settings.confirmDiscardHint")).font(type_::LABEL).color(c(t.text_muted)))
                .child(checkbox_row(
                    "safety-confirm-force",
                    s.i18n.t(s.locale, "wsModal.settings.confirmForcePushLabel"),
                    s.prefs.confirm_force_push,
                    t,
                    |s| {
                        s.prefs.confirm_force_push = !s.prefs.confirm_force_push;
                        s.persist_prefs();
                    },
                ))
                .child(text(s.i18n.t(s.locale, "wsModal.settings.confirmForcePushHint")).font(type_::LABEL).color(c(t.text_muted)))
                .child(checkbox_row(
                    "safety-desktop-notif",
                    s.i18n.t(s.locale, "wsModal.settings.desktopNotifLabel"),
                    s.prefs.desktop_notifications,
                    t,
                    |s| {
                        s.prefs.desktop_notifications = !s.prefs.desktop_notifications;
                        s.persist_prefs();
                    },
                ))
                .child(text(s.i18n.t(s.locale, "wsModal.settings.desktopNotifHint")).font(type_::LABEL).color(c(t.text_muted)))
                .child(
                    col()
                        .w_full()
                        .pt(8.0)
                        .gap(2.0)
                        .border_sides([1.0, 0.0, 0.0, 0.0], c(t.border_muted))
                        .child(text(s.i18n.t(s.locale, "wsModal.settings.autofetchSection")).font(type_::TITLE).color(c(t.text)))
                        .child(text(s.i18n.t(s.locale, "wsModal.settings.autofetchHint")).font(type_::LABEL).color(c(t.text_muted))),
                )
                .child(
                    row()
                        .w_full()
                        .flex_wrap()
                        .gap(6.0)
                        .items_center()
                        .child(
                            input_box(
                                forge_text_input(
                                    &s.autofetch_edit,
                                    "settings-autofetch-input",
                                    s.i18n.t(s.locale, "wsModal.settings.autofetchPlaceholder"),
                                    12.0,
                                    t,
                                )
                                .on_edit(|s: &mut ForgeAppState| &mut s.autofetch_edit),
                                false,
                                t,
                            )
                            .w(90.0),
                        )
                        .child(text(s.i18n.t(s.locale, "wsModal.settings.autofetchUnitSeconds")).font(type_::LABEL).color(c(t.text_muted)))
                        .child(control_btn("af-0", s.i18n.t(s.locale, "wsModal.settings.autofetchOff"), s.prefs.autofetch_seconds == 0, t).on_press(|s: &mut ForgeAppState| {
                            s.prefs.autofetch_seconds = 0;
                            set_text_edit(&mut s.autofetch_edit, "0");
                            s.persist_prefs();
                        }))
                        .child(control_btn("af-30", s.i18n.t(s.locale, "wsModal.settings.autofetch30s"), s.prefs.autofetch_seconds == 30, t).on_press(|s: &mut ForgeAppState| {
                            s.prefs.autofetch_seconds = 30;
                            set_text_edit(&mut s.autofetch_edit, "30");
                            s.persist_prefs();
                        }))
                        .child(control_btn("af-60", s.i18n.t(s.locale, "wsModal.settings.autofetch60s"), s.prefs.autofetch_seconds == 60, t).on_press(|s: &mut ForgeAppState| {
                            s.prefs.autofetch_seconds = 60;
                            set_text_edit(&mut s.autofetch_edit, "60");
                            s.persist_prefs();
                        }))
                        .child(control_btn("af-300", s.i18n.t(s.locale, "wsModal.settings.autofetch300s"), s.prefs.autofetch_seconds == 300, t).on_press(|s: &mut ForgeAppState| {
                            s.prefs.autofetch_seconds = 300;
                            set_text_edit(&mut s.autofetch_edit, "300");
                            s.persist_prefs();
                        }))
                        .child(control_btn("af-600", s.i18n.t(s.locale, "wsModal.settings.autofetch600s"), s.prefs.autofetch_seconds == 600, t).on_press(|s: &mut ForgeAppState| {
                            s.prefs.autofetch_seconds = 600;
                            set_text_edit(&mut s.autofetch_edit, "600");
                            s.persist_prefs();
                        })),
                );
        }
        SettingsTab::Updates => {
            use forge_core::updater::TargetPackageMode;
            let runtime_badge = s.runtime_info.as_ref().map(|rt| {
                format!("{} · {} · {}", rt.os, rt.arch, rt.install_mode)
            });
            panel = panel
                .child(text(s.i18n.t(s.locale, "wsModal.settings.tabUpdatesDesc")).font(type_::LABEL).color(c(t.text_muted)))
                .child(text(s.i18n.t(s.locale, "wsModal.settings.updatesSection")).font(type_::TITLE).color(c(t.text)))
                .child(
                    row()
                        .w_full()
                        .flex_wrap()
                        .justify_between()
                        .items_center()
                        .gap(8.0)
                        .child(
                            text(format!(
                                "{}: v{}",
                                s.i18n.t(s.locale, "wsModal.settings.currentVersion"),
                                env!("CARGO_PKG_VERSION")
                            ))
                            .font(type_::BODY)
                            .color(c(t.text)),
                        )
                        .child(if let Some(rb) = runtime_badge {
                            badge_pill(rb, t.bg_subtle, t.text_muted, t.border_muted, t)
                        } else {
                            el().size(1.0, 1.0)
                        }),
                )
                .child(text(s.i18n.t(s.locale, "wsModal.settings.updateChannelLabel")).font(type_::LABEL).color(c(t.text_muted)))
                .child(
                    row()
                        .w_full()
                        .flex_wrap()
                        .gap(6.0)
                        .child(
                            control_btn("upd-ch-auto", s.i18n.t(s.locale, "wsModal.settings.channelAuto"), s.update_channel == "auto", t)
                                .on_press(|s: &mut ForgeAppState| {
                                    s.update_channel = "auto".into();
                                    s.persist_prefs();
                                }),
                        )
                        .child(
                            control_btn("upd-ch-stable", s.i18n.t(s.locale, "wsModal.settings.channelStable"), s.update_channel == "stable", t)
                                .on_press(|s: &mut ForgeAppState| {
                                    s.update_channel = "stable".into();
                                    s.persist_prefs();
                                }),
                        )
                        .child(
                            control_btn("upd-ch-beta", s.i18n.t(s.locale, "wsModal.settings.channelBeta"), s.update_channel == "beta", t)
                                .on_press(|s: &mut ForgeAppState| {
                                    s.update_channel = "beta".into();
                                    s.persist_prefs();
                                }),
                        ),
                )
                .child(text(s.i18n.t(s.locale, "wsModal.settings.targetPackageModeLabel")).font(type_::LABEL).color(c(t.text_muted)))
                .child(
                    row()
                        .w_full()
                        .flex_wrap()
                        .gap(6.0)
                        .child(
                            control_btn(
                                "upd-mode-auto",
                                s.i18n.t(s.locale, "wsModal.settings.targetModeAuto"),
                                s.target_package_mode == TargetPackageMode::Auto,
                                t,
                            )
                            .on_press(|s: &mut ForgeAppState| {
                                s.target_package_mode = TargetPackageMode::Auto;
                                s.persist_prefs();
                            }),
                        )
                        .child(
                            control_btn(
                                "upd-mode-portable",
                                s.i18n.t(s.locale, "wsModal.settings.targetModePortable"),
                                s.target_package_mode == TargetPackageMode::Portable,
                                t,
                            )
                            .on_press(|s: &mut ForgeAppState| {
                                s.target_package_mode = TargetPackageMode::Portable;
                                s.persist_prefs();
                            }),
                        )
                        .child(
                            control_btn(
                                "upd-mode-installer",
                                s.i18n.t(s.locale, "wsModal.settings.targetModeInstaller"),
                                s.target_package_mode == TargetPackageMode::Installer,
                                t,
                            )
                            .on_press(|s: &mut ForgeAppState| {
                                s.target_package_mode = TargetPackageMode::Installer;
                                s.persist_prefs();
                            }),
                        ),
                )
                .child(
                    row()
                        .w_full()
                        .flex_wrap()
                        .gap(8.0)
                        .child(
                            secondary_btn(
                                "settings-check-updates",
                                if s.update_checking {
                                    s.i18n.t(s.locale, "wsModal.settings.checkingUpdatesBtn")
                                } else {
                                    s.i18n.t(s.locale, "wsModal.settings.checkUpdatesBtn")
                                },
                                t,
                            )
                            .on_press(|s: &mut ForgeAppState| s.check_updates_async()),
                        )
                        .child(
                            secondary_btn(
                                "settings-open-releases",
                                s.i18n.t(s.locale, "wsModal.settings.openReleasesBtn"),
                                t,
                            )
                            .on_press(|_: &mut ForgeAppState| {
                                let _ = crate::platform::open_external(
                                    "https://github.com/machfudn/forge-desktop/releases",
                                );
                            }),
                        ),
                );

            if let Some(info) = &s.update_info {
                let tier = if info.is_prerelease { "Beta" } else { "Stable" };
                if info.has_update {
                    let mut upd_card = col()
                        .w_full()
                        .padding(10.0)
                        .gap(6.0)
                        .radius(t.radius_sm)
                        .fill(c(t.accent_soft))
                        .border(1.0, c(t.accent))
                        .child(
                            text(format!(
                                "{}v{} {}",
                                s.i18n.t(s.locale, "wsModal.settings.newVersionAvailablePrefix"),
                                info.latest_version,
                                s.i18n.t_with(
                                    s.locale,
                                    "wsModal.settings.newVersionAvailableSuffix",
                                    &[("tier", tier)],
                                ),
                            ))
                            .font(type_::BODY)
                            .color(c(t.text)),
                        );
                    let mut act_row = row().w_full().flex_wrap().gap(6.0);
                    if info.can_self_update {
                        act_row = act_row.child(
                            primary_btn(
                                "settings-install-update",
                                if s.update_installing {
                                    s.i18n.t(s.locale, "wsModal.settings.installingUpdateBtn")
                                } else {
                                    s.i18n.t(s.locale, "wsModal.settings.installUpdateBtn")
                                },
                                s.update_installing,
                                t,
                            )
                            .on_press(|s: &mut ForgeAppState| s.install_update_async(None)),
                        );
                    }
                    if let Some(notes) = &info.release_notes {
                        if !notes.trim().is_empty() {
                            act_row = act_row.child(
                                secondary_btn(
                                    "settings-toggle-notes",
                                    s.i18n.t_with(
                                        s.locale,
                                        "wsModal.settings.releaseNotesHeader",
                                        &[("tier", tier)],
                                    ),
                                    t,
                                )
                                .on_press(|s: &mut ForgeAppState| {
                                    s.update_show_notes = !s.update_show_notes;
                                }),
                            );
                        }
                    }
                    upd_card = upd_card.child(act_row);
                    if s.update_show_notes {
                        if let Some(notes) = &info.release_notes {
                            upd_card = upd_card.child(
                                el().w_full()
                                    .max_h(120.0)
                                    .padding(8.0)
                                    .radius(t.radius_sm)
                                    .fill(c(t.surface))
                                    .scroll(ScrollSpec::default())
                                    .child(text(notes.clone()).font(type_::LABEL).color(c(t.text_secondary))),
                            );
                        }
                    }
                    panel = panel.child(upd_card);
                } else {
                    panel = panel.child(
                        text(s.i18n.t_with(
                            s.locale,
                            "wsModal.settings.alreadyLatest",
                            &[("version", &info.current_version), ("channel", &info.channel)],
                        ))
                        .font(type_::LABEL)
                        .color(c(t.diff_add_text)),
                    );
                }
            }
            if let Some(res) = &s.update_apply_result {
                panel = panel.child(
                    el().w_full()
                        .padding(8.0)
                        .radius(t.radius_sm)
                        .fill(c(t.diff_add_bg))
                        .border(1.0, c(t.border_muted))
                        .child(text(res.message.clone()).font(type_::LABEL).color(c(t.diff_add_text))),
                );
            }
        }
        SettingsTab::Ai => {
            let key_badge = if let Some(cfg) = &s.ai_config {
                if cfg.has_api_key {
                    Some(if cfg.memory_only {
                        s.i18n.t(s.locale, "ai.keyStoredMemory")
                    } else {
                        s.i18n.t(s.locale, "ai.keyStoredKeyring")
                    })
                } else {
                    None
                }
            } else {
                None
            };
            panel = panel
                .child(text(s.i18n.t(s.locale, "wsModal.settings.tabAiDesc")).font(type_::LABEL).color(c(t.text_muted)))
                .child(text(s.i18n.t(s.locale, "ai.providerKindLabel")).font(type_::LABEL).color(c(t.text)))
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
                    forge_text_input(
                        &s.ai_endpoint_edit,
                        "ai-endpoint-input",
                        s.i18n.t(s.locale, "ai.endpointPlaceholder"),
                        12.0,
                        t,
                    )
                    .on_edit(|s: &mut ForgeAppState| &mut s.ai_endpoint_edit),
                    false,
                    t,
                ))
                .child(text(s.i18n.t(s.locale, "ai.endpointHint")).font(type_::LABEL).color(c(t.text_muted)))
                .child(text(s.i18n.t(s.locale, "ai.modelLabel")).font(type_::LABEL).color(c(t.text_muted)))
                .child(input_box(
                    forge_text_input(
                        &s.ai_model_edit,
                        "ai-model-input",
                        s.i18n.t(s.locale, "ai.modelPlaceholder"),
                        12.0,
                        t,
                    )
                    .on_edit(|s: &mut ForgeAppState| &mut s.ai_model_edit),
                    false,
                    t,
                ))
                .child(
                    row()
                        .w_full()
                        .justify_between()
                        .items_center()
                        .child(text(s.i18n.t(s.locale, "ai.apiKeyLabel")).font(type_::LABEL).color(c(t.text_muted)))
                        .child(if let Some(kb) = key_badge {
                            badge_pill(kb, t.diff_add_bg, t.diff_add_text, t.border_muted, t)
                        } else {
                            el().size(1.0, 1.0)
                        }),
                )
                .child(
                    row()
                        .w_full()
                        .gap(6.0)
                        .items_center()
                        .child(
                            input_box(
                                forge_text_input(
                                    &s.ai_apikey_edit,
                                    "ai-apikey-input",
                                    s.i18n.t(s.locale, "ai.apiKeyKeepExisting"),
                                    12.0,
                                    t,
                                )
                                .on_edit(|s: &mut ForgeAppState| &mut s.ai_apikey_edit),
                                false,
                                t,
                            )
                            .grow(1.0),
                        )
                        .child(
                            secondary_btn(
                                "ai-key-show-btn",
                                if s.ai_show_key {
                                    s.i18n.t(s.locale, "wsModal.auth.hidePat")
                                } else {
                                    s.i18n.t(s.locale, "wsModal.auth.showPat")
                                },
                                t,
                            )
                            .on_press(|s: &mut ForgeAppState| {
                                s.ai_show_key = !s.ai_show_key;
                                s.ai_apikey_edit.set_revealed(s.ai_show_key);
                            }),
                        ),
                )
                .child(text(s.i18n.t(s.locale, "ai.systemPromptLabel")).font(type_::LABEL).color(c(t.text_muted)))
                .child(multiline_input_box(
                    forge_multiline_input(
                        &s.ai_system_prompt_edit,
                        "ai-system-prompt-input",
                        s.i18n.t(s.locale, "ai.systemPromptPlaceholder"),
                        12.0,
                        56.0,
                        t,
                    )
                    .on_edit(|s: &mut ForgeAppState| &mut s.ai_system_prompt_edit),
                    56.0,
                    140.0,
                    false,
                    t,
                ))
                .child(
                    row()
                        .w_full()
                        .flex_wrap()
                        .gap(8.0)
                        .items_center()
                        .child(
                            secondary_btn(
                                "ai-test-conn-btn",
                                if s.ai_testing {
                                    s.i18n.t(s.locale, "ai.testingBtn")
                                } else {
                                    s.i18n.t(s.locale, "ai.testConnectionBtn")
                                },
                                t,
                            )
                            .on_press(|s: &mut ForgeAppState| s.test_ai_connection_async()),
                        )
                        .child(if let Some((ok, msg)) = &s.ai_test_status {
                            text(msg.clone())
                                .font(type_::LABEL)
                                .color(if *ok { c(t.diff_add_text) } else { c(t.deleted) })
                        } else {
                            el().size(1.0, 1.0)
                        }),
                );
        }
    }

    let body = if stack {
        col().w_full().min_w(0.0).h(410.0).gap(10.0).child(nav).child(panel)
    } else {
        row().w_full().min_w(0.0).h(410.0).gap(14.0).child(nav).child(panel)
    };
    modal_frame(
        "settings",
        s.i18n.t(s.locale, "wsModal.titleSettings"),
        None,
        760.0,
        610.0,
        body,
        s.modal_error.as_deref(),
        Some(s.i18n.t(s.locale, "wsModal.settings.saveAllBtn")),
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
                SettingsTab::Safety => {
                    let raw_af = s.autofetch_edit.text.trim();
                    match raw_af.parse::<u64>() {
                        Ok(secs) if secs <= 86400 => s.prefs.autofetch_seconds = secs,
                        _ => {
                            s.modal_error = Some(s.i18n.t(s.locale, "wsModal.settings.autofetchInvalid").into());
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
