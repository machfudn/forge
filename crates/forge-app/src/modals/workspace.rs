use crate::components::modal::modal_frame;
use crate::components::{badge_pill, control_btn, danger_btn, secondary_btn};
use crate::state::{
    c, parse_unified_diff, ConfirmAction, DiffLineKind, ForgeAppState, ModalKind, ToolsModalTab,
    WorkspaceModalTab,
};
use crate::utils::set_text_edit;
use forge_theme::ForgeTokens;
use rune::tok::type_;
use rune::{col, el, row, text, text_input, El, ScrollSpec};

pub fn workspace_modal(s: &ForgeAppState, t: ForgeTokens) -> El {
    let tabs = row()
        .w_full()
        .flex_wrap()
        .gap(4.0)
        .child(
            control_btn("ws-tab-open", s.i18n.t(s.locale, "app.welcome.openRepo"), s.workspace_tab == WorkspaceModalTab::Open, t)
                .on_press(|s: &mut ForgeAppState| s.workspace_tab = WorkspaceModalTab::Open),
        )
        .child(
            control_btn("ws-tab-clone", s.i18n.t(s.locale, "app.welcome.cloneUrl"), s.workspace_tab == WorkspaceModalTab::Clone, t)
                .on_press(|s: &mut ForgeAppState| s.workspace_tab = WorkspaceModalTab::Clone),
        )
        .child(
            control_btn("ws-tab-init", s.i18n.t(s.locale, "app.welcome.newRepo"), s.workspace_tab == WorkspaceModalTab::Init, t)
                .on_press(|s: &mut ForgeAppState| s.workspace_tab = WorkspaceModalTab::Init),
        )
        .child(
            control_btn("ws-tab-remotes", "Remotes", s.workspace_tab == WorkspaceModalTab::Remotes, t)
                .on_press(|s: &mut ForgeAppState| s.workspace_tab = WorkspaceModalTab::Remotes),
        )
        .child(
            control_btn("ws-tab-accounts", "Accounts", s.workspace_tab == WorkspaceModalTab::Accounts, t)
                .on_press(|s: &mut ForgeAppState| s.workspace_tab = WorkspaceModalTab::Accounts),
        )
        .child(
            control_btn("ws-tab-diag", "Diagnostics", s.workspace_tab == WorkspaceModalTab::Diagnostics, t)
                .on_press(|s: &mut ForgeAppState| {
                    s.diagnostics = Some(forge_core::diagnostics::generate_report(Some(&s.repo_path)));
                    s.workspace_tab = WorkspaceModalTab::Diagnostics;
                }),
        )
        .child(
            control_btn("ws-tab-logs", &format!("Logs ({})", s.error_logs.len()), s.workspace_tab == WorkspaceModalTab::Logs, t)
                .on_press(|s: &mut ForgeAppState| s.workspace_tab = WorkspaceModalTab::Logs),
        );

    let mut content = col().w_full().gap(10.0);
    let mut primary_label: Option<&str> = None;
    let mut on_primary: Option<Box<dyn Fn(&mut ForgeAppState) + 'static>> = None;

    match s.workspace_tab {
        WorkspaceModalTab::Open => {
            content = content
                .child(text(s.i18n.t(s.locale, "wsModal.open.pathLabel")).font(type_::LABEL).color(c(t.text)))
                .child(
                    row()
                        .w_full()
                        .gap(6.0)
                        .child(
                            el().grow(1.0)
                                .padding(7.0)
                                .fill(c(t.bg_input))
                                .border(t.control_border_width, c(t.border))
                                .child(
                                    text_input(&s.modal_input_1_edit, rune::TextStyle::new(13.0, 400.0))
                                        .key("ws-open-path-input")
                                        .single_line()
                                        .placeholder(s.i18n.t(s.locale, "wsModal.open.pathPlaceholder"), c(t.text_muted))
                                        .on_edit(|s: &mut ForgeAppState| &mut s.modal_input_1_edit),
                                ),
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
                .child(text(s.i18n.t(s.locale, "wsModal.open.recentAndAliases")).font(type_::LABEL).color(c(t.text_muted)));

            let mut recent_list = col().w_full().gap(4.0).max_h(220.0).scroll(ScrollSpec::default());
            for (idx, rp) in s.prefs.recent_repos.iter().enumerate() {
                let path = rp.clone();
                let active = path == s.repo_path;
                let name = std::path::Path::new(&path)
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or(&path)
                    .to_string();
                recent_list = recent_list.child(
                    row()
                        .key(format!("recent-repo-{idx}"))
                        .w_full()
                        .padding(8.0)
                        .justify_between()
                        .items_center()
                        .fill(if active { c(t.bg_selected) } else { c(t.surface_elevated) })
                        .border(1.0, if active { c(t.accent) } else { c(t.border_muted) })
                        .on_press(move |s: &mut ForgeAppState| {
                            s.try_open_startup_repo(&path);
                            s.active_modal = None;
                        })
                        .child(
                            col()
                                .gap(2.0)
                                .child(text(name).font(type_::BODY).color(c(t.text)))
                                .child(text(rp.clone()).font(type_::LABEL).color(c(t.text_muted))),
                        )
                        .child(if active {
                            badge_pill(s.i18n.t(s.locale, "wsModal.open.activeBadge"), t.accent_soft, t.text_accent, t.accent, t)
                        } else {
                            badge_pill(s.i18n.t(s.locale, "wsModal.open.openCardHint"), t.bg_subtle, t.text_muted, t.border_muted, t)
                        }),
                );
            }
            content = content.child(recent_list);
            primary_label = Some(s.i18n.t(s.locale, "common.open"));
            on_primary = Some(Box::new(|s: &mut ForgeAppState| {
                let p = s.modal_input_1_edit.text.trim().to_string();
                if !p.is_empty() {
                    s.try_open_startup_repo(&p);
                    s.active_modal = None;
                }
            }));
        }
        WorkspaceModalTab::Clone => {
            content = content
                .child(text(s.i18n.t(s.locale, "wsModal.clone.urlLabel")).font(type_::LABEL).color(c(t.text)))
                .child(
                    el().w_full().padding(7.0).fill(c(t.bg_input)).border(t.control_border_width, c(t.border)).child(
                        text_input(&s.modal_input_1_edit, rune::TextStyle::new(13.0, 400.0))
                            .key("ws-clone-url")
                            .single_line()
                            .placeholder("https://github.com/user/repo.git", c(t.text_muted))
                            .on_edit(|s: &mut ForgeAppState| &mut s.modal_input_1_edit),
                    ),
                )
                .child(text(s.i18n.t(s.locale, "wsModal.clone.targetLabel")).font(type_::LABEL).color(c(t.text)))
                .child(
                    el().w_full().padding(7.0).fill(c(t.bg_input)).border(t.control_border_width, c(t.border)).child(
                        text_input(&s.modal_input_2_edit, rune::TextStyle::new(13.0, 400.0))
                            .key("ws-clone-target")
                            .single_line()
                            .placeholder(s.i18n.t(s.locale, "wsModal.clone.targetPlaceholder"), c(t.text_muted))
                            .on_edit(|s: &mut ForgeAppState| &mut s.modal_input_2_edit),
                    ),
                );
            primary_label = Some(s.i18n.t(s.locale, "wsModal.clone.cloneBtn"));
            on_primary = Some(Box::new(|s: &mut ForgeAppState| {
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
            }));
        }
        WorkspaceModalTab::Init => {
            content = content
                .child(text(s.i18n.t(s.locale, "wsModal.init.dirLabel")).font(type_::LABEL).color(c(t.text)))
                .child(
                    el().w_full().padding(7.0).fill(c(t.bg_input)).border(t.control_border_width, c(t.border)).child(
                        text_input(&s.modal_input_1_edit, rune::TextStyle::new(13.0, 400.0))
                            .key("ws-init-dir")
                            .single_line()
                            .placeholder(s.i18n.t(s.locale, "wsModal.init.dirPlaceholder"), c(t.text_muted))
                            .on_edit(|s: &mut ForgeAppState| &mut s.modal_input_1_edit),
                    ),
                )
                .child(text(s.i18n.t(s.locale, "wsModal.init.defaultBranchLabel")).font(type_::LABEL).color(c(t.text)))
                .child(
                    el().w_full().padding(7.0).fill(c(t.bg_input)).border(t.control_border_width, c(t.border)).child(
                        text_input(&s.modal_input_2_edit, rune::TextStyle::new(13.0, 400.0))
                            .key("ws-init-branch")
                            .single_line()
                            .placeholder("main", c(t.text_muted))
                            .on_edit(|s: &mut ForgeAppState| &mut s.modal_input_2_edit),
                    ),
                )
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
                .child(text(s.i18n.t(s.locale, "wsModal.init.objectFormatHint")).font(type_::LABEL).color(c(t.text_muted)));

            primary_label = Some(s.i18n.t(s.locale, "wsModal.init.createBtn"));
            on_primary = Some(Box::new(|s: &mut ForgeAppState| {
                let dir = s.modal_input_1_edit.text.trim().to_string();
                let br = s.modal_input_2_edit.text.trim().to_string();
                if dir.is_empty() {
                    s.modal_error = Some(s.i18n.t(s.locale, "wsModal.init.pathRequired").into());
                    return;
                }
                let br_opt = if br.is_empty() { None } else { Some(br.as_str()) };
                match forge_core::git::init_repository(&dir, br_opt, None, None, Some(&s.init_object_format)) {
                    Ok(_) => {
                        s.try_open_startup_repo(&dir);
                        s.active_modal = None;
                    }
                    Err(e) => s.modal_error = Some(e),
                }
            }));
        }
        WorkspaceModalTab::Remotes => {
            let mut list = col().w_full().gap(4.0);
            for (i, r) in s.remote_infos.iter().enumerate() {
                let rname = r.name.clone();
                list = list.child(
                    row()
                        .key(format!("remote-row-{i}"))
                        .w_full()
                        .padding(8.0)
                        .justify_between()
                        .items_center()
                        .fill(c(t.surface_elevated))
                        .border(1.0, c(t.border_muted))
                        .child(
                            col()
                                .gap(2.0)
                                .child(text(r.name.clone()).font(type_::BODY).color(c(t.text)))
                                .child(text(r.url.clone()).font(type_::LABEL).color(c(t.text_muted))),
                        )
                        .child(
                            danger_btn(format!("remote-del-{i}"), s.i18n.t(s.locale, "common.delete"), t)
                                .on_press(move |s: &mut ForgeAppState| {
                                    let _ = forge_core::git::remove_remote(&s.repo_path, &rname);
                                    s.refresh_repo();
                                }),
                        ),
                );
            }
            content = content
                .child(text(s.i18n.t_with(s.locale, "wsModal.remote.connectedList", &[("count", &s.remote_infos.len().to_string())])).font(type_::LABEL).color(c(t.text)))
                .child(list)
                .child(text(s.i18n.t(s.locale, "wsModal.remote.addSection")).font(type_::LABEL).color(c(t.text_muted)))
                .child(
                    row()
                        .w_full()
                        .gap(6.0)
                        .child(
                            el().w(120.0).padding(6.0).fill(c(t.bg_input)).border(t.control_border_width, c(t.border)).child(
                                text_input(&s.modal_input_1_edit, rune::TextStyle::new(12.0, 400.0))
                                    .key("remote-add-name")
                                    .single_line()
                                    .placeholder("origin", c(t.text_muted))
                                    .on_edit(|s: &mut ForgeAppState| &mut s.modal_input_1_edit),
                            ),
                        )
                        .child(
                            el().grow(1.0).padding(6.0).fill(c(t.bg_input)).border(t.control_border_width, c(t.border)).child(
                                text_input(&s.modal_input_2_edit, rune::TextStyle::new(12.0, 400.0))
                                    .key("remote-add-url")
                                    .single_line()
                                    .placeholder("https://github.com/user/repo.git", c(t.text_muted))
                                    .on_edit(|s: &mut ForgeAppState| &mut s.modal_input_2_edit),
                            ),
                        ),
                );
            primary_label = Some(s.i18n.t(s.locale, "wsModal.remote.addBtn"));
            on_primary = Some(Box::new(|s: &mut ForgeAppState| {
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
            }));
        }
        WorkspaceModalTab::Accounts => {
            let mut list = col().w_full().gap(6.0);
            if s.account_overview.accounts.is_empty() {
                list = list.child(text(s.i18n.t(s.locale, "wsModal.publish.noAccountNotice")).font(type_::BODY).color(c(t.text_muted)));
            } else {
                for (i, acc) in s.account_overview.accounts.iter().enumerate() {
                    let is_active = s.active_account.as_ref().is_some_and(|a| a.id == acc.id);
                    let acc_id = acc.id.clone();
                    list = list.child(
                        row()
                            .key(format!("account-row-{i}"))
                            .w_full()
                            .padding(8.0)
                            .justify_between()
                            .items_center()
                            .fill(if is_active { c(t.bg_selected) } else { c(t.surface_elevated) })
                            .border(1.0, if is_active { c(t.accent) } else { c(t.border_muted) })
                            .child(
                                col()
                                    .gap(2.0)
                                    .child(text(format!("@{} ({})", acc.login, acc.host)).font(type_::BODY).color(c(t.text)))
                                    .child(text(acc.label.clone().unwrap_or_default()).font(type_::LABEL).color(c(t.text_muted))),
                            )
                            .child(
                                secondary_btn(format!("acc-use-{i}"), s.i18n.t(s.locale, "wsModal.auth.useInRepoBtn"), t)
                                    .on_press(move |s: &mut ForgeAppState| {
                                        if let Ok(ov) = s.account_manager.bind_repo(&s.repo_path, &acc_id) {
                                            s.account_overview = ov;
                                            s.refresh_repo();
                                        }
                                    }),
                            ),
                    );
                }
            }
            content = content.child(list);
        }
        WorkspaceModalTab::Diagnostics => {
            if let Some(diag) = &s.diagnostics {
                content = content
                    .child(text(format!("{} {}", s.i18n.t(s.locale, "wsModal.diag.appLabel"), diag.app_version)).font(type_::BODY).color(c(t.text)))
                    .child(text(format!("{} {}", s.i18n.t(s.locale, "wsModal.diag.osLabel"), diag.os_info)).font(type_::BODY).color(c(t.text)))
                    .child(text(format!("{} {}", s.i18n.t(s.locale, "wsModal.diag.gitVersionLabel"), diag.git_version)).font(type_::BODY).color(c(t.text)))
                    .child(text(diag.sanitized_config.join("\n")).font(type_::LABEL).color(c(t.text_muted)));
            }
        }
        WorkspaceModalTab::Logs => {
            if s.error_logs.is_empty() {
                content = content.child(text(s.i18n.t(s.locale, "wsModal.logs.emptyState")).font(type_::BODY).color(c(t.text_muted)));
            } else {
                for (i, err) in s.error_logs.iter().enumerate() {
                    content = content.child(
                        el().key(format!("err-log-{i}"))
                            .w_full()
                            .padding(6.0)
                            .fill(c(t.danger_bg))
                            .border(1.0, c(t.danger_border))
                            .child(text(err.clone()).font(type_::LABEL).color(c(t.deleted))),
                    );
                }
            }
        }
    }

    let body = col().w_full().gap(10.0).child(tabs).child(content);
    modal_frame(
        "workspace",
        s.i18n.t(s.locale, "wsModal.titleOpen"),
        None,
        660.0,
        580.0,
        body,
        s.modal_error.as_deref(),
        primary_label,
        on_primary,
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

    let mut content = col().w_full().gap(6.0).max_h(320.0).scroll(ScrollSpec::default());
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
                            .padding(6.0)
                            .justify_between()
                            .items_center()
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
        .child(
            el().w_full().padding(7.0).fill(c(t.bg_input)).border(t.control_border_width, c(t.border)).child(
                text_input(&s.modal_input_1_edit, rune::TextStyle::new(13.0, 400.0))
                    .key("modal-input-1")
                    .single_line()
                    .placeholder(s.i18n.t(s.locale, "tools.worktreePathPlaceholder"), c(t.text_muted))
                    .on_edit(|s: &mut ForgeAppState| &mut s.modal_input_1_edit),
            ),
        )
        .child(
            el().w_full().padding(7.0).fill(c(t.bg_input)).border(t.control_border_width, c(t.border)).child(
                text_input(&s.modal_input_2_edit, rune::TextStyle::new(13.0, 400.0))
                    .key("modal-input-2")
                    .single_line()
                    .placeholder(s.i18n.t(s.locale, "tools.worktreeBranchPlaceholder"), c(t.text_muted))
                    .on_edit(|s: &mut ForgeAppState| &mut s.modal_input_2_edit),
            ),
        );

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
    let mut left_col = col().w(240.0).gap(6.0).min_h(0.0).scroll(ScrollSpec::default());
    if s.stashes.is_empty() {
        left_col = left_col.child(text(s.i18n.t(s.locale, "wsModal.stash.emptyList")).font(type_::BODY).color(c(t.text_muted)));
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
                    .padding(6.0)
                    .gap(4.0)
                    .fill(if active { c(t.bg_selected) } else { c(t.surface_elevated) })
                    .border(1.0, if active { c(t.accent) } else { c(t.border_muted) })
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

    let mut preview = col().grow(1.0).gap(1.0).min_h(0.0).scroll(ScrollSpec::default());
    if s.stash_preview_diff.is_empty() {
        preview = preview.child(text(s.i18n.t(s.locale, "wsModal.stash.selectPrompt")).font(type_::BODY).color(c(t.text_muted)));
    } else {
        for (i, dl) in s.stash_preview_diff.iter().take(180).enumerate() {
            let (bg, fg) = match dl.kind {
                DiffLineKind::Added => (c(t.diff_add_bg), c(t.diff_add_text)),
                DiffLineKind::Removed => (c(t.diff_del_bg), c(t.diff_del_text)),
                DiffLineKind::Header => (c(t.diff_meta_bg), c(t.diff_meta_text)),
                DiffLineKind::Context => (c(t.surface), c(t.text)),
            };
            preview = preview.child(
                el().key(format!("st-dl-{i}"))
                    .w_full()
                    .px(6.0)
                    .py(1.0)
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
                    el().grow(1.0).padding(7.0).fill(c(t.bg_input)).border(t.control_border_width, c(t.border)).child(
                        text_input(&s.modal_input_1_edit, rune::TextStyle::new(13.0, 400.0))
                            .key("modal-input-1")
                            .single_line()
                            .placeholder(s.i18n.t(s.locale, "wsModal.stash.msgPlaceholder"), c(t.text_muted))
                            .on_edit(|s: &mut ForgeAppState| &mut s.modal_input_1_edit),
                    ),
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
        .child(row().w_full().h(260.0).gap(10.0).child(left_col).child(preview));

    modal_frame(
        "stash-prompt",
        s.i18n.t(s.locale, "wsModal.titleStash"),
        None,
        740.0,
        540.0,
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
        .child(
            el().w_full().padding(7.0).fill(c(t.bg_input)).border(t.control_border_width, c(t.border)).child(
                text_input(&s.modal_input_1_edit, rune::TextStyle::new(13.0, 400.0))
                    .key("modal-input-1")
                    .single_line()
                    .placeholder("path/to/large-file.bin", c(t.text_muted))
                    .on_edit(|s: &mut ForgeAppState| &mut s.modal_input_1_edit),
            ),
        );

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
