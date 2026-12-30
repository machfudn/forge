use crate::components::icons::{icon, Icon};
use crate::components::modal::modal_frame;
use crate::components::{
    badge_pill, control_btn, forge_multiline_input, multiline_input_box, secondary_btn,
};
use crate::state::{c, ForgeAppState, InspectTab};
use forge_theme::ForgeTokens;
use rune::tok::type_;
use rune::{col, el, row, text, Cursor, El, Key, KeyEvent, ScrollSpec};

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
                                                    let num_s = pr_num.to_string();
                                                    let msg = s.i18n.t_with(s.locale, "statusMsg.checkedOutPr", &[("number", &num_s)]);
                                                    s.set_status(msg, false);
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
                                secondary_btn("pr-detail-close", s.i18n.t(s.locale, "uiText.hide"), t).on_press(|s: &mut ForgeAppState| {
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
                                    s.i18n.t(s.locale, "uiText.replyPrPlaceholder"),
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

