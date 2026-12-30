use crate::components::icons::{icon, Icon};
use crate::components::modal::modal_frame;
use crate::components::{
    avatar_chip, badge_pill, checkbox_row, control_btn, control_btn_icon, danger_btn,
    forge_multiline_input, forge_text_input, icon_btn, icon_chip, input_box, link_btn,
    multiline_input_box, primary_btn, provider_icon, secondary_btn, secondary_btn_icon,
};
use crate::state::{
    c, parse_unified_diff, ConfirmAction, DiffLineKind, ForgeAppState, ModalKind, ToolsModalTab,
};
use crate::utils::{
    convert_https_to_ssh_url, convert_ssh_to_https_url, is_ssh_remote_url, set_text_edit,
};
use forge_core::git::auth::LocalSessionSource;
use forge_core::git::github::PublishRepoParams;
use forge_core::git::providers::{detect_provider_from_host, HostingProvider};
use forge_theme::ForgeTokens;
use rune::tok::type_;
use rune::{col, el, row, text, Cursor, El, ScrollSpec};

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
    let repo_search = s.open_repo_search_edit.text.trim().to_ascii_lowercase();
    let mut recent_list = col().w_full().min_w(0.0).gap(6.0);
    if s.prefs.recent_repos.is_empty() {
        recent_list = recent_list.child(
            el().w_full()
                .padding(18.0)
                .center()
                .child(text(s.i18n.t(s.locale, "wsModal.open.emptyRecent")).font(type_::BODY).color(c(t.text_muted))),
        );
    } else {
        let mut shown_repos = 0usize;
        for (idx, rp) in s.prefs.recent_repos.iter().enumerate() {
            let path_open = rp.clone();
            let path_relocate = rp.clone();
            let path_remove = rp.clone();
            let path_alias_btn = rp.clone();
            let path_alias_save = rp.clone();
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

            let (display_name, folder_opt) = s.repo_display_with_folder(rp);

            if !repo_search.is_empty()
                && !display_name.to_ascii_lowercase().contains(&repo_search)
                && !folder_opt
                    .as_deref()
                    .unwrap_or_default()
                    .to_ascii_lowercase()
                    .contains(&repo_search)
                && !rp.to_ascii_lowercase().contains(&repo_search)
            {
                continue;
            }
            shown_repos += 1;

            let mut chips = row().w_full().flex_wrap().gap(4.0).items_center();
            if is_missing {
                chips = chips.child(icon_chip(
                    s.i18n.t(s.locale, "wsModal.open.missingBadge"),
                    Icon::AlertTriangle,
                    t.warn_bg,
                    t.warning,
                    t.warn_border,
                    t,
                ));
            } else if let Some(sm) = sum {
                if sm.is_git {
                    if !sm.branch.is_empty() {
                        chips = chips.child(icon_chip(
                            sm.branch.clone(),
                            Icon::Branch,
                            t.bg_subtle,
                            t.text,
                            t.border_muted,
                            t,
                        ));
                    }
                    if sm.dirty_count > 0 {
                        chips = chips.child(icon_chip(
                            s.i18n.t_with(
                                s.locale,
                                "wsModal.open.dirtyBadge",
                                &[("count", &sm.dirty_count.to_string())],
                            ),
                            Icon::Pencil,
                            t.warn_bg,
                            t.warning,
                            t.warn_border,
                            t,
                        ));
                    }
                    let push_count = if sm.has_upstream { sm.ahead } else { sm.unpushed_commits };
                    if push_count > 0 {
                        chips = chips.child(icon_chip(
                            s.i18n.t_with(
                                s.locale,
                                "wsModal.open.pushBadge",
                                &[("count", &push_count.to_string())],
                            ),
                            Icon::ArrowUp,
                            t.accent_soft,
                            t.text_accent,
                            t.accent,
                            t,
                        ));
                    }
                    if sm.behind > 0 {
                        chips = chips.child(icon_chip(
                            s.i18n.t_with(
                                s.locale,
                                "wsModal.open.pullBadge",
                                &[("count", &sm.behind.to_string())],
                            ),
                            Icon::ArrowDown,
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
                        chips = chips.child(icon_chip(
                            s.i18n.t(s.locale, "wsModal.open.syncedBadge"),
                            Icon::Check,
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
            }
            actions = actions
                .child(
                    secondary_btn_icon(format!("recent-alias-{idx}"), Icon::Pencil, "Alias", t).on_press(
                        move |s: &mut ForgeAppState| {
                            if s.active_alias_repo.as_deref() == Some(path_alias_btn.as_str()) {
                                s.active_alias_repo = None;
                            } else {
                                let cur = s
                                    .prefs
                                    .repo_aliases
                                    .get(&path_alias_btn)
                                    .cloned()
                                    .unwrap_or_default();
                                set_text_edit(&mut s.repo_alias_edit, &cur);
                                s.active_alias_repo = Some(path_alias_btn.clone());
                            }
                        },
                    ),
                )
                .child(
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

            let is_editing_alias = s.active_alias_repo.as_deref() == Some(rp.as_str());
            let mut card = row()
                .key(format!("recent-repo-{idx}"))
                .w_full()
                .min_w(0.0)
                .flex_wrap()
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

            let mut title_row = row()
                .min_w(0.0)
                .gap(6.0)
                .items_center()
                .child(text(display_name).font(type_::BODY).color(c(t.text)).truncate());
            if let Some(folder) = folder_opt {
                title_row = title_row.child(
                    text(format!("({folder})"))
                        .font(type_::LABEL)
                        .color(c(t.text_muted))
                        .truncate(),
                );
            }

            recent_list = recent_list.child(
                card.child(
                    row()
                        .min_w(0.0)
                        .gap(10.0)
                        .items_center()
                        .grow(1.0)
                        .child(provider_icon(icon_kind, s.app_logo_pixels.as_ref(), 17.0, t))
                        .child(
                            col()
                                .min_w(0.0)
                                .gap(3.0)
                                .grow(1.0)
                                .child(title_row)
                                .child(text(rp.clone()).font(type_::LABEL).color(c(t.text_muted)).truncate_middle())
                                .child(chips),
                        ),
                )
                .child(actions),
            );

            if is_editing_alias {
                recent_list = recent_list.child(
                    row()
                        .w_full()
                        .gap(6.0)
                        .items_center()
                        .pl(12.0)
                        .child(
                            input_box(
                                forge_text_input(
                                    &s.repo_alias_edit,
                                    "repo-alias-input",
                                    s.i18n.t(s.locale, "uiText.aliasPlaceholder"),
                                    12.0,
                                    t,
                                )
                                .autofocus()
                                .on_edit(|s: &mut ForgeAppState| &mut s.repo_alias_edit),
                                false,
                                t,
                            )
                            .grow(1.0),
                        )
                        .child(
                            secondary_btn(format!("alias-save-{idx}"), s.i18n.t(s.locale, "common.save"), t)
                                .on_press(move |s: &mut ForgeAppState| {
                                    let alias = s.repo_alias_edit.text.trim().to_string();
                                    if alias.is_empty() {
                                        s.prefs.repo_aliases.remove(&path_alias_save);
                                    } else {
                                        s.prefs.repo_aliases.insert(path_alias_save.clone(), alias);
                                    }
                                    s.active_alias_repo = None;
                                    s.persist_prefs();
                                }),
                        ),
                );
            }
        }
        if shown_repos == 0 {
            recent_list = recent_list.child(
                el().w_full()
                    .padding(16.0)
                    .center()
                    .child(text(s.i18n.t(s.locale, "uiText.noMatchingRecentRepos")).font(type_::BODY).color(c(t.text_muted))),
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
                        forge_text_input(
                            &s.modal_input_1_edit,
                            "ws-open-path-input",
                            s.i18n.t(s.locale, "wsModal.open.pathPlaceholder"),
                            13.0,
                            t,
                        )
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
                .flex_wrap()
                .gap(8.0)
                .justify_between()
                .items_center()
                .child(text(s.i18n.t(s.locale, "wsModal.open.recentAndAliases")).font(type_::LABEL).color(c(t.text_muted)))
                .child(
                    row()
                        .gap(6.0)
                        .items_center()
                        .child(
                            input_box(
                                row()
                                    .w_full()
                                    .min_w(0.0)
                                    .items_center()
                                    .pl(8.0)
                                    .gap(4.0)
                                    .child(icon(Icon::Search, 12.0, t.text_muted))
                                    .child(
                                        forge_text_input(
                                            &s.open_repo_search_edit,
                                            "open-repo-search-input",
                                            s.i18n.t(s.locale, "wsModal.open.searchPlaceholder"),
                                            12.0,
                                            t,
                                        )
                                        .on_edit(|s: &mut ForgeAppState| &mut s.open_repo_search_edit)
                                        .grow(1.0),
                                    ),
                                false,
                                t,
                            )
                            .w(200.0),
                        )
                        .child(
                            secondary_btn_icon(
                                "ws-refresh-summaries",
                                Icon::Refresh,
                                s.i18n.t(s.locale, "common.refresh"),
                                t,
                            )
                                .on_press(|s: &mut ForgeAppState| s.refresh_recent_repo_summaries()),
                        ),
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
                s.modal_error = Some(s.i18n.t(s.locale, "uiText.repoPathRequired").to_string());
                return;
            }
            if forge_core::git::inspect(&p).is_ok() {
                s.try_open_startup_repo(&p);
                s.active_modal = None;
            } else if std::path::Path::new(&p).is_dir() {
                s.pending_init_repo = Some(p);
                s.active_modal = None;
            } else {
                s.modal_error = Some(s.i18n.t(s.locale, "uiText.invalidGitRepoDir").to_string());
            }
        })),
        Some(s.i18n.t(s.locale, "common.close")),
        t,
    )
}

pub fn clone_repo_modal(s: &ForgeAppState, t: ForgeTokens) -> El {
    let mut body = col()
        .w_full()
        .min_w(0.0)
        .gap(10.0)
        .child(text(s.i18n.t(s.locale, "wsModal.clone.urlLabel")).font(type_::LABEL).color(c(t.text)))
        .child(input_box(
            forge_text_input(
                &s.modal_input_1_edit,
                "ws-clone-url",
                "https://github.com/user/repo.git",
                13.0,
                t,
            )
            .autofocus()
            .on_edit(|s: &mut ForgeAppState| &mut s.modal_input_1_edit),
            false,
            t,
        ))
        .child(text(s.i18n.t(s.locale, "wsModal.clone.targetLabel")).font(type_::LABEL).color(c(t.text)))
        .child(
            row()
                .w_full()
                .min_w(0.0)
                .gap(8.0)
                .items_center()
                .child(
                    input_box(
                        forge_text_input(
                            &s.modal_input_2_edit,
                            "ws-clone-target",
                            s.i18n.t(s.locale, "wsModal.clone.targetPlaceholder"),
                            13.0,
                            t,
                        )
                        .on_edit(|s: &mut ForgeAppState| &mut s.modal_input_2_edit),
                        false,
                        t,
                    )
                    .min_w(0.0)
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

    if !s.account_overview.accounts.is_empty() {
        let mut acc_row = row().w_full().flex_wrap().gap(6.0).child(
            control_btn(
                "clone-acc-auto",
                s.i18n.t(s.locale, "wsModal.clone.accountAuto"),
                s.selected_clone_account_id.is_none(),
                t,
            )
            .on_press(|s: &mut ForgeAppState| s.selected_clone_account_id = None),
        );
        for (i, acc) in s.account_overview.accounts.iter().enumerate() {
            let aid = acc.id.clone();
            let active = s.selected_clone_account_id.as_deref() == Some(acc.id.as_str());
            acc_row = acc_row.child(
                control_btn(
                    format!("clone-acc-{i}"),
                    format!("@{} ({})", acc.login, acc.host),
                    active,
                    t,
                )
                .on_press(move |s: &mut ForgeAppState| s.selected_clone_account_id = Some(aid.clone())),
            );
        }
        body = body
            .child(text(s.i18n.t(s.locale, "wsModal.clone.accountLabel")).font(type_::LABEL).color(c(t.text)))
            .child(acc_row);
    }

    modal_frame(
        "clone-repo",
        s.i18n.t(s.locale, "wsModal.titleClone"),
        None,
        580.0,
        480.0,
        body,
        s.modal_error.as_deref(),
        Some(if s.clone_busy {
            s.i18n.t(s.locale, "wsModal.clone.cloningBtn")
        } else {
            s.i18n.t(s.locale, "wsModal.clone.cloneBtn")
        }),
        Some(Box::new(|s: &mut ForgeAppState| {
            let url = s.modal_input_1_edit.text.trim().to_string();
            let dst = s.modal_input_2_edit.text.trim().to_string();
            if url.is_empty() || dst.is_empty() {
                s.modal_error = Some(s.i18n.t(s.locale, "wsModal.clone.requiredFields").into());
                return;
            }
            let acc_id = s.selected_clone_account_id.clone();
            s.clone_repo_async(url, dst, acc_id);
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
                        forge_text_input(
                            &s.modal_input_1_edit,
                            "ws-init-dir",
                            s.i18n.t(s.locale, "wsModal.init.dirPlaceholder"),
                            13.0,
                            t,
                        )
                        .autofocus()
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
            forge_text_input(&s.modal_input_2_edit, "ws-init-branch", "main", 13.0, t)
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
        .child(
            text(s.i18n.t(s.locale, "wsModal.init.objectFormatHint"))
                .font(type_::LABEL)
                .color(c(t.text_muted))
                .w_full()
                .min_w(0.0)
                .wrap(),
        )
        .child(text(s.i18n.t(s.locale, "app.onboarding.remoteUrlOptional")).font(type_::LABEL).color(c(t.text)))
        .child(input_box(
            forge_text_input(
                &s.init_remote_url_edit,
                "ws-init-remote",
                s.i18n.t(s.locale, "app.onboarding.remotePlaceholder"),
                13.0,
                t,
            )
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
            forge_text_input(&s.init_commit_msg_edit, "ws-init-commit-msg", "", 13.0, t)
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
    let mut body = col()
        .w_full()
        .min_w(0.0)
        .gap(10.0)
        .child(
            text(s.i18n.t(s.locale, "wsModal.publish.intro"))
                .font(type_::BODY)
                .color(c(t.text_muted))
                .w_full()
                .min_w(0.0)
                .wrap(),
        );

    let selected_acc = s
        .selected_publish_account_id
        .as_deref()
        .and_then(|id| s.account_overview.accounts.iter().find(|a| a.id == id))
        .or(s.active_account.as_ref())
        .or_else(|| s.account_overview.accounts.first());

    if !s.account_overview.accounts.is_empty() {
        body = body.child(
            text(s.i18n.t(s.locale, "wsModal.publish.targetAccountLabel"))
                .font(type_::LABEL)
                .color(c(t.text)),
        );
        let mut picker = row().w_full().flex_wrap().gap(6.0);
        for (i, acc) in s.account_overview.accounts.iter().enumerate() {
            let aid = acc.id.clone();
            let active = selected_acc.is_some_and(|sa| sa.id == acc.id);
            picker = picker.child(
                el().key(format!("pub-acc-{i}"))
                    .px(10.0)
                    .py(6.0)
                    .radius(t.radius_sm)
                    .fill(if active { c(t.bg_selected) } else { c(t.surface_elevated) })
                    .hover_fill(c(t.bg_hover))
                    .border(1.0, if active { c(t.accent) } else { c(t.border_muted) })
                    .cursor(Cursor::Pointer)
                    .on_press(move |s: &mut ForgeAppState| {
                        s.selected_publish_account_id = Some(aid.clone());
                    })
                    .child(
                        row()
                            .gap(6.0)
                            .items_center()
                            .child(avatar_chip(&acc.login, s.account_avatars.get(&acc.id), 20.0, false, t))
                            .child(text(format!("@{} · {}", acc.login, acc.host)).font(type_::BODY).color(c(t.text))),
                    ),
            );
        }
        body = body.child(picker);
    } else {
        body = body.child(
            row()
                .w_full()
                .padding(10.0)
                .justify_between()
                .items_center()
                .gap(8.0)
                .radius(t.radius_sm)
                .fill(c(t.warn_bg))
                .border(1.0, c(t.warn_border))
                .child(
                    text(s.i18n.t(s.locale, "wsModal.publish.noAccountNotice"))
                        .font(type_::BODY)
                        .color(c(t.warning))
                        .grow(1.0)
                        .min_w(0.0)
                        .wrap(),
                )
                .child(
                    secondary_btn("pub-connect-acc", s.i18n.t(s.locale, "wsModal.publish.connectAccountBtn"), t)
                        .on_press(|s: &mut ForgeAppState| s.open_accounts_modal()),
                ),
        );
    }

    body = body
        .child(text(s.i18n.t(s.locale, "wsModal.publish.nameLabel")).font(type_::LABEL).color(c(t.text)))
        .child(input_box(
            forge_text_input(&s.modal_input_1_edit, "publish-repo-name", "my-repository", 13.0, t)
                .autofocus()
                .on_edit(|s: &mut ForgeAppState| &mut s.modal_input_1_edit),
            false,
            t,
        ))
        .child(text(s.i18n.t(s.locale, "wsModal.publish.descLabel")).font(type_::LABEL).color(c(t.text)))
        .child(multiline_input_box(
            forge_multiline_input(
                &s.publish_desc_edit,
                "publish-repo-desc",
                s.i18n.t(s.locale, "wsModal.publish.descPlaceholder"),
                13.0,
                52.0,
                t,
            )
            .on_edit(|s: &mut ForgeAppState| &mut s.publish_desc_edit),
            56.0,
            120.0,
            false,
            t,
        ))
        .child(checkbox_row(
            "publish-vis-private-cb",
            s.i18n.t(s.locale, "wsModal.publish.privateLabel"),
            s.publish_private,
            t,
            |s| s.publish_private = !s.publish_private,
        ));

    modal_frame(
        "publish-repo",
        s.i18n.t(s.locale, "wsModal.titlePublish"),
        None,
        580.0,
        540.0,
        body,
        s.modal_error.as_deref(),
        Some(if s.publish_busy {
            s.i18n.t(s.locale, "wsModal.publish.publishingBtn")
        } else {
            s.i18n.t(s.locale, "wsModal.publish.publishBtn")
        }),
        Some(Box::new(|s: &mut ForgeAppState| {
            let name = s.modal_input_1_edit.text.trim().to_string();
            if name.is_empty() {
                s.modal_error = Some(s.i18n.t(s.locale, "wsModal.publish.nameRequired").into());
                return;
            }
            let desc = s.publish_desc_edit.text.trim().to_string();
            let params = PublishRepoParams {
                name,
                description: if desc.is_empty() { None } else { Some(desc) },
                private: s.publish_private,
            };
            let target_acc = s
                .selected_publish_account_id
                .as_deref()
                .and_then(|id| s.account_overview.accounts.iter().find(|a| a.id == id))
                .or(s.active_account.as_ref())
                .or_else(|| s.account_overview.accounts.first());
            let acc_id = target_acc.map(|a| a.id.clone());
            let host = target_acc.map(|a| a.host.clone());
            s.publish_repo_async(params, acc_id, host);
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
            let rname_edit = r.name.clone();
            let rname_save = r.name.clone();
            let rurl = r.url.clone();
            let rurl_edit_init = r.url.clone();
            let is_editing = s.editing_remote_name.as_deref() == Some(r.name.as_str());
            let mut row_btns = row().flex_wrap().gap(6.0).items_center();

            if is_ssh_remote_url(&rurl) {
                let https_url = convert_ssh_to_https_url(&rurl);
                if !https_url.is_empty() && https_url != rurl {
                    let rn = rname_conv.clone();
                    row_btns = row_btns.child(
                        secondary_btn(
                            format!("remote-https-{i}"),
                            s.i18n.t(s.locale, "sshModal.switchToHttps"),
                            t,
                        )
                        .on_press(move |s: &mut ForgeAppState| {
                            match forge_core::git::set_remote_url(&s.repo_path, &rn, &https_url) {
                                Ok(_) => {
                                    s.modal_error = None;
                                    s.refresh_repo();
                                }
                                Err(e) => s.modal_error = Some(e),
                            }
                        }),
                    );
                }
            } else if let Some(ssh_url) = convert_https_to_ssh_url(&rurl) {
                if ssh_url != rurl {
                    let rn = rname_conv.clone();
                    row_btns = row_btns.child(
                        secondary_btn(
                            format!("remote-ssh-{i}"),
                            s.i18n.t(s.locale, "sshModal.switchToSsh"),
                            t,
                        )
                        .on_press(move |s: &mut ForgeAppState| {
                            match forge_core::git::set_remote_url(&s.repo_path, &rn, &ssh_url) {
                                Ok(_) => {
                                    s.modal_error = None;
                                    s.refresh_repo();
                                }
                                Err(e) => s.modal_error = Some(e),
                            }
                        }),
                    );
                }
            }

            row_btns = row_btns
                .child(
                    secondary_btn(
                        format!("remote-edit-{i}"),
                        s.i18n.t(s.locale, "wsModal.remote.editUrlBtn"),
                        t,
                    )
                    .on_press(move |s: &mut ForgeAppState| {
                        if s.editing_remote_name.as_deref() == Some(rname_edit.as_str()) {
                            s.editing_remote_name = None;
                        } else {
                            s.editing_remote_name = Some(rname_edit.clone());
                            set_text_edit(&mut s.editing_remote_url_edit, &rurl_edit_init);
                            s.modal_error = None;
                        }
                    }),
                )
                .child(
                    danger_btn(format!("remote-del-{i}"), s.i18n.t(s.locale, "common.delete"), t)
                        .on_press(move |s: &mut ForgeAppState| {
                            let _ = forge_core::git::remove_remote(&s.repo_path, &rname_del);
                            s.refresh_repo();
                        }),
                );

            let mut item_col = col()
                .key(format!("remote-row-{i}"))
                .w_full()
                .min_w(0.0)
                .padding(10.0)
                .gap(8.0)
                .radius(t.radius_sm)
                .fill(c(t.surface_elevated))
                .border(1.0, c(t.border_muted))
                .child(
                    row()
                        .w_full()
                        .min_w(0.0)
                        .flex_wrap()
                        .gap(8.0)
                        .justify_between()
                        .items_center()
                        .child(
                            col()
                                .min_w(0.0)
                                .gap(2.0)
                                .grow(1.0)
                                .child(text(r.name.clone()).font(type_::BODY).color(c(t.text)))
                                .child(
                                    text(r.url.clone())
                                        .font(type_::LABEL)
                                        .color(c(t.text_muted))
                                        .truncate_middle(),
                                ),
                        )
                        .child(row_btns),
                );

            if is_editing {
                item_col = item_col.child(
                    row()
                        .w_full()
                        .min_w(0.0)
                        .gap(6.0)
                        .items_center()
                        .child(
                            input_box(
                                forge_text_input(
                                    &s.editing_remote_url_edit,
                                    "remote-edit-url-input",
                                    "https://github.com/user/repo.git",
                                    12.0,
                                    t,
                                )
                                .autofocus()
                                .on_edit(|s: &mut ForgeAppState| &mut s.editing_remote_url_edit),
                                false,
                                t,
                            )
                            .grow(1.0),
                        )
                        .child(
                            primary_btn(
                                format!("remote-save-{i}"),
                                s.i18n.t(s.locale, "common.save"),
                                false,
                                t,
                            )
                            .on_press(move |s: &mut ForgeAppState| {
                                let new_url = s.editing_remote_url_edit.text.trim().to_string();
                                if new_url.is_empty() {
                                    s.modal_error =
                                        Some(s.i18n.t(s.locale, "wsModal.remote.emptyUrl").into());
                                    return;
                                }
                                match forge_core::git::set_remote_url(&s.repo_path, &rname_save, &new_url) {
                                    Ok(_) => {
                                        s.editing_remote_name = None;
                                        s.modal_error = None;
                                        s.refresh_repo();
                                    }
                                    Err(e) => s.modal_error = Some(e),
                                }
                            }),
                        )
                        .child(
                            secondary_btn(
                                format!("remote-cancel-{i}"),
                                s.i18n.t(s.locale, "common.cancel"),
                                t,
                            )
                            .on_press(|s: &mut ForgeAppState| {
                                s.editing_remote_name = None;
                                s.modal_error = None;
                            }),
                        ),
                );
            }

            list = list.child(item_col);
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
                        forge_text_input(&s.modal_input_1_edit, "remote-add-name", "origin", 12.0, t)
                            .on_edit(|s: &mut ForgeAppState| &mut s.modal_input_1_edit),
                        false,
                        t,
                    )
                    .w(120.0),
                )
                .child(
                    input_box(
                        forge_text_input(
                            &s.modal_input_2_edit,
                            "remote-add-url",
                            "https://github.com/user/repo.git",
                            12.0,
                            t,
                        )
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
    let show_add = s.auth_adding_mode || s.account_overview.accounts.is_empty();
    let title = if show_add {
        s.i18n.t(s.locale, "wsModal.titleAuthAdd")
    } else {
        s.i18n.t(s.locale, "wsModal.titleAuthManager")
    };

    let mut body = col().w_full().min_w(0.0).gap(10.0);

    if !show_add {
        let count = s.account_overview.accounts.len();
        let count_msg = if count == 1 {
            s.i18n.t_with(s.locale, "wsModal.auth.accountsCountOne", &[("count", "1")])
        } else {
            s.i18n.t_with(
                s.locale,
                "wsModal.auth.accountsCountMany",
                &[("count", &count.to_string())],
            )
        };
        body = body.child(
            row()
                .w_full()
                .min_w(0.0)
                .flex_wrap()
                .justify_between()
                .items_center()
                .gap(8.0)
                .child(text(count_msg).font(type_::LABEL).color(c(t.text_muted)))
                .child(
                    secondary_btn("acc-add-btn", s.i18n.t(s.locale, "wsModal.auth.addAccountBtn"), t)
                        .on_press(|s: &mut ForgeAppState| {
                            s.auth_adding_mode = true;
                            s.modal_error = None;
                        }),
                ),
        );

        // Author mismatch banner
        if s.repo_status.is_some() {
            if let Some(acc) = &s.active_account {
                let acc_name = acc.name.clone().unwrap_or_else(|| acc.login.clone());
                let acc_email = acc
                    .email
                    .clone()
                    .unwrap_or_else(|| format!("{}@users.noreply.{}", acc.login, acc.host));
                if !acc_email.is_empty()
                    && (s.repo_config.user_email != acc_email
                        || (!acc_name.is_empty() && s.repo_config.user_name != acc_name))
                {
                    let n_apply = acc_name;
                    let e_apply = acc_email;
                    body = body.child(
                        row()
                            .key("acc-author-mismatch")
                            .w_full()
                            .min_w(0.0)
                            .flex_wrap()
                            .padding(8.0)
                            .gap(8.0)
                            .justify_between()
                            .items_center()
                            .radius(t.radius_sm)
                            .fill(c(t.warn_bg))
                            .border(1.0, c(t.warn_border))
                            .child(
                                text(format!(
                                    "{}@{}{}",
                                    s.i18n.t(s.locale, "wsModal.auth.authorMismatchPrefix"),
                                    acc.login,
                                    s.i18n.t(s.locale, "wsModal.auth.authorMismatchSuffix"),
                                ))
                                .font(type_::LABEL)
                                .color(c(t.warning)),
                            )
                            .child(
                                secondary_btn(
                                    "acc-apply-author-btn",
                                    s.i18n.t(s.locale, "wsModal.auth.applyToRepoBtn"),
                                    t,
                                )
                                .on_press(move |s: &mut ForgeAppState| {
                                    if forge_core::git::set_repo_config(&s.repo_path, &n_apply, &e_apply)
                                        .is_ok()
                                    {
                                        s.repo_config.user_name = n_apply.clone();
                                        s.repo_config.user_email = e_apply.clone();
                                        let msg = s.i18n.t_with(
                                            s.locale,
                                            "app.status.authorSynced",
                                            &[("name", &n_apply), ("email", &e_apply)],
                                        );
                                        s.set_status(msg, false);
                                    }
                                }),
                            ),
                    );
                }
            }
        }

        let mut list = col().w_full().min_w(0.0).gap(6.0);
        for (i, acc) in s.account_overview.accounts.iter().enumerate() {
            let is_active = s.active_account.as_ref().is_some_and(|a| a.id == acc.id);
            let is_default = s
                .account_overview
                .default_by_host
                .get(&acc.host)
                .is_some_and(|id| id == &acc.id);
            let acc_id_use = acc.id.clone();
            let acc_id_def = acc.id.clone();
            let acc_id_health = acc.id.clone();
            let acc_id_rm = acc.id.clone();
            let acc_host_upd = acc.host.clone();
            let acc_lbl_upd = acc.label.clone().unwrap_or_default();
            let acc_html = acc.html_url.clone();
            let prov = detect_provider_from_host(&acc.host);
            let health_status = s.account_health_map.get(&acc.id);
            let is_warn = health_status.is_some_and(|h| h != "valid" && h != "checking");

            let mut meta_row = row()
                .key(format!("acc-meta-{i}"))
                .w_full()
                .min_w(0.0)
                .flex_wrap()
                .gap(6.0)
                .items_center();
            meta_row = meta_row.child(
                text(format!("@{} · {}", acc.login, acc.host))
                    .font(type_::BODY)
                    .color(c(t.text))
                    .min_w(0.0)
                    .shrink()
                    .truncate(),
            );
            if is_active {
                meta_row = meta_row.child(badge_pill(
                    s.i18n.t(s.locale, "wsModal.auth.activeInRepoBadge"),
                    t.accent_soft,
                    t.text_accent,
                    t.accent,
                    t,
                ));
            }
            if is_default {
                meta_row = meta_row.child(badge_pill(
                    s.i18n.t(s.locale, "wsModal.auth.defaultBadge"),
                    t.bg_subtle,
                    t.text_secondary,
                    t.border_muted,
                    t,
                ));
            }
            if acc.memory_only {
                meta_row = meta_row.child(badge_pill(
                    s.i18n.t(s.locale, "wsModal.auth.memorySessionBadge"),
                    t.warn_bg,
                    t.warning,
                    t.warn_border,
                    t,
                ));
            }
            if let Some(hs) = health_status {
                let lbl = match hs.as_str() {
                    "checking" => s.i18n.t(s.locale, "wsModal.auth.checkingSessionBtn"),
                    "expired" => s.i18n.t(s.locale, "wsModal.auth.expiredBadge"),
                    "sso" | "sso_required" => s.i18n.t(s.locale, "wsModal.auth.ssoRequiredBadge"),
                    _ => hs.as_str(),
                };
                meta_row = meta_row.child(badge_pill(
                    lbl,
                    if is_warn { t.warn_bg } else { t.diff_add_bg },
                    if is_warn { t.warning } else { t.diff_add_text },
                    if is_warn { t.warn_border } else { t.border_muted },
                    t,
                ));
            }

            let mut btns = row().w_full().flex_wrap().gap(6.0).items_center();
            btns = btns.child(
                secondary_btn(
                    format!("acc-health-{i}"),
                    if health_status.map(String::as_str) == Some("checking") {
                        s.i18n.t(s.locale, "wsModal.auth.checkingSessionBtn")
                    } else {
                        s.i18n.t(s.locale, "wsModal.auth.checkSessionBtn")
                    },
                    t,
                )
                .on_press(move |s: &mut ForgeAppState| s.check_account_health_async(&acc_id_health)),
            );
            if s.repo_status.is_some() && !is_active {
                btns = btns.child(
                    secondary_btn(
                        format!("acc-use-{i}"),
                        s.i18n.t(s.locale, "wsModal.auth.useInRepoBtn"),
                        t,
                    )
                    .on_press(move |s: &mut ForgeAppState| {
                        if let Ok(ov) = s.account_manager.bind_repo(&s.repo_path, &acc_id_use) {
                            s.account_overview = ov;
                            s.refresh_repo();
                            let msg = s.i18n.t(s.locale, "wsModal.auth.boundRepo").to_string();
                            s.set_status(msg, false);
                        }
                    }),
                );
            }
            if !is_default {
                btns = btns.child(
                    secondary_btn(
                        format!("acc-def-{i}"),
                        s.i18n.t(s.locale, "wsModal.auth.setDefaultBtn"),
                        t,
                    )
                    .on_press(move |s: &mut ForgeAppState| {
                        if let Ok(ov) = s.account_manager.set_default(&acc_id_def, Some(&s.repo_path)) {
                            s.account_overview = ov;
                            s.refresh_repo();
                            let msg = s.i18n.t(s.locale, "wsModal.auth.defaultUpdated").to_string();
                            s.set_status(msg, false);
                        }
                    }),
                );
            }
            btns = btns.child(
                secondary_btn(
                    format!("acc-upd-{i}"),
                    s.i18n.t(s.locale, "wsModal.auth.updateTokenBtn"),
                    t,
                )
                .on_press(move |s: &mut ForgeAppState| {
                    s.auth_provider = prov;
                    s.auth_is_enterprise = prov == HostingProvider::Github && acc_host_upd != "github.com";
                    s.auth_method_tab = 0;
                    s.auth_adding_mode = true;
                    set_text_edit(&mut s.auth_host_edit, &acc_host_upd);
                    set_text_edit(&mut s.auth_label_edit, &acc_lbl_upd);
                    set_text_edit(&mut s.auth_pat_edit, "");
                }),
            );
            if let Some(url) = acc_html {
                btns = btns.child(
                    secondary_btn(
                        format!("acc-prof-{i}"),
                        s.i18n.t(s.locale, "wsModal.auth.profileBtn"),
                        t,
                    )
                    .on_press(move |_s: &mut ForgeAppState| {
                        let _ = crate::platform::open_external(&url);
                    }),
                );
            }
            btns = btns.child(
                danger_btn(format!("acc-rm-{i}"), s.i18n.t(s.locale, "common.delete"), t).on_press(
                    move |s: &mut ForgeAppState| {
                        if let Ok(ov) = s.account_manager.remove_account(&acc_id_rm, Some(&s.repo_path)) {
                            s.account_overview = ov;
                            s.refresh_repo();
                        }
                    },
                ),
            );

            list = list.child(
                col()
                    .key(format!("account-row-{i}"))
                    .w_full()
                    .min_w(0.0)
                    .padding(10.0)
                    .gap(8.0)
                    .radius(t.radius_sm)
                    .fill(if is_active { c(t.bg_selected) } else { c(t.surface_elevated) })
                    .border(1.0, if is_active { c(t.accent) } else { c(t.border_muted) })
                    .child(
                        row()
                            .w_full()
                            .min_w(0.0)
                            .gap(10.0)
                            .items_center()
                            .child(avatar_chip(
                                &acc.login,
                                s.account_avatars.get(&acc.id),
                                32.0,
                                is_warn,
                                t,
                            ))
                            .child(
                                col()
                                    .min_w(0.0)
                                    .grow(1.0)
                                    .gap(2.0)
                                    .child(meta_row)
                                    .child(
                                        text(acc.label.clone().unwrap_or_else(|| {
                                            acc.email.clone().unwrap_or_else(|| acc.host.clone())
                                        }))
                                        .font(type_::LABEL)
                                        .color(c(t.text_muted))
                                        .truncate(),
                                    ),
                            ),
                    )
                    .child(btns),
            );
        }
        body = body.child(list);
    } else {
        // Add / Connect Git Account Form
        if !s.account_overview.accounts.is_empty() {
            body = body.child(
                row().w_full().child(
                    secondary_btn(
                        "acc-back-btn",
                        s.i18n.t(s.locale, "wsModal.auth.backToAccountsBtn"),
                        t,
                    )
                    .on_press(|s: &mut ForgeAppState| {
                        s.auth_adding_mode = false;
                        s.modal_error = None;
                    }),
                ),
            );
        }

        // Hosting Provider Selector
        let provider_tabs = row()
            .w_full()
            .flex_wrap()
            .gap(6.0)
            .child(
                control_btn("auth-prov-github", "GitHub", s.auth_provider == HostingProvider::Github, t)
                    .on_press(|s: &mut ForgeAppState| {
                        s.auth_provider = HostingProvider::Github;
                        s.auth_is_enterprise = false;
                        set_text_edit(&mut s.auth_host_edit, "github.com");
                    }),
            )
            .child(
                control_btn(
                    "auth-prov-gitlab",
                    s.i18n.t(s.locale, "wsModal.auth.serverGitlab"),
                    s.auth_provider == HostingProvider::Gitlab,
                    t,
                )
                .on_press(|s: &mut ForgeAppState| {
                    s.auth_provider = HostingProvider::Gitlab;
                    s.auth_is_enterprise = false;
                    s.auth_method_tab = 0;
                    set_text_edit(&mut s.auth_host_edit, "gitlab.com");
                }),
            )
            .child(
                control_btn(
                    "auth-prov-bitbucket",
                    s.i18n.t(s.locale, "wsModal.auth.serverBitbucket"),
                    s.auth_provider == HostingProvider::Bitbucket,
                    t,
                )
                .on_press(|s: &mut ForgeAppState| {
                    s.auth_provider = HostingProvider::Bitbucket;
                    s.auth_is_enterprise = false;
                    s.auth_method_tab = 0;
                    set_text_edit(&mut s.auth_host_edit, "bitbucket.org");
                }),
            )
            .child(
                control_btn(
                    "auth-prov-azure",
                    s.i18n.t(s.locale, "wsModal.auth.serverAzure"),
                    s.auth_provider == HostingProvider::AzureDevops,
                    t,
                )
                .on_press(|s: &mut ForgeAppState| {
                    s.auth_provider = HostingProvider::AzureDevops;
                    s.auth_is_enterprise = false;
                    s.auth_method_tab = 0;
                    set_text_edit(&mut s.auth_host_edit, "dev.azure.com");
                }),
            );

        body = body
            .child(text(s.i18n.t(s.locale, "wsModal.auth.providerLabel")).font(type_::LABEL).color(c(t.text)))
            .child(provider_tabs);

        if s.auth_provider == HostingProvider::Github {
            body = body.child(
                row()
                    .w_full()
                    .gap(6.0)
                    .child(
                        control_btn(
                            "auth-srv-pub",
                            s.i18n.t(s.locale, "wsModal.auth.serverGithub"),
                            !s.auth_is_enterprise,
                            t,
                        )
                        .on_press(|s: &mut ForgeAppState| {
                            s.auth_is_enterprise = false;
                            set_text_edit(&mut s.auth_host_edit, "github.com");
                        }),
                    )
                    .child(
                        control_btn(
                            "auth-srv-ent",
                            s.i18n.t(s.locale, "wsModal.auth.serverEnterprise"),
                            s.auth_is_enterprise,
                            t,
                        )
                        .on_press(|s: &mut ForgeAppState| {
                            s.auth_is_enterprise = true;
                            if s.auth_host_edit.text.trim() == "github.com" {
                                set_text_edit(&mut s.auth_host_edit, "");
                            }
                        }),
                    ),
            );
        }

        let show_host_input = s.auth_provider != HostingProvider::Github || s.auth_is_enterprise;
        let mut host_label_row = row().w_full().min_w(0.0).flex_wrap().gap(8.0);
        if show_host_input {
            host_label_row = host_label_row.child(
                col()
                    .min_w(160.0)
                    .grow(1.0)
                    .gap(4.0)
                    .child(
                        text(s.i18n.t(s.locale, "wsModal.auth.providerHostLabel"))
                            .font(type_::LABEL)
                            .color(c(t.text_muted)),
                    )
                    .child(input_box(
                        forge_text_input(
                            &s.auth_host_edit,
                            "auth-host-input",
                            s.i18n.t(s.locale, "wsModal.auth.enterpriseUrlPlaceholder"),
                            12.0,
                            t,
                        )
                        .on_edit(|s: &mut ForgeAppState| &mut s.auth_host_edit),
                        false,
                        t,
                    )),
            );
        }
        host_label_row = host_label_row.child(
            col()
                .min_w(150.0)
                .grow(1.0)
                .gap(4.0)
                .child(
                    text(s.i18n.t(s.locale, "wsModal.auth.labelOptional"))
                        .font(type_::LABEL)
                        .color(c(t.text_muted)),
                )
                .child(input_box(
                    forge_text_input(
                        &s.auth_label_edit,
                        "auth-label-input",
                        s.i18n.t(s.locale, "wsModal.auth.labelExamplePlaceholder"),
                        12.0,
                        t,
                    )
                    .on_edit(|s: &mut ForgeAppState| &mut s.auth_label_edit),
                    false,
                    t,
                )),
        );
        body = body.child(host_label_row);

        // Auth method tabs (GitHub has 3; other providers use PAT)
        if s.auth_provider == HostingProvider::Github {
            body = body.child(
                row()
                    .w_full()
                    .flex_wrap()
                    .gap(6.0)
                    .child(
                        control_btn(
                            "auth-tab-pat",
                            s.i18n.t(s.locale, "wsModal.auth.tabToken"),
                            s.auth_method_tab == 0,
                            t,
                        )
                        .on_press(|s: &mut ForgeAppState| s.auth_method_tab = 0),
                    )
                    .child(
                        control_btn(
                            "auth-tab-oauth",
                            s.i18n.t(s.locale, "wsModal.auth.tabOauth"),
                            s.auth_method_tab == 1,
                            t,
                        )
                        .on_press(|s: &mut ForgeAppState| s.auth_method_tab = 1),
                    )
                    .child(
                        control_btn(
                            "auth-tab-import",
                            s.i18n.t(s.locale, "wsModal.auth.tabImport"),
                            s.auth_method_tab == 2,
                            t,
                        )
                        .on_press(|s: &mut ForgeAppState| {
                            s.auth_method_tab = 2;
                            let h = if s.auth_is_enterprise && !s.auth_host_edit.text.trim().is_empty() {
                                s.auth_host_edit.text.trim().to_string()
                            } else {
                                "github.com".into()
                            };
                            s.scan_local_sessions_async(h);
                        }),
                    ),
            );
        }

        let current_method = if s.auth_provider == HostingProvider::Github {
            s.auth_method_tab
        } else {
            0
        };

        let target_host_disp = {
            let raw = s.auth_host_edit.text.trim();
            if raw.is_empty() {
                match s.auth_provider {
                    HostingProvider::Github => "github.com".to_string(),
                    HostingProvider::Gitlab => "gitlab.com".to_string(),
                    HostingProvider::Bitbucket => "bitbucket.org".to_string(),
                    HostingProvider::AzureDevops => "dev.azure.com".to_string(),
                }
            } else {
                raw.to_string()
            }
        };
        let prov_label = match s.auth_provider {
            HostingProvider::Github => "GitHub",
            HostingProvider::Gitlab => "GitLab",
            HostingProvider::Bitbucket => "Bitbucket",
            HostingProvider::AzureDevops => "Azure DevOps",
        };

        match current_method {
            0 => {
                let token_url = match s.auth_provider {
                    HostingProvider::Github => format!("https://{target_host_disp}/settings/tokens/new?scopes=repo,read:user,user:email"),
                    HostingProvider::Gitlab => format!("https://{target_host_disp}/-/user_settings/personal_access_tokens"),
                    HostingProvider::Bitbucket => "https://bitbucket.org/account/settings/app-passwords/".to_string(),
                    HostingProvider::AzureDevops => "https://dev.azure.com/_usersSettings/tokens".to_string(),
                };
                let guide_url = token_url.clone();
                body = body
                    .child(
                        col()
                            .w_full()
                            .padding(10.0)
                            .gap(4.0)
                            .radius(t.radius_sm)
                            .fill(c(t.bg_subtle))
                            .border(1.0, c(t.border_muted))
                            .child(
                                text(s.i18n.t_with(
                                    s.locale,
                                    "wsModal.auth.providerPatGuideTitle",
                                    &[("provider", prov_label)],
                                ))
                                .font(type_::LABEL)
                                .color(c(t.text)),
                            )
                            .child(
                                text(if s.auth_provider == HostingProvider::Github {
                                    format!(
                                        "{}repo, read:user, user:email{}",
                                        s.i18n.t(s.locale, "wsModal.auth.patGuideStep1Prefix"),
                                        s.i18n.t(s.locale, "wsModal.auth.patGuideStep1Suffix"),
                                    )
                                } else {
                                    s.i18n.t_with(
                                        s.locale,
                                        "wsModal.auth.patGuideGeneric",
                                        &[("provider", prov_label)],
                                    )
                                })
                                .font(type_::LABEL)
                                .color(c(t.text_muted)),
                            )
                            .child(
                                link_btn(
                                    "auth-open-token-guide",
                                    s.i18n.t_with(
                                        s.locale,
                                        "wsModal.auth.providerTokenGuideLink",
                                        &[("provider", prov_label)],
                                    ),
                                    t,
                                )
                                .on_press(move |_: &mut ForgeAppState| {
                                    let _ = crate::platform::open_external(&guide_url);
                                }),
                            ),
                    )
                    .child(
                        row()
                            .w_full()
                            .gap(6.0)
                            .items_center()
                            .child(
                                input_box(
                                    forge_text_input(
                                        &s.auth_pat_edit,
                                        "auth-pat-input",
                                        &s.i18n.t_with(
                                            s.locale,
                                            "wsModal.auth.providerPatPlaceholder",
                                            &[("provider", prov_label)],
                                        ),
                                        12.0,
                                        t,
                                    )
                                    .on_edit(|s: &mut ForgeAppState| &mut s.auth_pat_edit),
                                    false,
                                    t,
                                )
                                .grow(1.0),
                            )
                            .child(
                                secondary_btn(
                                    "auth-pat-show-btn",
                                    if s.auth_show_pat {
                                        s.i18n.t(s.locale, "wsModal.auth.hidePat")
                                    } else {
                                        s.i18n.t(s.locale, "wsModal.auth.showPat")
                                    },
                                    t,
                                )
                                .on_press(|s: &mut ForgeAppState| {
                                    s.auth_show_pat = !s.auth_show_pat;
                                    s.auth_pat_edit.set_revealed(s.auth_show_pat);
                                }),
                            ),
                    )
                    .child(
                        row()
                            .w_full()
                            .flex_wrap()
                            .gap(8.0)
                            .child(
                                primary_btn(
                                    "auth-pat-save-btn",
                                    if s.auth_busy {
                                        s.i18n.t(s.locale, "wsModal.auth.verifying")
                                    } else {
                                        s.i18n.t(s.locale, "wsModal.auth.verifyAndSaveBtn")
                                    },
                                    s.auth_busy,
                                    t,
                                )
                                .on_press(|s: &mut ForgeAppState| {
                                    let tok = s.auth_pat_edit.text.trim().to_string();
                                    if tok.is_empty() {
                                        s.modal_error =
                                            Some(s.i18n.t(s.locale, "wsModal.auth.patRequired").into());
                                        return;
                                    }
                                    let host = s.auth_host_edit.text.trim().to_string();
                                    let host_use = if host.is_empty() {
                                        match s.auth_provider {
                                            HostingProvider::Github => "github.com".to_string(),
                                            HostingProvider::Gitlab => "gitlab.com".to_string(),
                                            HostingProvider::Bitbucket => "bitbucket.org".to_string(),
                                            HostingProvider::AzureDevops => "dev.azure.com".to_string(),
                                        }
                                    } else {
                                        host
                                    };
                                    let lbl = s.auth_label_edit.text.trim().to_string();
                                    let lbl_opt = if lbl.is_empty() { None } else { Some(lbl) };
                                    let prov = s.auth_provider;
                                    s.connect_provider_pat_async(prov, host_use, tok, lbl_opt, false);
                                }),
                            )
                            .child(if s.auth_keyring_unavailable {
                                secondary_btn(
                                    "auth-pat-mem-btn",
                                    s.i18n.t(s.locale, "wsModal.auth.saveMemoryOnlyBtn"),
                                    t,
                                )
                                .on_press(|s: &mut ForgeAppState| {
                                    let tok = s.auth_pat_edit.text.trim().to_string();
                                    if tok.is_empty() {
                                        return;
                                    }
                                    let host = s.auth_host_edit.text.trim().to_string();
                                    let lbl = s.auth_label_edit.text.trim().to_string();
                                    let lbl_opt = if lbl.is_empty() { None } else { Some(lbl) };
                                    let prov = s.auth_provider;
                                    s.connect_provider_pat_async(prov, host, tok, lbl_opt, true);
                                })
                            } else {
                                el().size(1.0, 1.0)
                            }),
                    );
                if let Some(sso_url) = s.auth_sso_notice_url.clone() {
                    body = body.child(
                        row()
                            .w_full()
                            .padding(8.0)
                            .justify_between()
                            .items_center()
                            .gap(8.0)
                            .radius(t.radius_sm)
                            .fill(c(t.warn_bg))
                            .border(1.0, c(t.warn_border))
                            .child(
                                text(s.i18n.t(s.locale, "wsModal.auth.ssoNotice"))
                                    .font(type_::LABEL)
                                    .color(c(t.warning))
                                    .grow(1.0)
                                    .min_w(0.0)
                                    .wrap(),
                            )
                            .child(
                                secondary_btn(
                                    "auth-sso-btn",
                                    s.i18n.t(s.locale, "wsModal.auth.authorizeSsoBtn"),
                                    t,
                                )
                                .on_press(move |_: &mut ForgeAppState| {
                                    let _ = crate::platform::open_external(&sso_url);
                                }),
                            ),
                    );
                }
            }
            1 => {
                // GitHub OAuth Device Flow
                body = body
                    .child(
                        text(format!(
                            "{}Device Flow{}",
                            s.i18n.t(s.locale, "wsModal.auth.oauthInfoPrefix"),
                            s.i18n.t(s.locale, "wsModal.auth.oauthInfoSuffix")
                        ))
                        .font(type_::LABEL)
                        .color(c(t.text_muted)),
                    )
                    .child(
                        row()
                            .w_full()
                            .gap(6.0)
                            .items_center()
                            .child(
                                input_box(
                                    forge_text_input(
                                        &s.oauth_client_id_edit,
                                        "auth-oauth-cid-input",
                                        "Ov23li...",
                                        12.0,
                                        t,
                                    )
                                    .on_edit(|s: &mut ForgeAppState| &mut s.oauth_client_id_edit),
                                    false,
                                    t,
                                )
                                .grow(1.0),
                            )
                            .child(
                                link_btn(
                                    "auth-oauth-dev-btn",
                                    s.i18n.t(s.locale, "wsModal.auth.openDevSettingsBtn"),
                                    t,
                                )
                                .on_press(move |_: &mut ForgeAppState| {
                                    let _ = crate::platform::open_external(&format!(
                                        "https://{target_host_disp}/settings/developers"
                                    ));
                                }),
                            ),
                    )
                    .child(
                        primary_btn(
                            "auth-oauth-start-btn",
                            s.i18n.t(s.locale, "wsModal.auth.requestCodeBtn"),
                            s.auth_busy,
                            t,
                        )
                        .on_press(|s: &mut ForgeAppState| {
                            let cid = s.oauth_client_id_edit.text.trim().to_string();
                            if cid.is_empty() {
                                s.modal_error =
                                    Some(s.i18n.t(s.locale, "wsModal.auth.oauthClientRequired").into());
                                return;
                            }
                            let host = if s.auth_is_enterprise {
                                let h = s.auth_host_edit.text.trim().to_string();
                                if h.is_empty() { None } else { Some(h) }
                            } else {
                                None
                            };
                            s.start_github_device_flow_async(host, cid);
                        }),
                    );

                if let Some(df) = s.oauth_device_flow.clone() {
                    let user_code = df.user_code.clone();
                    let copy_code = user_code.clone();
                    let ver_uri = df.verification_uri.clone();
                    body = body.child(
                        col()
                            .w_full()
                            .padding(12.0)
                            .gap(6.0)
                            .radius(t.radius_sm)
                            .fill(c(t.bg_selected))
                            .border(1.0, c(t.accent))
                            .child(
                                text(s.i18n.t(s.locale, "wsModal.auth.enterCodePrompt"))
                                    .font(type_::LABEL)
                                    .color(c(t.text))
                                    .w_full()
                                    .min_w(0.0)
                                    .wrap(),
                            )
                            .child(
                                row()
                                    .gap(8.0)
                                    .items_center()
                                    .child(text(user_code).font(type_::TITLE).color(c(t.text_accent)))
                                    .child(
                                        secondary_btn(
                                            "auth-oauth-copy-code",
                                            if s.oauth_copied {
                                                s.i18n.t(s.locale, "wsModal.auth.copied")
                                            } else {
                                                s.i18n.t(s.locale, "wsModal.auth.copyCode")
                                            },
                                            t,
                                        )
                                        .on_press(move |s: &mut ForgeAppState, tx: &mut rune::Tx| {
                                            tx.copy(copy_code.clone());
                                            s.oauth_copied = true;
                                        }),
                                    ),
                            )
                            .child(
                                link_btn(
                                    "auth-oauth-reopen",
                                    s.i18n.t_with(
                                        s.locale,
                                        "wsModal.auth.reopenUrl",
                                        &[("url", &ver_uri)],
                                    ),
                                    t,
                                )
                                .on_press(move |_: &mut ForgeAppState| {
                                    let _ = crate::platform::open_external(&ver_uri);
                                }),
                            ),
                    );
                }
            }
            _ => {
                // Import Session (gh CLI + .git-credentials)
                let h_scan = target_host_disp.clone();
                body = body.child(
                    row()
                        .w_full()
                        .justify_between()
                        .items_center()
                        .child(
                            text(format!(
                                "{}gh{} ~/.git-credentials{}{}",
                                s.i18n.t(s.locale, "wsModal.auth.importIntroPrefix"),
                                s.i18n.t(s.locale, "wsModal.auth.importIntroMid"),
                                s.i18n.t(s.locale, "wsModal.auth.importIntroPost"),
                                h_scan,
                            ))
                            .font(type_::LABEL)
                            .color(c(t.text_muted)),
                        )
                        .child(
                            secondary_btn(
                                "auth-import-rescan",
                                if s.scanning_local_sessions {
                                    s.i18n.t(s.locale, "wsModal.auth.scanning")
                                } else {
                                    s.i18n.t(s.locale, "wsModal.auth.rescan")
                                },
                                t,
                            )
                            .on_press(move |s: &mut ForgeAppState| {
                                s.scan_local_sessions_async(h_scan.clone());
                            }),
                        ),
                );
                for (di, det) in s.detected_local_sessions.iter().enumerate() {
                    let src = det.source.clone();
                    let host_det = det.host.clone();
                    body = body.child(
                        row()
                            .key(format!("acc-det-{di}"))
                            .w_full()
                            .padding(8.0)
                            .justify_between()
                            .items_center()
                            .radius(t.radius_sm)
                            .fill(c(t.surface_elevated))
                            .border(1.0, c(t.border_muted))
                            .child(text(det.display.clone()).font(type_::BODY).color(c(t.text)).min_w(0.0).grow(1.0).truncate())
                            .child(
                                primary_btn(
                                    format!("acc-det-imp-{di}"),
                                    s.i18n.t(s.locale, "wsModal.auth.importAndVerify"),
                                    s.auth_busy,
                                    t,
                                )
                                .on_press(move |s: &mut ForgeAppState| {
                                    let lbl = s.auth_label_edit.text.trim().to_string();
                                    s.import_local_session_async(
                                        host_det.clone(),
                                        src.clone(),
                                        if lbl.is_empty() { None } else { Some(lbl) },
                                        false,
                                    );
                                }),
                            ),
                    );
                }
                body = body.child(
                    row()
                        .w_full()
                        .flex_wrap()
                        .gap(8.0)
                        .child(
                            secondary_btn(
                                "acc-import-gh",
                                s.i18n.t(s.locale, "wsModal.auth.importGhCliBtn"),
                                t,
                            )
                            .on_press(|s: &mut ForgeAppState| {
                                let host = if s.auth_host_edit.text.trim().is_empty() {
                                    "github.com".to_string()
                                } else {
                                    s.auth_host_edit.text.trim().to_string()
                                };
                                s.import_local_session_async(host, LocalSessionSource::GhCli, None, false);
                            }),
                        )
                        .child(
                            secondary_btn(
                                "acc-import-cred",
                                s.i18n.t(s.locale, "wsModal.auth.importGitCredBtn"),
                                t,
                            )
                            .on_press(|s: &mut ForgeAppState| {
                                let host = if s.auth_host_edit.text.trim().is_empty() {
                                    "github.com".to_string()
                                } else {
                                    s.auth_host_edit.text.trim().to_string()
                                };
                                s.import_local_session_async(
                                    host,
                                    LocalSessionSource::GitCredentials,
                                    None,
                                    false,
                                );
                            }),
                        ),
                );
            }
        }
    }

    modal_frame(
        "accounts",
        title,
        None,
        700.0,
        620.0,
        body,
        s.modal_error.as_deref(),
        None,
        None,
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
            .child(info_card(s.i18n.t(s.locale, "wsModal.diag.gitVersionLabel"), &diag.git_version));
        if s.repo_status.is_some() {
            let fmt_label = if s.repo_config.object_format.eq_ignore_ascii_case("sha256") {
                "SHA-256"
            } else {
                "SHA-1"
            };
            body = body.child(info_card(
                s.i18n.t(s.locale, "wsModal.init.objectFormatLabel"),
                fmt_label,
            ));
        }
        body = body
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
        body = body.child(text(s.i18n.t(s.locale, "uiText.loadingDiagnostics")).font(type_::BODY).color(c(t.text_muted)));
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
    let logs_empty = s.error_logs.is_empty();
    let mut body = col().w_full().min_w(0.0).gap(8.0).child(
        row()
            .w_full()
            .justify_between()
            .items_center()
            .child(
                text(format!("{} ({})", s.i18n.t(s.locale, "wsModal.titleLogs"), s.error_logs.len()))
                    .font(type_::LABEL)
                    .color(c(t.text_muted)),
            )
            .child(
                icon_btn(
                    "logs-copy-all-btn",
                    Icon::Copy,
                    s.i18n.t(s.locale, "wsModal.logs.copyBtn"),
                    false,
                    logs_empty,
                    t,
                )
                .on_press(|s: &mut ForgeAppState, tx: &mut rune::Tx| {
                    tx.copy(s.format_all_error_logs());
                    let msg = s.i18n.t(s.locale, "wsModal.logs.copiedStatus").to_string();
                    s.set_status(msg, false);
                }),
            ),
    );
    if logs_empty {
        body = body.child(
            el().w_full()
                .padding(24.0)
                .center()
                .child(text(s.i18n.t(s.locale, "wsModal.logs.emptyState")).font(type_::BODY).color(c(t.text_muted))),
        );
    } else {
        let mut logs_col = col().w_full().min_w(0.0).gap(6.0);
        for (i, err) in s.error_logs.iter().enumerate() {
            logs_col = logs_col.child(
                el().key(format!("err-log-{i}"))
                    .w_full()
                    .min_w(0.0)
                    .padding(8.0)
                    .radius(t.radius_sm)
                    .fill(c(t.danger_bg))
                    .border(1.0, c(t.danger_border))
                    .child(text(err.clone()).font(type_::LABEL).color(c(t.deleted)).wrap().wrap_anywhere()),
            );
        }
        body = body.child(logs_col);
    }

    modal_frame(
        "app-logs",
        s.i18n.t(s.locale, "wsModal.titleLogs"),
        None,
        640.0,
        520.0,
        body,
        s.modal_error.as_deref(),
        if logs_empty {
            None
        } else {
            Some(s.i18n.t(s.locale, "wsModal.logs.clearBtn"))
        },
        if logs_empty {
            None
        } else {
            Some(Box::new(|s: &mut ForgeAppState| {
                s.error_logs.clear();
                crate::state::clear_app_log_file();
            }))
        },
        Some(s.i18n.t(s.locale, "common.close")),
        t,
    )
}

pub fn workspace_tools_modal(s: &ForgeAppState, t: ForgeTokens) -> El {
    let tools_q = s.tools_search_edit.text.trim().to_ascii_lowercase();
    let tabs = row()
        .w_full()
        .flex_wrap()
        .gap(6.0)
        .items_center()
        .child(
            control_btn_icon("tools-tab-reflog", Icon::History, s.i18n.t(s.locale, "tools.tabReflog"), s.tools_tab == ToolsModalTab::Reflog, t)
                .on_press(|s: &mut ForgeAppState| s.open_tools_modal(ToolsModalTab::Reflog)),
        )
        .child(
            control_btn_icon("tools-tab-submodules", Icon::Folder, s.i18n.t(s.locale, "tools.tabSubmodules"), s.tools_tab == ToolsModalTab::Submodules, t)
                .on_press(|s: &mut ForgeAppState| s.open_tools_modal(ToolsModalTab::Submodules)),
        )
        .child(
            control_btn_icon("tools-tab-worktrees", Icon::Branch, s.i18n.t(s.locale, "tools.tabWorktrees"), s.tools_tab == ToolsModalTab::Worktrees, t)
                .on_press(|s: &mut ForgeAppState| s.open_tools_modal(ToolsModalTab::Worktrees)),
        )
        .child(
            control_btn_icon("tools-tab-maint", Icon::Sliders, s.i18n.t(s.locale, "uiText.maintenance"), s.tools_tab == ToolsModalTab::Maintenance, t)
                .on_press(|s: &mut ForgeAppState| s.tools_tab = ToolsModalTab::Maintenance),
        );

    let search_bar = input_box(
        row()
            .w_full()
            .min_w(0.0)
            .items_center()
            .pl(8.0)
            .gap(4.0)
            .child(icon(Icon::Search, 12.0, t.text_muted))
            .child(
                forge_text_input(&s.tools_search_edit, "tools-search-input", s.i18n.t(s.locale, "uiText.filterEntriesPlaceholder"), 12.0, t)
                    .on_edit(|s: &mut ForgeAppState| &mut s.tools_search_edit)
                    .grow(1.0),
            ),
        false,
        t,
    );

    let mut content = col().w_full().min_w(0.0).gap(6.0).max_h(340.0).scroll(ScrollSpec::default());
    match s.tools_tab {
        ToolsModalTab::Reflog => {
            if s.reflog_entries.is_empty() {
                content = content.child(text(s.i18n.t(s.locale, "tools.reflogEmpty")).font(type_::BODY).color(c(t.text_muted)));
            } else {
                for (i, entry) in s.reflog_entries.iter().enumerate() {
                    if !tools_q.is_empty()
                        && !entry.selector.to_ascii_lowercase().contains(&tools_q)
                        && !entry.message.to_ascii_lowercase().contains(&tools_q)
                        && !entry.sha.to_ascii_lowercase().contains(&tools_q)
                    {
                        continue;
                    }
                    let sha = entry.sha.clone();
                    let sha_h = entry.sha.clone();
                    content = content.child(
                        row()
                            .key(format!("reflog-row-{i}"))
                            .w_full()
                            .flex_wrap()
                            .padding(8.0)
                            .gap(8.0)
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
                                    .child(badge_pill(entry.selector.clone(), t.bg_subtle, t.text_accent, t.border_muted, t))
                                    .child(text(entry.message.clone()).font(type_::BODY).color(c(t.text)).truncate()),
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
                    if !tools_q.is_empty() && !sub.path.to_ascii_lowercase().contains(&tools_q) {
                        continue;
                    }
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
                let br_disp = wt.branch.clone().unwrap_or_else(|| "(detached)".into());
                if !tools_q.is_empty()
                    && !wt.path.to_ascii_lowercase().contains(&tools_q)
                    && !br_disp.to_ascii_lowercase().contains(&tools_q)
                {
                    continue;
                }
                let wp = wt.path.clone();
                content = content.child(
                    row()
                        .key(format!("tools-wt-{i}"))
                        .w_full()
                        .flex_wrap()
                        .padding(8.0)
                        .justify_between()
                        .items_center()
                        .radius(t.radius_sm)
                        .fill(c(t.surface_elevated))
                        .border(1.0, c(t.border_muted))
                        .child(
                            col()
                                .min_w(0.0)
                                .gap(2.0)
                                .child(text(br_disp).font(type_::BODY).color(c(t.text)))
                                .child(text(wt.path.clone()).font(type_::LABEL).color(c(t.text_muted)).truncate_middle()),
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
                        .flex_wrap()
                        .gap(8.0)
                        .child(
                            secondary_btn("maint-clear-lock", s.i18n.t(s.locale, "uiText.clearIndexLock"), t)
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

    let body = col().w_full().gap(10.0).child(tabs).child(search_bar).child(content);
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
                        .min_w(0.0)
                        .grow(1.0)
                        .gap(2.0)
                        .child(text(wt.branch.clone().unwrap_or_else(|| "(detached)".into())).font(type_::BODY).color(c(t.text)).truncate())
                        .child(text(wt.path.clone()).font(type_::LABEL).color(c(t.text_muted)).truncate_middle()),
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
            forge_text_input(
                &s.modal_input_1_edit,
                "modal-input-1",
                s.i18n.t(s.locale, "tools.worktreePathPlaceholder"),
                13.0,
                t,
            )
            .on_edit(|s: &mut ForgeAppState| &mut s.modal_input_1_edit),
            false,
            t,
        ))
        .child(input_box(
            forge_text_input(
                &s.modal_input_2_edit,
                "modal-input-2",
                s.i18n.t(s.locale, "tools.worktreeBranchPlaceholder"),
                13.0,
                t,
            )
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
                s.modal_error = Some(s.i18n.t(s.locale, "uiText.worktreeFieldsRequired").to_string());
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
                    .child(text(st.clone()).font(type_::BODY).color(c(t.text)).min_w(0.0).truncate())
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
                        forge_text_input(
                            &s.modal_input_1_edit,
                            "modal-input-1",
                            s.i18n.t(s.locale, "wsModal.stash.msgPlaceholder"),
                            13.0,
                            t,
                        )
                        .autofocus()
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
        .child(
            row()
                .gap(8.0)
                .items_center()
                .padding(8.0)
                .radius(t.radius_sm)
                .fill(c(t.warn_bg))
                .border(1.0, c(t.warn_border))
                .child(icon(Icon::AlertTriangle, 16.0, t.warning))
                .child(text(s.i18n.t(s.locale, "largeFileModal.explanation")).font(type_::BODY).color(c(t.text)).grow(1.0).wrap()),
        )
        .child(
            text(s.i18n.t(s.locale, "largeFileModal.option1Desc"))
                .font(type_::BODY)
                .color(c(t.text))
                .w_full()
                .min_w(0.0)
                .wrap(),
        )
        .child(input_box(
            forge_text_input(&s.modal_input_1_edit, "modal-input-1", "path/to/large-file.bin", 13.0, t)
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
        .child(
            row()
                .gap(8.0)
                .items_center()
                .padding(8.0)
                .radius(t.radius_sm)
                .fill(c(t.danger_bg))
                .border(1.0, c(t.danger_border))
                .child(icon(Icon::Shield, 16.0, t.deleted))
                .child(text(s.i18n.t(s.locale, "secretModal.explanation")).font(type_::BODY).color(c(t.text)).grow(1.0).wrap()),
        )
        .child(text(s.i18n.t(s.locale, "secretModal.howToFixTitle")).font(type_::TITLE).color(c(t.text)))
        .child(
            text(s.i18n.t(s.locale, "secretModal.option1"))
                .font(type_::BODY)
                .color(c(t.text))
                .w_full()
                .min_w(0.0)
                .wrap(),
        )
        .child(
            text(s.i18n.t(s.locale, "secretModal.option2"))
                .font(type_::BODY)
                .color(c(t.text))
                .w_full()
                .min_w(0.0)
                .wrap(),
        );

    modal_frame(
        "secret-protection",
        s.i18n.t(s.locale, "secretModal.title"),
        Some(s.i18n.t(s.locale, "secretModal.subtitle").into()),
        540.0,
        420.0,
        body,
        s.modal_error.as_deref(),
        Some(s.i18n.t(s.locale, "uiText.unstageAllAndReview")),
        Some(Box::new(|s: &mut ForgeAppState| {
            s.unstage_all();
            s.active_modal = None;
        })),
        Some(s.i18n.t(s.locale, "common.close")),
        t,
    )
}
