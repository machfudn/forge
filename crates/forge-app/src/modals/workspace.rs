use crate::components::icons::{icon, Icon};
use crate::components::modal::modal_frame;
use crate::components::{
    avatar_badge, badge_pill, checkbox_row, control_btn, danger_btn, input_box, provider_icon,
    secondary_btn,
};
use crate::state::{
    c, parse_unified_diff, ConfirmAction, DiffLineKind, ForgeAppState, ModalKind, ToolsModalTab,
};
use crate::utils::{convert_ssh_to_https_url, set_text_edit};
use forge_core::git::accounts::AccountHealth;
use forge_core::git::auth::LocalSessionSource;
use forge_core::git::github::PublishRepoParams;
use forge_core::git::providers::HostingProvider;
use forge_theme::ForgeTokens;
use rune::tok::type_;
use rune::{col, el, row, text, text_input, Cursor, El, ScrollSpec};

fn gitignore_template_content(name: &str) -> Option<&'static str> {
    match name {
        "Node" => Some("node_modules/\ndist/\n.env\n*.log\n"),
        "Rust" => Some("target/\n**/*.rs.bk\n.env\n"),
        "Python" => Some("__pycache__/\n*.py[cod]\n.venv/\nvenv/\n.env\n"),
        "Go" => Some("bin/\ndist/\n*.exe\n.env\n"),
        _ => None,
    }
}

pub fn open_repo_modal(s: &ForgeAppState, t: ForgeTokens) -> El {
    let mut recent_list = col().w_full().gap(6.0);
    if s.prefs.recent_repos.is_empty() {
        recent_list = recent_list.child(
            el().w_full()
                .padding(18.0)
                .center()
                .child(text(s.i18n.t(s.locale, "wsModal.open.emptyRecent")).font(type_::BODY).color(c(t.text_muted))),
        );
    } else {
        for (idx, rp) in s.prefs.recent_repos.iter().enumerate() {
            let path_open = rp.clone();
            let path_relocate = rp.clone();
            let path_remove = rp.clone();
            let active = rp == &s.repo_path;
            let sum = s.repo_summaries.get(rp);
            let is_missing = sum.map(|x| !x.exists).unwrap_or(false);
            let icon_kind = if is_missing {
                "missing"
            } else {
                match sum.and_then(|x| x.provider.as_ref()) {
                    Some(HostingProvider::Github) => "github",
                    Some(HostingProvider::Gitlab) => "gitlab",
                    Some(HostingProvider::Bitbucket) => "bitbucket",
                    Some(HostingProvider::AzureDevops) => "azure",
                    None => "local",
                }
            };

            let display_name = s
                .prefs
                .repo_aliases
                .get(rp)
                .cloned()
                .unwrap_or_else(|| {
                    std::path::Path::new(rp)
                        .file_name()
                        .and_then(|n| n.to_str())
                        .unwrap_or(rp)
                        .to_string()
                });

            let mut chips = row().w_full().flex_wrap().gap(4.0).items_center();
            if is_missing {
                chips = chips.child(badge_pill(
                    s.i18n.t(s.locale, "wsModal.open.missingBadge"),
                    t.warn_bg,
                    t.warning,
                    t.warn_border,
                    t,
                ));
            } else if let Some(sm) = sum {
                if sm.is_git {
                    if !sm.branch.is_empty() {
                        chips = chips.child(badge_pill(
                            sm.branch.clone(),
                            t.bg_subtle,
                            t.text,
                            t.border_muted,
                            t,
                        ));
                    }
                    if sm.dirty_count > 0 {
                        chips = chips.child(badge_pill(
                            s.i18n.t_with(
                                s.locale,
                                "wsModal.open.dirtyBadge",
                                &[("count", &sm.dirty_count.to_string())],
                            ),
                            t.warn_bg,
                            t.warning,
                            t.warn_border,
                            t,
                        ));
                    }
                    let push_count = if sm.has_upstream { sm.ahead } else { sm.unpushed_commits };
                    if push_count > 0 {
                        chips = chips.child(badge_pill(
                            format!(
                                "↑ {}",
                                s.i18n.t_with(
                                    s.locale,
                                    "wsModal.open.pushBadge",
                                    &[("count", &push_count.to_string())],
                                )
                            ),
                            t.accent_soft,
                            t.text_accent,
                            t.accent,
                            t,
                        ));
                    }
                    if sm.behind > 0 {
                        chips = chips.child(badge_pill(
                            format!(
                                "↓ {}",
                                s.i18n.t_with(
                                    s.locale,
                                    "wsModal.open.pullBadge",
                                    &[("count", &sm.behind.to_string())],
                                )
                            ),
                            t.warn_bg,
                            t.warning,
                            t.warn_border,
                            t,
                        ));
                    }
                    if sm.has_remote
                        && sm.has_upstream
                        && sm.dirty_count == 0
                        && push_count == 0
                        && sm.behind == 0
                    {
                        chips = chips.child(badge_pill(
                            format!("✓ {}", s.i18n.t(s.locale, "wsModal.open.syncedBadge")),
                            t.diff_add_bg,
                            t.diff_add_text,
                            t.border_muted,
                            t,
                        ));
                    } else if !sm.has_remote {
                        chips = chips.child(badge_pill(
                            s.i18n.t(s.locale, "wsModal.open.localBadge"),
                            t.bg_subtle,
                            t.text_muted,
                            t.border_muted,
                            t,
                        ));
                    }
                }
            }

            let mut actions = row().gap(6.0).items_center();
            if is_missing {
                actions = actions.child(
                    secondary_btn(
                        format!("recent-reloc-{idx}"),
                        s.i18n.t(s.locale, "wsModal.open.relocateBtn"),
                        t,
                    )
                    .on_press(move |s: &mut ForgeAppState| {
                        if let Some(p) = crate::platform::pick_repository_folder() {
                            let new_path = p.to_string_lossy().to_string();
                            s.prefs.recent_repos.retain(|x| x != &path_relocate);
                            s.try_open_startup_repo(&new_path);
                            s.active_modal = None;
                        }
                    }),
                );
            } else if active {
                actions = actions.child(badge_pill(
                    s.i18n.t(s.locale, "wsModal.open.activeBadge"),
                    t.accent_soft,
                    t.text_accent,
                    t.accent,
                    t,
                ));
            } else {
                actions = actions.child(badge_pill(
                    format!("{} →", s.i18n.t(s.locale, "wsModal.open.openCardHint")),
                    t.bg_subtle,
                    t.text_muted,
                    t.border_muted,
                    t,
                ));
            }
            actions = actions.child(
                el().key(format!("recent-remove-{idx}"))
                    .size(24.0, 24.0)
                    .center()
                    .radius(t.radius_sm)
                    .hover_fill(c(t.danger_bg))
                    .cursor(Cursor::Pointer)
                    .on_press(move |s: &mut ForgeAppState| {
                        s.prefs.recent_repos.retain(|x| x != &path_remove);
                        s.persist_prefs();
                    })
                    .child(icon(Icon::Close, 12.0, t.text_muted)),
            );

            let mut card = row()
                .key(format!("recent-repo-{idx}"))
                .w_full()
                .padding(10.0)
                .gap(10.0)
                .justify_between()
                .items_center()
                .radius(t.radius_sm)
                .fill(if active { c(t.bg_selected) } else { c(t.surface_elevated) })
                .hover_fill(c(t.bg_hover))
                .border(
                    t.control_border_width,
                    if active { c(t.accent) } else { c(t.border_muted) },
                );
            if !is_missing {
                card = card.cursor(Cursor::Pointer).on_press(move |s: &mut ForgeAppState| {
                    s.try_open_startup_repo(&path_open);
                    s.active_modal = None;
                });
            }

            recent_list = recent_list.child(
                card.child(
                    row()
                        .gap(10.0)
                        .items_center()
                        .grow(1.0)
                        .child(provider_icon(icon_kind, t))
                        .child(
                            col()
                                .gap(3.0)
                                .grow(1.0)
                                .child(text(display_name).font(type_::BODY).color(c(t.text)))
                                .child(text(rp.clone()).font(type_::LABEL).color(c(t.text_muted)))
                                .child(chips),
                        ),
                )
                .child(actions),
            );
        }
    }

    let body = col()
        .w_full()
        .gap(10.0)
        .child(text(s.i18n.t(s.locale, "wsModal.open.pathLabel")).font(type_::LABEL).color(c(t.text)))
        .child(
            row()
                .w_full()
                .gap(8.0)
                .items_center()
                .child(
                    input_box(
                        text_input(&s.modal_input_1_edit, rune::TextStyle::new(13.0, 400.0))
                            .key("ws-open-path-input")
                            .single_line()
                            .placeholder(s.i18n.t(s.locale, "wsModal.open.pathPlaceholder"), c(t.text_muted))
                            .on_edit(|s: &mut ForgeAppState| &mut s.modal_input_1_edit),
                        false,
                        t,
                    )
                    .grow(1.0),
                )
                .child(
                    secondary_btn("ws-browse-folder", s.i18n.t(s.locale, "common.browse"), t)
                        .on_press(|s: &mut ForgeAppState| {
                            if let Some(p) = crate::platform::pick_repository_folder() {
                                let ps = p.to_string_lossy().to_string();
                                s.try_open_startup_repo(&ps);
                                s.active_modal = None;
                            }
                        }),
                ),
        )
        .child(
            row()
                .w_full()
                .justify_between()
                .items_center()
                .child(text(s.i18n.t(s.locale, "wsModal.open.recentAndAliases")).font(type_::LABEL).color(c(t.text_muted)))
                .child(
                    secondary_btn("ws-refresh-summaries", s.i18n.t(s.locale, "common.refresh"), t)
                        .on_press(|s: &mut ForgeAppState| s.refresh_recent_repo_summaries()),
                ),
        )
        .child(
            col()
                .w_full()
                .max_h(300.0)
                .scroll(ScrollSpec::default())
                .child(recent_list),
        );

    modal_frame(
        "open-repo",
        s.i18n.t(s.locale, "wsModal.titleOpen"),
        None,
        660.0,
        600.0,
        body,
        s.modal_error.as_deref(),
        Some(s.i18n.t(s.locale, "common.open")),
        Some(Box::new(|s: &mut ForgeAppState| {
            let p = s.modal_input_1_edit.text.trim().to_string();
            if p.is_empty() {
                s.modal_error = Some("Repository path is required".into());
                return;
            }
            if forge_core::git::inspect(&p).is_ok() {
                s.try_open_startup_repo(&p);
                s.active_modal = None;
            } else if std::path::Path::new(&p).is_dir() {
                s.pending_init_repo = Some(p);
                s.active_modal = None;
            } else {
                s.modal_error = Some("Directory not found or not a Git repository".into());
            }
        })),
        Some(s.i18n.t(s.locale, "common.close")),
        t,
    )
}

pub fn clone_repo_modal(s: &ForgeAppState, t: ForgeTokens) -> El {
    let body = col()
        .w_full()
        .gap(10.0)
        .child(text(s.i18n.t(s.locale, "wsModal.clone.urlLabel")).font(type_::LABEL).color(c(t.text)))
        .child(input_box(
            text_input(&s.modal_input_1_edit, rune::TextStyle::new(13.0, 400.0))
                .key("ws-clone-url")
                .single_line()
                .placeholder("https://github.com/user/repo.git", c(t.text_muted))
                .on_edit(|s: &mut ForgeAppState| &mut s.modal_input_1_edit),
            false,
            t,
        ))
        .child(text(s.i18n.t(s.locale, "wsModal.clone.targetLabel")).font(type_::LABEL).color(c(t.text)))
        .child(
            row()
                .w_full()
                .gap(8.0)
                .items_center()
                .child(
                    input_box(
                        text_input(&s.modal_input_2_edit, rune::TextStyle::new(13.0, 400.0))
                            .key("ws-clone-target")
                            .single_line()
                            .placeholder(s.i18n.t(s.locale, "wsModal.clone.targetPlaceholder"), c(t.text_muted))
                            .on_edit(|s: &mut ForgeAppState| &mut s.modal_input_2_edit),
                        false,
                        t,
                    )
                    .grow(1.0),
                )
                .child(
                    secondary_btn("ws-clone-browse", s.i18n.t(s.locale, "common.browse"), t)
                        .on_press(|s: &mut ForgeAppState| {
                            if let Some(p) = crate::platform::pick_repository_folder() {
                                let url = s.modal_input_1_edit.text.trim();
                                let repo_folder = url
                                    .rsplit('/')
                                    .next()
                                    .unwrap_or("repo")
                                    .trim_end_matches(".git");
                                let full = if repo_folder.is_empty() {
                                    p.to_string_lossy().to_string()
                                } else {
                                    p.join(repo_folder).to_string_lossy().to_string()
                                };
                                set_text_edit(&mut s.modal_input_2_edit, &full);
                            }
                        }),
                ),
        );

    modal_frame(
        "clone-repo",
        s.i18n.t(s.locale, "wsModal.titleClone"),
        None,
        560.0,
        420.0,
        body,
        s.modal_error.as_deref(),
        Some(s.i18n.t(s.locale, "wsModal.clone.cloneBtn")),
        Some(Box::new(|s: &mut ForgeAppState| {
            let url = s.modal_input_1_edit.text.trim().to_string();
            let dst = s.modal_input_2_edit.text.trim().to_string();
            if url.is_empty() || dst.is_empty() {
                s.modal_error = Some(s.i18n.t(s.locale, "wsModal.clone.requiredFields").into());
                return;
            }
            match forge_core::git::clone_repository(&url, &dst, None) {
                Ok(_) => {
                    s.try_open_startup_repo(&dst);
                    s.active_modal = None;
                }
                Err(e) => s.modal_error = Some(e),
            }
        })),
        Some(s.i18n.t(s.locale, "common.cancel")),
        t,
    )
}

pub fn init_repo_modal(s: &ForgeAppState, t: ForgeTokens) -> El {
    let mut gitignore_row = row().w_full().flex_wrap().gap(6.0);
    for tpl in ["None", "Node", "Rust", "Python", "Go"] {
        let tpl_s = tpl.to_string();
        gitignore_row = gitignore_row.child(
            control_btn(
                format!("init-gi-{tpl}"),
                if tpl == "None" {
                    s.i18n.t(s.locale, "app.onboarding.gitignoreNone")
                } else {
                    tpl
                },
                s.init_gitignore == tpl,
                t,
            )
            .on_press(move |s: &mut ForgeAppState| s.init_gitignore = tpl_s.clone()),
        );
    }

    let mut body = col()
        .w_full()
        .gap(10.0)
        .child(text(s.i18n.t(s.locale, "wsModal.init.dirLabel")).font(type_::LABEL).color(c(t.text)))
        .child(
            row()
                .w_full()
                .gap(8.0)
                .items_center()
                .child(
                    input_box(
                        text_input(&s.modal_input_1_edit, rune::TextStyle::new(13.0, 400.0))
                            .key("ws-init-dir")
                            .single_line()
                            .placeholder(s.i18n.t(s.locale, "wsModal.init.dirPlaceholder"), c(t.text_muted))
                            .on_edit(|s: &mut ForgeAppState| &mut s.modal_input_1_edit),
                        false,
                        t,
                    )
                    .grow(1.0),
                )
                .child(
                    secondary_btn("ws-init-browse", s.i18n.t(s.locale, "common.browse"), t)
                        .on_press(|s: &mut ForgeAppState| {
                            if let Some(p) = crate::platform::pick_repository_folder() {
                                set_text_edit(&mut s.modal_input_1_edit, &p.to_string_lossy());
                            }
                        }),
                ),
        )
        .child(text(s.i18n.t(s.locale, "wsModal.init.defaultBranchLabel")).font(type_::LABEL).color(c(t.text)))
        .child(input_box(
            text_input(&s.modal_input_2_edit, rune::TextStyle::new(13.0, 400.0))
                .key("ws-init-branch")
                .single_line()
                .placeholder("main", c(t.text_muted))
                .on_edit(|s: &mut ForgeAppState| &mut s.modal_input_2_edit),
            false,
            t,
        ))
        .child(text(s.i18n.t(s.locale, "app.onboarding.gitignoreTemplate")).font(type_::LABEL).color(c(t.text)))
        .child(gitignore_row)
        .child(text(s.i18n.t(s.locale, "wsModal.init.objectFormatLabel")).font(type_::LABEL).color(c(t.text)))
        .child(
            row()
                .gap(6.0)
                .child(
                    control_btn("init-fmt-sha1", "SHA-1 (Recommended)", s.init_object_format == "sha1", t)
                        .on_press(|s: &mut ForgeAppState| s.init_object_format = "sha1".into()),
                )
                .child(
                    control_btn("init-fmt-sha256", "SHA-256", s.init_object_format == "sha256", t)
                        .on_press(|s: &mut ForgeAppState| s.init_object_format = "sha256".into()),
                ),
        )
        .child(text(s.i18n.t(s.locale, "wsModal.init.objectFormatHint")).font(type_::LABEL).color(c(t.text_muted)))
        .child(text(s.i18n.t(s.locale, "app.onboarding.remoteUrlOptional")).font(type_::LABEL).color(c(t.text)))
        .child(input_box(
            text_input(&s.init_remote_url_edit, rune::TextStyle::new(13.0, 400.0))
                .key("ws-init-remote")
                .single_line()
                .placeholder(s.i18n.t(s.locale, "app.onboarding.remotePlaceholder"), c(t.text_muted))
                .on_edit(|s: &mut ForgeAppState| &mut s.init_remote_url_edit),
            false,
            t,
        ))
        .child(checkbox_row(
            "init-auto-commit-cb",
            s.i18n.t(s.locale, "app.onboarding.autoInitialCommit"),
            s.init_auto_commit,
            t,
            |s| s.init_auto_commit = !s.init_auto_commit,
        ));

    if s.init_auto_commit {
        body = body.child(input_box(
            text_input(&s.init_commit_msg_edit, rune::TextStyle::new(13.0, 400.0))
                .key("ws-init-commit-msg")
                .single_line()
                .on_edit(|s: &mut ForgeAppState| &mut s.init_commit_msg_edit),
            false,
            t,
        ));
    }

    modal_frame(
        "init-repo",
        s.i18n.t(s.locale, "wsModal.titleInit"),
        None,
        580.0,
        620.0,
        body,
        s.modal_error.as_deref(),
        Some(s.i18n.t(s.locale, "wsModal.init.createBtn")),
        Some(Box::new(|s: &mut ForgeAppState| {
            let dir = s.modal_input_1_edit.text.trim().to_string();
            let br = s.modal_input_2_edit.text.trim().to_string();
            if dir.is_empty() {
                s.modal_error = Some(s.i18n.t(s.locale, "wsModal.init.pathRequired").into());
                return;
            }
            let br_opt = if br.is_empty() { None } else { Some(br.as_str()) };
            let gi_opt = gitignore_template_content(&s.init_gitignore);
            match forge_core::git::init_repository(&dir, br_opt, gi_opt, None, Some(&s.init_object_format)) {
                Ok(_) => {
                    let remote = s.init_remote_url_edit.text.trim().to_string();
                    if !remote.is_empty() {
                        let _ = forge_core::git::add_remote(&dir, "origin", &remote);
                    }
                    if s.init_auto_commit {
                        let msg = if s.init_commit_msg_edit.text.trim().is_empty() {
                            "chore: initial commit".to_string()
                        } else {
                            s.init_commit_msg_edit.text.trim().to_string()
                        };
                        let _ = forge_core::git::stage_all(&dir);
                        let _ = forge_core::git::commit(&dir, &msg, None, false);
                    }
                    s.try_open_startup_repo(&dir);
                    s.active_modal = None;
                }
                Err(e) => s.modal_error = Some(e),
            }
        })),
        Some(s.i18n.t(s.locale, "common.cancel")),
        t,
    )
}

pub fn publish_repo_modal(s: &ForgeAppState, t: ForgeTokens) -> El {
    let mut body = col().w_full().gap(10.0);
    if let Some(acc) = &s.active_account {
        body = body.child(
            row()
                .w_full()
                .padding(8.0)
                .gap(8.0)
                .items_center()
                .radius(t.radius_sm)
                .fill(c(t.bg_selected))
                .border(1.0, c(t.accent))
                .child(avatar_badge(
                    &acc.login.chars().next().unwrap_or('?').to_uppercase().to_string(),
                    22.0,
                    false,
                    t,
                ))
                .child(text(format!("@{} ({})", acc.login, acc.host)).font(type_::BODY).color(c(t.text))),
        );
    } else {
        body = body.child(
            row()
                .w_full()
                .padding(10.0)
                .justify_between()
                .items_center()
                .radius(t.radius_sm)
                .fill(c(t.warn_bg))
                .border(1.0, c(t.warn_border))
                .child(text(s.i18n.t(s.locale, "wsModal.publish.noAccountNotice")).font(type_::BODY).color(c(t.warning)))
                .child(
                    secondary_btn("pub-connect-acc", s.i18n.t(s.locale, "app.signInGithub"), t)
                        .on_press(|s: &mut ForgeAppState| s.open_accounts_modal()),
                ),
        );
    }

    body = body
        .child(text(s.i18n.t(s.locale, "wsModal.publish.nameLabel")).font(type_::LABEL).color(c(t.text)))
        .child(input_box(
            text_input(&s.modal_input_1_edit, rune::TextStyle::new(13.0, 400.0))
                .key("publish-repo-name")
                .single_line()
                .placeholder("my-repository", c(t.text_muted))
                .on_edit(|s: &mut ForgeAppState| &mut s.modal_input_1_edit),
            false,
            t,
        ))
        .child(text(s.i18n.t(s.locale, "wsModal.publish.descLabel")).font(type_::LABEL).color(c(t.text)))
        .child(input_box(
            text_input(&s.publish_desc_edit, rune::TextStyle::new(13.0, 400.0))
                .key("publish-repo-desc")
                .single_line()
                .placeholder(s.i18n.t(s.locale, "wsModal.publish.descPlaceholder"), c(t.text_muted))
                .on_edit(|s: &mut ForgeAppState| &mut s.publish_desc_edit),
            false,
            t,
        ))
        .child(
            row()
                .gap(8.0)
                .child(
                    control_btn("publish-vis-private", "Private", s.publish_private, t)
                        .on_press(|s: &mut ForgeAppState| s.publish_private = true),
                )
                .child(
                    control_btn("publish-vis-public", "Public", !s.publish_private, t)
                        .on_press(|s: &mut ForgeAppState| s.publish_private = false),
                ),
        );

    modal_frame(
        "publish-repo",
        s.i18n.t(s.locale, "wsModal.titlePublish"),
        None,
        540.0,
        480.0,
        body,
        s.modal_error.as_deref(),
        Some(s.i18n.t(s.locale, "wsModal.publish.publishBtn")),
        Some(Box::new(|s: &mut ForgeAppState| {
            let name = s.modal_input_1_edit.text.trim().to_string();
            let desc = s.publish_desc_edit.text.trim().to_string();
            let params = PublishRepoParams {
                name,
                description: if desc.is_empty() { None } else { Some(desc) },
                private: s.publish_private,
            };
            let acc_id = s.active_account.as_ref().map(|a| a.id.clone());
            match forge_core::git::github::publish_repository_to_github(
                &s.account_manager,
                &s.repo_path,
                params,
                acc_id.as_deref(),
                None,
            ) {
                Ok(url) => {
                    s.active_modal = None;
                    s.refresh_repo();
                    s.set_status(format!("Published to {url}"), false);
                }
                Err(e) => s.modal_error = Some(e),
            }
        })),
        Some(s.i18n.t(s.locale, "common.cancel")),
        t,
    )
}

pub fn remotes_modal(s: &ForgeAppState, t: ForgeTokens) -> El {
    let mut list = col().w_full().gap(6.0);
    if s.remote_infos.is_empty() {
        list = list.child(
            text(s.i18n.t(s.locale, "wsModal.remote.emptyList"))
                .font(type_::BODY)
                .color(c(t.text_muted)),
        );
    } else {
        for (i, r) in s.remote_infos.iter().enumerate() {
            let rname_del = r.name.clone();
            let rname_conv = r.name.clone();
            let rurl = r.url.clone();
            let is_ssh = rurl.starts_with("git@") || rurl.starts_with("ssh://");
            let mut row_btns = row().gap(6.0).items_center();
            if is_ssh {
                let https_url = convert_ssh_to_https_url(&rurl);
                row_btns = row_btns.child(
                    secondary_btn(format!("remote-https-{i}"), "→ HTTPS", t)
                        .on_press(move |s: &mut ForgeAppState| {
                            let _ = forge_core::git::set_remote_url(&s.repo_path, &rname_conv, &https_url);
                            s.refresh_repo();
                        }),
                );
            }
            row_btns = row_btns.child(
                danger_btn(format!("remote-del-{i}"), s.i18n.t(s.locale, "common.delete"), t)
                    .on_press(move |s: &mut ForgeAppState| {
                        let _ = forge_core::git::remove_remote(&s.repo_path, &rname_del);
                        s.refresh_repo();
                    }),
            );

            list = list.child(
                row()
                    .key(format!("remote-row-{i}"))
                    .w_full()
                    .padding(10.0)
                    .justify_between()
                    .items_center()
                    .radius(t.radius_sm)
                    .fill(c(t.surface_elevated))
                    .border(1.0, c(t.border_muted))
                    .child(
                        col()
                            .gap(2.0)
                            .grow(1.0)
                            .child(text(r.name.clone()).font(type_::BODY).color(c(t.text)))
                            .child(text(r.url.clone()).font(type_::LABEL).color(c(t.text_muted))),
                    )
                    .child(row_btns),
            );
        }
    }

    let body = col()
        .w_full()
        .gap(10.0)
        .child(
            text(s.i18n.t_with(
                s.locale,
                "wsModal.remote.connectedList",
                &[("count", &s.remote_infos.len().to_string())],
            ))
            .font(type_::LABEL)
            .color(c(t.text)),
        )
        .child(col().w_full().max_h(220.0).scroll(ScrollSpec::default()).child(list))
        .child(text(s.i18n.t(s.locale, "wsModal.remote.addSection")).font(type_::LABEL).color(c(t.text_muted)))
        .child(
            row()
                .w_full()
                .gap(8.0)
                .child(
                    input_box(
                        text_input(&s.modal_input_1_edit, rune::TextStyle::new(12.0, 400.0))
                            .key("remote-add-name")
                            .single_line()
                            .placeholder("origin", c(t.text_muted))
                            .on_edit(|s: &mut ForgeAppState| &mut s.modal_input_1_edit),
                        false,
                        t,
                    )
                    .w(120.0),
                )
                .child(
                    input_box(
                        text_input(&s.modal_input_2_edit, rune::TextStyle::new(12.0, 400.0))
                            .key("remote-add-url")
                            .single_line()
                            .placeholder("https://github.com/user/repo.git", c(t.text_muted))
                            .on_edit(|s: &mut ForgeAppState| &mut s.modal_input_2_edit),
                        false,
                        t,
                    )
                    .grow(1.0),
                ),
        );

    modal_frame(
        "remotes",
        s.i18n.t(s.locale, "wsModal.titleRemote"),
        None,
        620.0,
        520.0,
        body,
        s.modal_error.as_deref(),
        Some(s.i18n.t(s.locale, "wsModal.remote.addBtn")),
        Some(Box::new(|s: &mut ForgeAppState| {
            let name = if s.modal_input_1_edit.text.trim().is_empty() {
                "origin".into()
            } else {
                s.modal_input_1_edit.text.trim().to_string()
            };
            let url = s.modal_input_2_edit.text.trim().to_string();
            if url.is_empty() {
                s.modal_error = Some(s.i18n.t(s.locale, "wsModal.remote.requiredFields").into());
                return;
            }
            match forge_core::git::add_remote(&s.repo_path, &name, &url) {
                Ok(_) => {
                    set_text_edit(&mut s.modal_input_1_edit, "");
                    set_text_edit(&mut s.modal_input_2_edit, "");
                    s.refresh_repo();
                }
                Err(e) => s.modal_error = Some(e),
            }
        })),
        Some(s.i18n.t(s.locale, "common.close")),
        t,
    )
}

pub fn accounts_modal(s: &ForgeAppState, t: ForgeTokens) -> El {
    let mut list = col().w_full().gap(6.0);
    if s.account_overview.accounts.is_empty() {
        list = list.child(
            el().w_full()
                .padding(14.0)
                .radius(t.radius_sm)
                .fill(c(t.surface_elevated))
                .border(1.0, c(t.border_muted))
                .child(text(s.i18n.t(s.locale, "wsModal.publish.noAccountNotice")).font(type_::BODY).color(c(t.text_muted))),
        );
    } else {
        for (i, acc) in s.account_overview.accounts.iter().enumerate() {
            let is_active = s.active_account.as_ref().is_some_and(|a| a.id == acc.id);
            let acc_id_use = acc.id.clone();
            let acc_id_health = acc.id.clone();
            let acc_id_rm = acc.id.clone();
            let health_status = s.account_health_map.get(&acc.id);
            let is_warn = health_status.is_some_and(|h| h != "valid");

            let mut meta_row = row().gap(6.0).items_center();
            meta_row = meta_row.child(text(format!("@{} · {}", acc.login, acc.host)).font(type_::BODY).color(c(t.text)));
            if is_active {
                meta_row = meta_row.child(badge_pill("Active", t.accent_soft, t.text_accent, t.accent, t));
            }
            if let Some(hs) = health_status {
                meta_row = meta_row.child(badge_pill(
                    hs.clone(),
                    if is_warn { t.warn_bg } else { t.diff_add_bg },
                    if is_warn { t.warning } else { t.diff_add_text },
                    if is_warn { t.warn_border } else { t.border_muted },
                    t,
                ));
            }

            list = list.child(
                row()
                    .key(format!("account-row-{i}"))
                    .w_full()
                    .padding(10.0)
                    .justify_between()
                    .items_center()
                    .radius(t.radius_sm)
                    .fill(if is_active { c(t.bg_selected) } else { c(t.surface_elevated) })
                    .border(1.0, if is_active { c(t.accent) } else { c(t.border_muted) })
                    .child(
                        row()
                            .gap(10.0)
                            .items_center()
                            .child(avatar_badge(
                                &acc.login.chars().next().unwrap_or('?').to_uppercase().to_string(),
                                28.0,
                                is_warn,
                                t,
                            ))
                            .child(
                                col()
                                    .gap(2.0)
                                    .child(meta_row)
                                    .child(
                                        text(acc.label.clone().unwrap_or_else(|| "GitHub Token".into()))
                                            .font(type_::LABEL)
                                            .color(c(t.text_muted)),
                                    ),
                            ),
                    )
                    .child(
                        row()
                            .gap(6.0)
                            .items_center()
                            .child(
                                secondary_btn(format!("acc-health-{i}"), "Verify", t)
                                    .on_press(move |s: &mut ForgeAppState| {
                                        match forge_core::git::github::check_account_health(&s.account_manager, &acc_id_health) {
                                            Ok(AccountHealth::Valid { .. }) => {
                                                s.account_health_map.insert(acc_id_health.clone(), "valid".into());
                                            }
                                            Ok(AccountHealth::Expired { message }) => {
                                                s.account_health_map.insert(acc_id_health.clone(), "expired".into());
                                                s.modal_error = Some(message);
                                            }
                                            Ok(AccountHealth::SsoRequired { message, .. }) => {
                                                s.account_health_map.insert(acc_id_health.clone(), "sso_required".into());
                                                s.modal_error = Some(message);
                                            }
                                            Ok(AccountHealth::Offline { message }) => {
                                                s.account_health_map.insert(acc_id_health.clone(), "offline".into());
                                                s.modal_error = Some(message);
                                            }
                                            Err(e) => s.modal_error = Some(e),
                                        }
                                    }),
                            )
                            .child(
                                secondary_btn(format!("acc-use-{i}"), s.i18n.t(s.locale, "wsModal.auth.useInRepoBtn"), t)
                                    .on_press(move |s: &mut ForgeAppState| {
                                        if let Ok(ov) = s.account_manager.bind_repo(&s.repo_path, &acc_id_use) {
                                            s.account_overview = ov;
                                            s.refresh_repo();
                                        }
                                    }),
                            )
                            .child(
                                danger_btn(format!("acc-rm-{i}"), s.i18n.t(s.locale, "common.delete"), t)
                                    .on_press(move |s: &mut ForgeAppState| {
                                        if let Ok(ov) = s.account_manager.remove_account(&acc_id_rm, Some(&s.repo_path)) {
                                            s.account_overview = ov;
                                            s.refresh_repo();
                                        }
                                    }),
                            ),
                    ),
            );
        }
    }

    let import_row = row()
        .w_full()
        .gap(8.0)
        .child(
            secondary_btn("acc-import-gh", "Import GitHub CLI (gh)", t)
                .on_press(|s: &mut ForgeAppState| {
                    let host = if s.auth_host_edit.text.trim().is_empty() {
                        "github.com".to_string()
                    } else {
                        s.auth_host_edit.text.trim().to_string()
                    };
                    match forge_core::git::github::import_local_github_session(
                        &s.account_manager,
                        &host,
                        &LocalSessionSource::GhCli,
                        None,
                        true,
                    ) {
                        Ok(prof) => {
                            s.account_overview = s.account_manager.list_overview(Some(&s.repo_path));
                            s.refresh_repo();
                            s.set_status(format!("Imported @{}", prof.login), false);
                            s.modal_error = None;
                        }
                        Err(e) => s.modal_error = Some(e),
                    }
                }),
        )
        .child(
            secondary_btn("acc-import-cred", "Import Git Credential", t)
                .on_press(|s: &mut ForgeAppState| {
                    let host = if s.auth_host_edit.text.trim().is_empty() {
                        "github.com".to_string()
                    } else {
                        s.auth_host_edit.text.trim().to_string()
                    };
                    match forge_core::git::github::import_local_github_session(
                        &s.account_manager,
                        &host,
                        &LocalSessionSource::GitCredentials,
                        None,
                        true,
                    ) {
                        Ok(prof) => {
                            s.account_overview = s.account_manager.list_overview(Some(&s.repo_path));
                            s.refresh_repo();
                            s.set_status(format!("Imported @{}", prof.login), false);
                            s.modal_error = None;
                        }
                        Err(e) => s.modal_error = Some(e),
                    }
                }),
        );

    let body = col()
        .w_full()
        .gap(10.0)
        .child(col().w_full().max_h(210.0).scroll(ScrollSpec::default()).child(list))
        .child(import_row)
        .child(
            el().w_full().pt(6.0).border_sides([1.0, 0.0, 0.0, 0.0], c(t.border_muted)).child(
                text("Connect via Personal Access Token (PAT)").font(type_::LABEL).color(c(t.text)),
            ),
        )
        .child(
            row()
                .w_full()
                .gap(8.0)
                .child(
                    input_box(
                        text_input(&s.auth_host_edit, rune::TextStyle::new(12.0, 400.0))
                            .key("auth-host-input")
                            .single_line()
                            .placeholder("github.com", c(t.text_muted))
                            .on_edit(|s: &mut ForgeAppState| &mut s.auth_host_edit),
                        false,
                        t,
                    )
                    .w(160.0),
                )
                .child(
                    input_box(
                        text_input(&s.auth_label_edit, rune::TextStyle::new(12.0, 400.0))
                            .key("auth-label-input")
                            .single_line()
                            .placeholder("work / personal (optional)", c(t.text_muted))
                            .on_edit(|s: &mut ForgeAppState| &mut s.auth_label_edit),
                        false,
                        t,
                    )
                    .grow(1.0),
                ),
        )
        .child(input_box(
            text_input(&s.auth_pat_edit, rune::TextStyle::new(12.0, 400.0))
                .key("auth-pat-input")
                .single_line()
                .placeholder("ghp_... or github_pat_...", c(t.text_muted))
                .on_edit(|s: &mut ForgeAppState| &mut s.auth_pat_edit),
            false,
            t,
        ));

    modal_frame(
        "accounts",
        s.i18n.t(s.locale, "wsModal.titleAuth"),
        None,
        660.0,
        600.0,
        body,
        s.modal_error.as_deref(),
        Some("Connect PAT"),
        Some(Box::new(|s: &mut ForgeAppState| {
            let tok = s.auth_pat_edit.text.trim().to_string();
            if tok.is_empty() {
                s.modal_error = Some("Personal Access Token is required".into());
                return;
            }
            let host = s.auth_host_edit.text.trim().to_string();
            let host_opt = if host.is_empty() { None } else { Some(host.as_str()) };
            let lbl = s.auth_label_edit.text.trim().to_string();
            let lbl_opt = if lbl.is_empty() { None } else { Some(lbl.as_str()) };
            match forge_core::git::github::verify_and_connect_pat(&s.account_manager, host_opt, &tok, lbl_opt, true) {
                Ok(prof) => {
                    set_text_edit(&mut s.auth_pat_edit, "");
                    s.account_overview = s.account_manager.list_overview(Some(&s.repo_path));
                    s.refresh_repo();
                    s.modal_error = None;
                    s.set_status(format!("Connected @{}", prof.login), false);
                }
                Err(e) => s.modal_error = Some(e),
            }
        })),
        Some(s.i18n.t(s.locale, "common.close")),
        t,
    )
}

pub fn diagnostics_modal(s: &ForgeAppState, t: ForgeTokens) -> El {
    let mut body = col().w_full().gap(8.0);
    if let Some(diag) = &s.diagnostics {
        let info_card = |label: &str, val: &str| -> El {
            row()
                .w_full()
                .padding(8.0)
                .justify_between()
                .radius(t.radius_sm)
                .fill(c(t.surface_elevated))
                .border(1.0, c(t.border_muted))
                .child(text(label.to_string()).font(type_::LABEL).color(c(t.text_muted)))
                .child(text(val.to_string()).font(type_::BODY).color(c(t.text)))
        };
        body = body
            .child(info_card(s.i18n.t(s.locale, "wsModal.diag.appLabel"), &diag.app_version))
            .child(info_card(s.i18n.t(s.locale, "wsModal.diag.osLabel"), &diag.os_info))
            .child(info_card(s.i18n.t(s.locale, "wsModal.diag.gitVersionLabel"), &diag.git_version))
            .child(
                col()
                    .w_full()
                    .padding(10.0)
                    .gap(4.0)
                    .max_h(220.0)
                    .scroll(ScrollSpec::default())
                    .radius(t.radius_sm)
                    .fill(c(t.bg_input))
                    .border(1.0, c(t.border_muted))
                    .child(text(diag.sanitized_config.join("\n")).font(type_::LABEL).color(c(t.text_secondary))),
            );
    } else {
        body = body.child(text("Loading diagnostics...").font(type_::BODY).color(c(t.text_muted)));
    }

    modal_frame(
        "diagnostics",
        s.i18n.t(s.locale, "wsModal.titleDiag"),
        None,
        620.0,
        520.0,
        body,
        s.modal_error.as_deref(),
        Some(s.i18n.t(s.locale, "common.refresh")),
        Some(Box::new(|s: &mut ForgeAppState| {
            s.diagnostics = Some(forge_core::diagnostics::generate_report(Some(&s.repo_path)));
        })),
        Some(s.i18n.t(s.locale, "common.close")),
        t,
    )
}

pub fn app_logs_modal(s: &ForgeAppState, t: ForgeTokens) -> El {
    let mut body = col().w_full().gap(6.0);
    if s.error_logs.is_empty() {
        body = body.child(
            el().w_full()
                .padding(24.0)
                .center()
                .child(text(s.i18n.t(s.locale, "wsModal.logs.emptyState")).font(type_::BODY).color(c(t.text_muted))),
        );
    } else {
        for (i, err) in s.error_logs.iter().enumerate() {
            body = body.child(
                el().key(format!("err-log-{i}"))
                    .w_full()
                    .padding(8.0)
                    .radius(t.radius_sm)
                    .fill(c(t.danger_bg))
                    .border(1.0, c(t.danger_border))
                    .child(text(err.clone()).font(type_::LABEL).color(c(t.deleted))),
            );
        }
    }

    modal_frame(
        "app-logs",
        s.i18n.t(s.locale, "wsModal.titleLogs"),
        None,
        640.0,
        520.0,
        body,
        s.modal_error.as_deref(),
        if s.error_logs.is_empty() {
            None
        } else {
            Some(s.i18n.t(s.locale, "wsModal.logs.clearBtn"))
        },
        if s.error_logs.is_empty() {
            None
        } else {
            Some(Box::new(|s: &mut ForgeAppState| {
                s.error_logs.clear();
            }))
        },
        Some(s.i18n.t(s.locale, "common.close")),
        t,
    )
}

pub fn workspace_tools_modal(s: &ForgeAppState, t: ForgeTokens) -> El {
    let tabs = row()
        .w_full()
        .gap(6.0)
        .child(
            control_btn("tools-tab-reflog", s.i18n.t(s.locale, "tools.tabReflog"), s.tools_tab == ToolsModalTab::Reflog, t)
                .on_press(|s: &mut ForgeAppState| s.open_tools_modal(ToolsModalTab::Reflog)),
        )
        .child(
            control_btn("tools-tab-submodules", s.i18n.t(s.locale, "tools.tabSubmodules"), s.tools_tab == ToolsModalTab::Submodules, t)
                .on_press(|s: &mut ForgeAppState| s.open_tools_modal(ToolsModalTab::Submodules)),
        )
        .child(
            control_btn("tools-tab-worktrees", s.i18n.t(s.locale, "tools.tabWorktrees"), s.tools_tab == ToolsModalTab::Worktrees, t)
                .on_press(|s: &mut ForgeAppState| s.open_tools_modal(ToolsModalTab::Worktrees)),
        )
        .child(
            control_btn("tools-tab-maint", "Maintenance", s.tools_tab == ToolsModalTab::Maintenance, t)
                .on_press(|s: &mut ForgeAppState| s.tools_tab = ToolsModalTab::Maintenance),
        );

    let mut content = col().w_full().gap(6.0).max_h(340.0).scroll(ScrollSpec::default());
    match s.tools_tab {
        ToolsModalTab::Reflog => {
            if s.reflog_entries.is_empty() {
                content = content.child(text(s.i18n.t(s.locale, "tools.reflogEmpty")).font(type_::BODY).color(c(t.text_muted)));
            } else {
                for (i, entry) in s.reflog_entries.iter().enumerate() {
                    let sha = entry.sha.clone();
                    let sha_h = entry.sha.clone();
                    content = content.child(
                        row()
                            .key(format!("reflog-row-{i}"))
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
                                    .child(badge_pill(entry.selector.clone(), t.bg_subtle, t.text_accent, t.border_muted, t))
                                    .child(text(entry.message.clone()).font(type_::BODY).color(c(t.text))),
                            )
                            .child(
                                row()
                                    .gap(4.0)
                                    .child(
                                        secondary_btn(format!("reflog-soft-{i}"), s.i18n.t(s.locale, "tools.softResetBtn"), t)
                                            .on_press(move |s: &mut ForgeAppState| {
                                                let _ = forge_core::git::reset_to_commit(&s.repo_path, &sha, false);
                                                s.refresh_repo();
                                            }),
                                    )
                                    .child(
                                        danger_btn(format!("reflog-hard-{i}"), s.i18n.t(s.locale, "tools.hardResetBtn"), t)
                                            .on_press(move |s: &mut ForgeAppState| {
                                                s.confirm_title = s.i18n.t(s.locale, "tools.reflogConfirmHardResetTitle").into();
                                                s.confirm_message = s.i18n.t_with(s.locale, "tools.reflogConfirmHardReset", &[("sha", &sha_h)]);
                                                s.confirm_target = sha_h.clone();
                                                s.confirm_action = ConfirmAction::HardResetReflog;
                                                s.active_modal = Some(ModalKind::Confirm);
                                            }),
                                    ),
                            ),
                    );
                }
            }
        }
        ToolsModalTab::Submodules => {
            if s.submodules.is_empty() {
                content = content.child(text(s.i18n.t(s.locale, "tools.submodulesEmpty")).font(type_::BODY).color(c(t.text_muted)));
            } else {
                for (i, sub) in s.submodules.iter().enumerate() {
                    content = content.child(
                        row()
                            .key(format!("sub-row-{i}"))
                            .w_full()
                            .padding(8.0)
                            .justify_between()
                            .radius(t.radius_sm)
                            .fill(c(t.surface_elevated))
                            .border(1.0, c(t.border_muted))
                            .child(text(sub.path.clone()).font(type_::BODY).color(c(t.text)))
                            .child(badge_pill(sub.status.clone(), t.bg_subtle, t.text_muted, t.border_muted, t)),
                    );
                }
            }
        }
        ToolsModalTab::Worktrees => {
            for (i, wt) in s.worktrees.iter().enumerate() {
                let wp = wt.path.clone();
                content = content.child(
                    row()
                        .key(format!("tools-wt-{i}"))
                        .w_full()
                        .padding(8.0)
                        .justify_between()
                        .items_center()
                        .radius(t.radius_sm)
                        .fill(c(t.surface_elevated))
                        .border(1.0, c(t.border_muted))
                        .child(
                            col()
                                .gap(2.0)
                                .child(text(wt.branch.clone().unwrap_or_else(|| "(detached)".into())).font(type_::BODY).color(c(t.text)))
                                .child(text(wt.path.clone()).font(type_::LABEL).color(c(t.text_muted))),
                        )
                        .child(
                            secondary_btn(format!("tools-wt-open-{i}"), s.i18n.t(s.locale, "tools.worktreeOpenWorkspace"), t)
                                .on_press(move |s: &mut ForgeAppState| {
                                    s.try_open_startup_repo(&wp);
                                    s.active_modal = None;
                                }),
                        ),
                );
            }
        }
        ToolsModalTab::Maintenance => {
            content = content
                .child(
                    row()
                        .gap(8.0)
                        .child(
                            secondary_btn("maint-clear-lock", "Clear .git/index.lock", t)
                                .on_press(|s: &mut ForgeAppState| {
                                    match forge_core::git::clear_index_lock(&s.repo_path) {
                                        Ok(_) => {
                                            let msg = s.i18n.t(s.locale, "lockModal.clearedStatus").to_string();
                                            s.set_status(msg, false);
                                        }
                                        Err(e) => s.modal_error = Some(e),
                                    }
                                }),
                        )
                        .child(
                            secondary_btn("maint-prune-wt", s.i18n.t(s.locale, "tools.pruneBtn"), t)
                                .on_press(|s: &mut ForgeAppState| {
                                    let _ = forge_core::git::prune_worktrees(&s.repo_path);
                                    s.open_tools_modal(ToolsModalTab::Worktrees);
                                }),
                        ),
                );
        }
    }

    let body = col().w_full().gap(10.0).child(tabs).child(content);
    modal_frame(
        "workspace-tools",
        s.i18n.t(s.locale, "tools.title"),
        None,
        680.0,
        540.0,
        body,
        s.modal_error.as_deref(),
        None,
        None,
        Some(s.i18n.t(s.locale, "common.close")),
        t,
    )
}

pub fn worktree_modal(s: &ForgeAppState, t: ForgeTokens) -> El {
    let wts = if s.worktrees.is_empty() {
        forge_core::git::list_worktrees(&s.repo_path).unwrap_or_default()
    } else {
        s.worktrees.clone()
    };

    let mut list = col().w_full().gap(4.0).max_h(200.0).scroll(ScrollSpec::default());
    for (i, wt) in wts.iter().enumerate() {
        let wp_open = wt.path.clone();
        let wp_del = wt.path.clone();
        list = list.child(
            row()
                .key(format!("wt-item-{i}"))
                .w_full()
                .padding(8.0)
                .justify_between()
                .items_center()
                .radius(t.radius_sm)
                .fill(c(t.surface_elevated))
                .border(1.0, c(t.border_muted))
                .child(
                    col()
                        .gap(2.0)
                        .child(text(wt.branch.clone().unwrap_or_else(|| "(detached)".into())).font(type_::BODY).color(c(t.text)))
                        .child(text(wt.path.clone()).font(type_::LABEL).color(c(t.text_muted))),
                )
                .child(
                    row()
                        .gap(4.0)
                        .child(
                            secondary_btn(format!("wt-open-{i}"), s.i18n.t(s.locale, "tools.worktreeOpenWorkspace"), t)
                                .on_press(move |s: &mut ForgeAppState| {
                                    s.try_open_startup_repo(&wp_open);
                                    s.active_modal = None;
                                }),
                        )
                        .child(
                            danger_btn(format!("wt-rm-{i}"), s.i18n.t(s.locale, "common.delete"), t)
                                .on_press(move |s: &mut ForgeAppState| {
                                    let _ = forge_core::git::remove_worktree(&s.repo_path, &wp_del, false);
                                    s.worktrees = forge_core::git::list_worktrees(&s.repo_path).unwrap_or_default();
                                }),
                        ),
                ),
        );
    }

    let body = col()
        .w_full()
        .gap(10.0)
        .child(list)
        .child(text(s.i18n.t(s.locale, "tools.worktreeAddBtn")).font(type_::LABEL).color(c(t.text)))
        .child(input_box(
            text_input(&s.modal_input_1_edit, rune::TextStyle::new(13.0, 400.0))
                .key("modal-input-1")
                .single_line()
                .placeholder(s.i18n.t(s.locale, "tools.worktreePathPlaceholder"), c(t.text_muted))
                .on_edit(|s: &mut ForgeAppState| &mut s.modal_input_1_edit),
            false,
            t,
        ))
        .child(input_box(
            text_input(&s.modal_input_2_edit, rune::TextStyle::new(13.0, 400.0))
                .key("modal-input-2")
                .single_line()
                .placeholder(s.i18n.t(s.locale, "tools.worktreeBranchPlaceholder"), c(t.text_muted))
                .on_edit(|s: &mut ForgeAppState| &mut s.modal_input_2_edit),
            false,
            t,
        ));

    modal_frame(
        "worktree",
        s.i18n.t(s.locale, "tools.worktreeTitle"),
        None,
        620.0,
        540.0,
        body,
        s.modal_error.as_deref(),
        Some(s.i18n.t(s.locale, "tools.worktreeAddBtn")),
        Some(Box::new(|s: &mut ForgeAppState| {
            let p = s.modal_input_1_edit.text.trim().to_string();
            let b = s.modal_input_2_edit.text.trim().to_string();
            if p.is_empty() || b.is_empty() {
                s.modal_error = Some("Worktree path and branch name are required".into());
                return;
            }
            match forge_core::git::add_worktree(&s.repo_path, &p, &b, true) {
                Ok(_) => {
                    set_text_edit(&mut s.modal_input_1_edit, "");
                    set_text_edit(&mut s.modal_input_2_edit, "");
                    s.worktrees = forge_core::git::list_worktrees(&s.repo_path).unwrap_or_default();
                    let msg = s.i18n.t(s.locale, "tools.worktreeAdded").to_string();
                    s.set_status(msg, false);
                }
                Err(e) => s.modal_error = Some(e),
            }
        })),
        Some(s.i18n.t(s.locale, "common.close")),
        t,
    )
}

pub fn stash_prompt_modal(s: &ForgeAppState, t: ForgeTokens) -> El {
    let mut left_col = col().w(260.0).gap(6.0).min_h(0.0).scroll(ScrollSpec::default());
    if s.stashes.is_empty() {
        left_col = left_col.child(
            text(s.i18n.t(s.locale, "wsModal.stash.emptyList"))
                .font(type_::BODY)
                .color(c(t.text_muted)),
        );
    } else {
        for (i, st) in s.stashes.iter().enumerate() {
            let st_ref = format!("stash@{{{i}}}");
            let st_sel = st_ref.clone();
            let st_apply = st_ref.clone();
            let st_drop = st_ref.clone();
            let active = s.selected_stash_ref.as_deref() == Some(st_ref.as_str());
            left_col = left_col.child(
                col()
                    .key(format!("stash-row-{i}"))
                    .w_full()
                    .padding(8.0)
                    .gap(6.0)
                    .radius(t.radius_sm)
                    .fill(if active { c(t.bg_selected) } else { c(t.surface_elevated) })
                    .hover_fill(c(t.bg_hover))
                    .border(1.0, if active { c(t.accent) } else { c(t.border_muted) })
                    .cursor(Cursor::Pointer)
                    .on_press(move |s: &mut ForgeAppState| {
                        s.selected_stash_ref = Some(st_sel.clone());
                        if let Ok(raw) = forge_core::git::stash_show(&s.repo_path, Some(&st_sel)) {
                            s.stash_preview_diff = parse_unified_diff(&raw);
                        }
                    })
                    .child(text(st.clone()).font(type_::BODY).color(c(t.text)))
                    .child(
                        row()
                            .gap(4.0)
                            .child(
                                secondary_btn(format!("stash-apply-{i}"), s.i18n.t(s.locale, "wsModal.stash.applyStashBtn"), t)
                                    .on_press(move |s: &mut ForgeAppState| {
                                        let _ = forge_core::git::stash_apply(&s.repo_path, Some(&st_apply));
                                        s.refresh_repo();
                                        s.active_modal = None;
                                    }),
                            )
                            .child(
                                danger_btn(format!("stash-drop-{i}"), s.i18n.t(s.locale, "wsModal.stash.dropBtn"), t)
                                    .on_press(move |s: &mut ForgeAppState| {
                                        let _ = forge_core::git::stash_drop(&s.repo_path, Some(&st_drop));
                                        s.refresh_repo();
                                    }),
                            ),
                    ),
            );
        }
    }

    let mut preview = col()
        .grow(1.0)
        .gap(1.0)
        .min_h(0.0)
        .radius(t.radius_sm)
        .fill(c(t.bg_input))
        .border(1.0, c(t.border_muted))
        .scroll(ScrollSpec::default());
    if s.stash_preview_diff.is_empty() {
        preview = preview.child(
            el().w_full().padding(18.0).center().child(
                text(s.i18n.t(s.locale, "wsModal.stash.selectPrompt"))
                    .font(type_::BODY)
                    .color(c(t.text_muted)),
            ),
        );
    } else {
        for (i, dl) in s.stash_preview_diff.iter().take(220).enumerate() {
            let (bg, fg) = match dl.kind {
                DiffLineKind::Added => (c(t.diff_add_bg), c(t.diff_add_text)),
                DiffLineKind::Removed => (c(t.diff_del_bg), c(t.diff_del_text)),
                DiffLineKind::Header => (c(t.diff_meta_bg), c(t.diff_meta_text)),
                DiffLineKind::Context => (c(t.surface), c(t.text)),
            };
            preview = preview.child(
                el().key(format!("st-dl-{i}"))
                    .w_full()
                    .px(8.0)
                    .py(1.5)
                    .fill(bg)
                    .child(text(dl.content.clone()).font(type_::LABEL).color(fg)),
            );
        }
    }

    let body = col()
        .w_full()
        .gap(10.0)
        .child(
            row()
                .w_full()
                .gap(8.0)
                .child(
                    input_box(
                        text_input(&s.modal_input_1_edit, rune::TextStyle::new(13.0, 400.0))
                            .key("modal-input-1")
                            .single_line()
                            .placeholder(s.i18n.t(s.locale, "wsModal.stash.msgPlaceholder"), c(t.text_muted))
                            .on_edit(|s: &mut ForgeAppState| &mut s.modal_input_1_edit),
                        false,
                        t,
                    )
                    .grow(1.0),
                )
                .child(
                    secondary_btn("stash-pop-top", s.i18n.t(s.locale, "wsModal.stash.popTopBtn"), t)
                        .on_press(|s: &mut ForgeAppState| {
                            let _ = forge_core::git::stash_pop(&s.repo_path);
                            s.refresh_repo();
                            s.active_modal = None;
                        }),
                ),
        )
        .child(row().w_full().h(280.0).gap(10.0).child(left_col).child(preview));

    modal_frame(
        "stash-prompt",
        s.i18n.t(s.locale, "wsModal.titleStash"),
        None,
        780.0,
        560.0,
        body,
        s.modal_error.as_deref(),
        Some(s.i18n.t(s.locale, "wsModal.stash.saveBtn")),
        Some(Box::new(|s: &mut ForgeAppState| {
            let msg = s.modal_input_1_edit.text.trim().to_string();
            let msg_opt = if msg.is_empty() { None } else { Some(msg.as_str()) };
            match forge_core::git::stash_save(&s.repo_path, msg_opt) {
                Ok(_) => {
                    set_text_edit(&mut s.modal_input_1_edit, "");
                    s.refresh_repo();
                    s.active_modal = None;
                    let msg = s.i18n.t(s.locale, "wsModal.stash.savedStatus").to_string();
                    s.set_status(msg, false);
                }
                Err(e) => s.modal_error = Some(e),
            }
        })),
        Some(s.i18n.t(s.locale, "common.close")),
        t,
    )
}

pub fn large_file_modal(s: &ForgeAppState, t: ForgeTokens) -> El {
    let body = col()
        .w_full()
        .gap(10.0)
        .child(text(s.i18n.t(s.locale, "largeFileModal.explanation")).font(type_::BODY).color(c(t.text_muted)))
        .child(text(s.i18n.t(s.locale, "largeFileModal.option1Desc")).font(type_::BODY).color(c(t.text)))
        .child(input_box(
            text_input(&s.modal_input_1_edit, rune::TextStyle::new(13.0, 400.0))
                .key("modal-input-1")
                .single_line()
                .placeholder("path/to/large-file.bin", c(t.text_muted))
                .on_edit(|s: &mut ForgeAppState| &mut s.modal_input_1_edit),
            false,
            t,
        ));

    modal_frame(
        "large-file",
        s.i18n.t(s.locale, "largeFileModal.title"),
        Some(s.i18n.t(s.locale, "largeFileModal.subtitle").into()),
        540.0,
        440.0,
        body,
        s.modal_error.as_deref(),
        Some(s.i18n.t(s.locale, "largeFileModal.softResetBtn")),
        Some(Box::new(|s: &mut ForgeAppState| {
            let pat = s.modal_input_1_edit.text.trim().to_string();
            if !pat.is_empty() {
                let _ = forge_core::git::add_to_gitignore(&s.repo_path, &pat);
            }
            s.undo_last_commit();
            s.active_modal = None;
        })),
        Some(s.i18n.t(s.locale, "common.close")),
        t,
    )
}

pub fn secret_protection_modal(s: &ForgeAppState, t: ForgeTokens) -> El {
    let body = col()
        .w_full()
        .gap(8.0)
        .child(text(s.i18n.t(s.locale, "secretModal.explanation")).font(type_::BODY).color(c(t.text_muted)))
        .child(text(s.i18n.t(s.locale, "secretModal.howToFixTitle")).font(type_::TITLE).color(c(t.text)))
        .child(text(s.i18n.t(s.locale, "secretModal.option1")).font(type_::BODY).color(c(t.text)))
        .child(text(s.i18n.t(s.locale, "secretModal.option2")).font(type_::BODY).color(c(t.text)));

    modal_frame(
        "secret-protection",
        s.i18n.t(s.locale, "secretModal.title"),
        Some(s.i18n.t(s.locale, "secretModal.subtitle").into()),
        540.0,
        420.0,
        body,
        s.modal_error.as_deref(),
        Some("Unstage All & Review"),
        Some(Box::new(|s: &mut ForgeAppState| {
            s.unstage_all();
            s.active_modal = None;
        })),
        Some(s.i18n.t(s.locale, "common.close")),
        t,
    )
}
