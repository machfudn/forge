use crate::components::modal::modal_frame;
use crate::components::{badge_pill, control_btn, secondary_btn};
use crate::state::{
    c, ForgeAppState, HistoryGithubTab, InspectTab, SettingsTab,
};
use crate::utils::set_text_edit;
use forge_core::ai::AiProviderKind;
use forge_i18n::Locale;
use forge_theme::{ForgeTokens, Skin, ThemeMode};
use rune::tok::type_;
use rune::{col, el, row, text, text_input, El, ScrollSpec};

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
            el().w_full()
                .min_h(80.0)
                .padding(8.0)
                .fill(c(t.bg_input))
                .border(t.control_border_width, c(t.border))
                .child(
                    text_input(&s.modal_input_1_edit, rune::TextStyle::new(13.0, 400.0))
                        .key("ai-prompt-input")
                        .return_inserts_newline(true)
                        .placeholder(s.i18n.t(s.locale, "ai.promptPlaceholder"), c(t.text_muted))
                        .on_edit(|s: &mut ForgeAppState| &mut s.modal_input_1_edit),
                ),
        );

    if !s.ai_response.is_empty() {
        body = body.child(
            col()
                .w_full()
                .padding(10.0)
                .gap(6.0)
                .max_h(220.0)
                .scroll(ScrollSpec::default())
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

    let mut content = col().w_full().h(340.0).gap(2.0).scroll(ScrollSpec::default());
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
                            .padding(6.0)
                            .gap(8.0)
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
        560.0,
        body,
        s.modal_error.as_deref(),
        None,
        None,
        Some(s.i18n.t(s.locale, "common.close")),
        t,
    )
}

pub fn history_github_modal(s: &ForgeAppState, t: ForgeTokens) -> El {
    let tabs = row()
        .w_full()
        .flex_wrap()
        .gap(4.0)
        .child(
            control_btn("hg-tab-prs", s.i18n.t_with(s.locale, "hgModal.prsTab", &[("count", &s.pull_requests.len().to_string())]), s.history_github_tab == HistoryGithubTab::PullRequests, t)
                .on_press(|s: &mut ForgeAppState| s.history_github_tab = HistoryGithubTab::PullRequests),
        )
        .child(
            control_btn("hg-tab-issues", s.i18n.t_with(s.locale, "hgModal.issuesTab", &[("count", &s.issues.len().to_string())]), s.history_github_tab == HistoryGithubTab::Issues, t)
                .on_press(|s: &mut ForgeAppState| s.history_github_tab = HistoryGithubTab::Issues),
        )
        .child(
            control_btn("hg-tab-tag", s.i18n.t(s.locale, "hgModal.titleTag"), s.history_github_tab == HistoryGithubTab::CreateTag, t)
                .on_press(|s: &mut ForgeAppState| s.history_github_tab = HistoryGithubTab::CreateTag),
        )
        .child(
            control_btn("hg-tab-rebase", s.i18n.t(s.locale, "interactiveRebase.title"), s.history_github_tab == HistoryGithubTab::InteractiveRebase, t)
                .on_press(|s: &mut ForgeAppState| s.history_github_tab = HistoryGithubTab::InteractiveRebase),
        );

    let mut content = col().w_full().gap(8.0);
    let mut prim_label: Option<&str> = None;
    let mut prim_cb: Option<Box<dyn Fn(&mut ForgeAppState) + 'static>> = None;

    match s.history_github_tab {
        HistoryGithubTab::PullRequests => {
            if s.pull_requests.is_empty() {
                content = content.child(text(s.i18n.t(s.locale, "hgModal.noOpenPrs")).font(type_::BODY).color(c(t.text_muted)));
            } else {
                for (i, pr) in s.pull_requests.iter().enumerate() {
                    content = content.child(
                        row()
                            .key(format!("pr-item-{i}"))
                            .w_full()
                            .padding(8.0)
                            .justify_between()
                            .fill(c(t.surface_elevated))
                            .border(1.0, c(t.border_muted))
                            .child(text(format!("#{} {}", pr.number, pr.title)).font(type_::BODY).color(c(t.text)))
                            .child(badge_pill(pr.head_branch.clone(), t.accent_soft, t.text_accent, t.accent, t)),
                    );
                }
            }
        }
        HistoryGithubTab::Issues => {
            if s.issues.is_empty() {
                content = content.child(text(s.i18n.t(s.locale, "hgModal.noOpenIssues")).font(type_::BODY).color(c(t.text_muted)));
            } else {
                for (i, iss) in s.issues.iter().enumerate() {
                    content = content.child(
                        row()
                            .key(format!("issue-item-{i}"))
                            .w_full()
                            .padding(8.0)
                            .justify_between()
                            .fill(c(t.surface_elevated))
                            .border(1.0, c(t.border_muted))
                            .child(text(format!("#{} {}", iss.number, iss.title)).font(type_::BODY).color(c(t.text))),
                    );
                }
            }
        }
        HistoryGithubTab::CreateTag => {
            content = content
                .child(text(s.i18n.t(s.locale, "hgModal.tagNameLabel")).font(type_::LABEL).color(c(t.text)))
                .child(
                    el().w_full().padding(7.0).fill(c(t.bg_input)).border(t.control_border_width, c(t.border)).child(
                        text_input(&s.modal_input_1_edit, rune::TextStyle::new(13.0, 400.0))
                            .key("tag-name-input")
                            .single_line()
                            .placeholder(s.i18n.t(s.locale, "hgModal.tagNamePlaceholder"), c(t.text_muted))
                            .on_edit(|s: &mut ForgeAppState| &mut s.modal_input_1_edit),
                    ),
                )
                .child(text(s.i18n.t(s.locale, "hgModal.targetCommit")).font(type_::LABEL).color(c(t.text_muted)))
                .child(
                    el().w_full().padding(7.0).fill(c(t.bg_input)).border(t.control_border_width, c(t.border)).child(
                        text_input(&s.modal_input_2_edit, rune::TextStyle::new(13.0, 400.0))
                            .key("tag-target-input")
                            .single_line()
                            .placeholder("HEAD", c(t.text_muted))
                            .on_edit(|s: &mut ForgeAppState| &mut s.modal_input_2_edit),
                    ),
                );
            prim_label = Some(s.i18n.t(s.locale, "hgModal.createTagBtn"));
            prim_cb = Some(Box::new(|s: &mut ForgeAppState| {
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
            }));
        }
        HistoryGithubTab::Squash | HistoryGithubTab::InteractiveRebase => {
            let mut list = col().w_full().gap(4.0).max_h(260.0).scroll(ScrollSpec::default());
            if let Some(plan) = &s.rebase_plan {
                for (i, entry) in plan.entries.iter().enumerate() {
                    let act = entry.action.as_str();
                    list = list.child(
                        row()
                            .key(format!("rebase-row-{i}"))
                            .w_full()
                            .padding(6.0)
                            .justify_between()
                            .items_center()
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
                                                            forge_core::git::RebaseAction::Squash => forge_core::git::RebaseAction::Drop,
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
            content = content.child(list);
            prim_label = Some(s.i18n.t(s.locale, "interactiveRebase.startBtn"));
            prim_cb = Some(Box::new(|s: &mut ForgeAppState| {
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
            }));
        }
    }

    let body = col().w_full().gap(10.0).child(tabs).child(content);
    modal_frame(
        "history-github",
        s.i18n.t(s.locale, "hgModal.titlePrFallback"),
        None,
        680.0,
        560.0,
        body,
        s.modal_error.as_deref(),
        prim_label,
        prim_cb,
        Some(s.i18n.t(s.locale, "common.close")),
        t,
    )
}

pub fn settings_modal(s: &ForgeAppState, t: ForgeTokens) -> El {
    let nav = col()
        .w(170.0)
        .gap(4.0)
        .pr(10.0)
        .border_sides([0.0, 1.0, 0.0, 0.0], c(t.border_muted))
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

    let mut panel = col().grow(1.0).gap(10.0);
    match s.settings_tab {
        SettingsTab::Git => {
            panel = panel
                .child(text(s.i18n.t(s.locale, "settings.localRepoSection")).font(type_::TITLE).color(c(t.text)))
                .child(text(s.i18n.t(s.locale, "settings.repoNameLabel")).font(type_::LABEL).color(c(t.text_muted)))
                .child(
                    el().w_full().padding(7.0).fill(c(t.bg_input)).border(t.control_border_width, c(t.border)).child(
                        text_input(&s.settings_name_edit, rune::TextStyle::new(13.0, 400.0))
                            .key("settings-repo-name")
                            .single_line()
                            .on_edit(|s: &mut ForgeAppState| &mut s.settings_name_edit),
                    ),
                )
                .child(text(s.i18n.t(s.locale, "settings.repoEmailLabel")).font(type_::LABEL).color(c(t.text_muted)))
                .child(
                    el().w_full().padding(7.0).fill(c(t.bg_input)).border(t.control_border_width, c(t.border)).child(
                        text_input(&s.settings_email_edit, rune::TextStyle::new(13.0, 400.0))
                            .key("settings-repo-email")
                            .single_line()
                            .on_edit(|s: &mut ForgeAppState| &mut s.settings_email_edit),
                    ),
                );
        }
        SettingsTab::Appearance => {
            let mut skin_row = row().w_full().flex_wrap().gap(6.0);
            for sk in Skin::ALL {
                let active = s.skin == sk;
                skin_row = skin_row.child(
                    control_btn(format!("skin-opt-{}", sk.label()), sk.label(), active, t)
                        .on_press(move |s: &mut ForgeAppState| {
                            s.skin = sk;
                            s.persist_prefs();
                        }),
                );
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
                .child(skin_row)
                .child(
                    row()
                        .w_full()
                        .justify_between()
                        .items_center()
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
                .child(
                    el().key("safety-confirm-discard")
                        .on_press(|s: &mut ForgeAppState| {
                            s.prefs.confirm_discard = !s.prefs.confirm_discard;
                            s.persist_prefs();
                        })
                        .child(text(format!("{} {}", if s.prefs.confirm_discard { "☑" } else { "☐" }, s.i18n.t(s.locale, "settings.confirmDiscardLabel"))).font(type_::BODY).color(c(t.text))),
                )
                .child(
                    el().key("safety-confirm-force")
                        .on_press(|s: &mut ForgeAppState| {
                            s.prefs.confirm_force_push = !s.prefs.confirm_force_push;
                            s.persist_prefs();
                        })
                        .child(text(format!("{} {}", if s.prefs.confirm_force_push { "☑" } else { "☐" }, s.i18n.t(s.locale, "settings.confirmForcePushLabel"))).font(type_::BODY).color(c(t.text))),
                );
        }
        SettingsTab::Updates => {
            panel = panel
                .child(text(s.i18n.t(s.locale, "settings.updatesSection")).font(type_::TITLE).color(c(t.text)))
                .child(text(format!("{}: v{}", s.i18n.t(s.locale, "settings.currentVersion"), env!("CARGO_PKG_VERSION"))).font(type_::BODY).color(c(t.text)))
                .child(
                    secondary_btn("settings-check-updates", s.i18n.t(s.locale, "settings.checkUpdatesBtn"), t)
                        .on_press(|s: &mut ForgeAppState| {
                            s.roadmap.check_for_updates();
                            s.set_status("Checked for updates", false);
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
                .child(
                    el().w_full().padding(7.0).fill(c(t.bg_input)).border(t.control_border_width, c(t.border)).child(
                        text_input(&s.ai_endpoint_edit, rune::TextStyle::new(12.0, 400.0))
                            .key("ai-endpoint-input")
                            .single_line()
                            .placeholder(s.i18n.t(s.locale, "ai.endpointPlaceholder"), c(t.text_muted))
                            .on_edit(|s: &mut ForgeAppState| &mut s.ai_endpoint_edit),
                    ),
                )
                .child(text(s.i18n.t(s.locale, "ai.modelLabel")).font(type_::LABEL).color(c(t.text_muted)))
                .child(
                    el().w_full().padding(7.0).fill(c(t.bg_input)).border(t.control_border_width, c(t.border)).child(
                        text_input(&s.ai_model_edit, rune::TextStyle::new(12.0, 400.0))
                            .key("ai-model-input")
                            .single_line()
                            .placeholder(s.i18n.t(s.locale, "ai.modelPlaceholder"), c(t.text_muted))
                            .on_edit(|s: &mut ForgeAppState| &mut s.ai_model_edit),
                    ),
                )
                .child(text(s.i18n.t(s.locale, "ai.apiKeyLabel")).font(type_::LABEL).color(c(t.text_muted)))
                .child(
                    el().w_full().padding(7.0).fill(c(t.bg_input)).border(t.control_border_width, c(t.border)).child(
                        text_input(&s.ai_apikey_edit, rune::TextStyle::new(12.0, 400.0))
                            .key("ai-apikey-input")
                            .single_line()
                            .placeholder(s.i18n.t(s.locale, "ai.apiKeyKeepExisting"), c(t.text_muted))
                            .on_edit(|s: &mut ForgeAppState| &mut s.ai_apikey_edit),
                    ),
                );
        }
    }

    let body = row().w_full().h(340.0).gap(12.0).child(nav).child(panel);
    modal_frame(
        "settings",
        s.i18n.t(s.locale, "wsModal.titleSettings"),
        None,
        720.0,
        540.0,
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
