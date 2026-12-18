use crate::components::icons::{icon, Icon};
use crate::components::{
    avatar_badge, badge_pill, checkbox_row, link_btn, radio_row, with_shadow,
};
use crate::state::{
    c, AnchorRect, DropdownId, ForgeAppState, ModalKind, RowDensity, SettingsTab, ToolsModalTab,
};
use crate::utils::set_text_edit;
use forge_theme::ForgeTokens;
use rune::tok::type_;
use rune::{col, el, row, text, text_input, Cursor, El, ScrollSpec};

#[derive(Clone, Copy, PartialEq, Eq)]
enum AnchorAlign {
    Left,
    Right,
}

/// Trigger button that captures its window rect via `on_drawn_layout` for anchored floating menus.
pub fn dropdown_trigger<F>(
    key: impl Into<String>,
    id: DropdownId,
    label: &str,
    is_open: bool,
    t: ForgeTokens,
    on_toggle: F,
) -> El
where
    F: Fn(&mut ForgeAppState) + 'static,
{
    let mut trigger = el()
        .key(key.into())
        .px(10.0)
        .py(5.0)
        .radius(t.radius_sm)
        .fill(if is_open { c(t.bg_selected) } else { c(t.surface_elevated) })
        .hover_fill(if is_open { c(t.bg_selected) } else { c(t.bg_subtle) })
        .hover_border(c(t.border_strong))
        .border(t.control_border_width, if is_open { c(t.accent) } else { c(t.border) })
        .cursor(Cursor::Pointer)
        .focusable(true)
        .on_drawn_layout(move |s: &mut ForgeAppState, rect: [f32; 4]| {
            s.dropdown_anchors.insert(
                id,
                AnchorRect {
                    x: rect[0],
                    y: rect[1],
                    w: rect[2],
                    h: rect[3],
                },
            );
        })
        .on_press(on_toggle);

    if t.hard_shadow {
        trigger = with_shadow(trigger, t, t.shadow_sm_offset);
    }

    trigger.child(
        row()
            .gap(8.0)
            .items_center()
            .justify_between()
            .child(text(label.to_string()).font(type_::BODY).color(c(t.text)))
            .child(icon(
                if is_open { Icon::ChevronUp } else { Icon::ChevronDown },
                12.0,
                t.text_muted,
            )),
    )
}

fn clamp_menu_pos(
    anchor: AnchorRect,
    menu_w: f32,
    menu_h: f32,
    win: [f32; 2],
    align: AnchorAlign,
) -> (f32, f32) {
    let mut x = match align {
        AnchorAlign::Left => anchor.x,
        AnchorAlign::Right => anchor.x + anchor.w - menu_w,
    };
    let mut y = anchor.y + anchor.h + 5.0;
    if x + menu_w > win[0] - 8.0 {
        x = (win[0] - menu_w - 8.0).max(8.0);
    }
    if x < 8.0 {
        x = 8.0;
    }
    if y + menu_h > win[1] - 8.0 {
        let above = anchor.y - menu_h - 5.0;
        if above >= 8.0 {
            y = above;
        } else {
            y = (win[1] - menu_h - 8.0).max(8.0);
        }
    }
    (x, y.max(8.0))
}

fn popover_divider(t: ForgeTokens) -> El {
    el().w_full().h(1.0).my(2.0).fill(c(t.border_muted))
}

fn popover_item(
    key: impl Into<String>,
    label: &str,
    hint: Option<&str>,
    danger: bool,
    disabled: bool,
    t: ForgeTokens,
    on_press: impl Fn(&mut ForgeAppState) + 'static,
) -> El {
    let text_col = if disabled {
        c(t.text_muted)
    } else if danger {
        c(t.deleted)
    } else {
        c(t.text)
    };
    let mut r = row()
        .w_full()
        .justify_between()
        .items_center()
        .gap(12.0)
        .child(text(label.to_string()).font(type_::BODY).color(text_col));
    if let Some(h) = hint {
        r = r.child(text(h.to_string()).font(type_::LABEL).color(c(t.text_muted)));
    }
    let mut item = el()
        .key(key.into())
        .w_full()
        .px(8.0)
        .py(6.0)
        .radius(t.radius_sm)
        .fill(c(t.surface_elevated));

    if disabled {
        item = item.disabled(true).opacity(0.5).cursor(Cursor::NotAllowed);
    } else {
        item = item
            .hover_fill(if danger { c(t.danger_bg) } else { c(t.bg_hover) })
            .cursor(Cursor::Pointer)
            .focusable(true)
            .on_press(on_press);
    }
    item.child(r)
}

fn popover_check_item(
    key: impl Into<String>,
    label: &str,
    hint: Option<&str>,
    active: bool,
    t: ForgeTokens,
    on_press: impl Fn(&mut ForgeAppState) + 'static,
) -> El {
    let mut left = row().gap(8.0).items_center();
    left = left.child(if active {
        icon(Icon::Check, 13.0, t.accent)
    } else {
        el().size(13.0, 13.0)
    });
    left = left.child(
        text(label.to_string())
            .font(type_::BODY)
            .color(if active { c(t.text_accent) } else { c(t.text) }),
    );
    let mut r = row().w_full().justify_between().items_center().gap(10.0).child(left);
    if let Some(h) = hint {
        r = r.child(text(h.to_string()).font(type_::LABEL).color(c(t.text_muted)));
    }
    el().key(key.into())
        .w_full()
        .px(8.0)
        .py(6.0)
        .radius(t.radius_sm)
        .fill(if active { c(t.bg_selected) } else { c(t.surface_elevated) })
        .hover_fill(c(t.bg_hover))
        .cursor(Cursor::Pointer)
        .focusable(true)
        .on_press(on_press)
        .child(r)
}

fn wrap_menu_panel(id: DropdownId, panel: El, t: ForgeTokens) -> El {
    with_shadow(panel, t, t.shadow_md_offset)
        .on_press(|_s: &mut ForgeAppState| {})
        .on_drawn_layout(move |s: &mut ForgeAppState, r: [f32; 4]| {
            s.dropdown_menu_sizes.insert(id, [r[2], r[3]]);
        })
}

/// Top-layer floating overlay rendering the currently open anchored dropdown or popover.
pub fn floating_dropdown_overlay(s: &ForgeAppState, t: ForgeTokens) -> Option<El> {
    let id = s.open_dropdown?;
    let anchor = s.dropdown_anchors.get(&id).copied().unwrap_or(AnchorRect {
        x: 24.0,
        y: 52.0,
        w: 180.0,
        h: 30.0,
    });

    let has_commits = s.repo_status.as_ref().is_some_and(|st| st.has_commits);
    let has_upstream_remote = s.remote_infos.iter().any(|r| r.name == "upstream");
    let has_repo = s.repo_status.is_some();

    let (align, est_w, est_h, panel) = match id {
        DropdownId::SyncMenu => {
            let remote_hint = if s.remotes.len() == 1 {
                s.i18n.t_with(s.locale, "app.remoteCountOne", &[("count", "1")])
            } else {
                s.i18n.t_with(
                    s.locale,
                    "app.remoteCountMany",
                    &[("count", &s.remotes.len().to_string())],
                )
            };
            let mut menu = col()
                .key("sync-popover-menu")
                .w(268.0)
                .padding(6.0)
                .gap(2.0)
                .radius(t.radius_md)
                .fill(c(t.surface_elevated))
                .border(t.panel_border_width, c(t.border))
                .child(popover_item(
                    "sync-manage-remotes",
                    s.i18n.t(s.locale, "app.manageRemotesMenu"),
                    Some(&remote_hint),
                    false,
                    false,
                    t,
                    |s| s.open_remotes_modal(),
                ))
                .child(popover_divider(t))
                .child(popover_item(
                    "sync-pull-rebase-item",
                    s.i18n.t(s.locale, "app.pullRebaseMenu"),
                    Some("fetch + rebase"),
                    false,
                    !has_commits,
                    t,
                    |s| {
                        s.open_dropdown = None;
                        s.sync_popover_open = false;
                        s.pull_rebase();
                    },
                ))
                .child(popover_item(
                    "sync-force-push-item",
                    s.i18n.t(s.locale, "app.forcePushMenu"),
                    Some("--force-with-lease"),
                    true,
                    !has_commits,
                    t,
                    |s| {
                        s.open_dropdown = None;
                        s.sync_popover_open = false;
                        s.force_push_lease();
                    },
                ));
            if has_upstream_remote {
                menu = menu.child(popover_item(
                    "sync-fork-item",
                    s.i18n.t(s.locale, "app.syncForkMenu"),
                    Some("upstream"),
                    false,
                    !has_commits,
                    t,
                    |s| {
                        s.open_dropdown = None;
                        s.sync_popover_open = false;
                        s.sync_fork_upstream();
                    },
                ));
            }
            (AnchorAlign::Right, 268.0, 170.0, wrap_menu_panel(id, menu, t))
        }
        DropdownId::ToolsMenu => {
            let acc_row_content = if let Some(acc) = &s.active_account {
                let mut left = row()
                    .gap(8.0)
                    .items_center()
                    .child(avatar_badge(
                        &acc.login.chars().next().unwrap_or('?').to_uppercase().to_string(),
                        18.0,
                        false,
                        t,
                    ))
                    .child(
                        text(s.i18n.t_with(s.locale, "app.menu.githubAccountNamed", &[("login", &acc.login)]))
                            .font(type_::BODY)
                            .color(c(t.text)),
                    );
                if let Some(lbl) = &acc.label {
                    if !lbl.is_empty() {
                        left = left.child(badge_pill(lbl.clone(), t.bg_subtle, t.text_muted, t.border_muted, t));
                    }
                }
                left
            } else {
                row()
                    .gap(8.0)
                    .items_center()
                    .child(icon(Icon::User, 14.0, t.text_muted))
                    .child(text(s.i18n.t(s.locale, "app.menu.manageGithubAccounts")).font(type_::BODY).color(c(t.text)))
            };

            let acc_count = s.account_overview.accounts.len();
            let acc_badge_text = if acc_count > 0 {
                Some(if acc_count == 1 {
                    s.i18n.t_with(s.locale, "app.menu.accountsCountOne", &[("count", "1")])
                } else {
                    s.i18n.t_with(s.locale, "app.menu.accountsCountMany", &[("count", &acc_count.to_string())])
                })
            } else {
                None
            };

            let mut menu = col()
                .key("tools-popover-menu")
                .w(280.0)
                .padding(6.0)
                .gap(2.0)
                .radius(t.radius_md)
                .fill(c(t.surface_elevated))
                .border(t.panel_border_width, c(t.border))
                .child(popover_item("menu-open-repo", s.i18n.t(s.locale, "app.menu.openRepo"), Some("Ctrl+O"), false, false, t, |s| {
                    s.open_open_repo_modal();
                }))
                .child(popover_item("menu-clone-repo", s.i18n.t(s.locale, "app.menu.cloneUrl"), None, false, false, t, |s| {
                    s.open_clone_modal();
                }))
                .child(popover_item("menu-init-repo", s.i18n.t(s.locale, "app.menu.initRepo"), None, false, false, t, |s| {
                    s.open_init_modal();
                }));

            if has_repo {
                menu = menu
                    .child(popover_divider(t))
                    .child(popover_item(
                        "menu-remotes",
                        s.i18n.t(s.locale, "app.menu.manageRemotes"),
                        Some(&s.remotes.len().to_string()),
                        false,
                        false,
                        t,
                        |s| s.open_remotes_modal(),
                    ))
                    .child(popover_item(
                        "menu-create-tag",
                        s.i18n.t(s.locale, "app.menu.createTagHead"),
                        None,
                        false,
                        !has_commits,
                        t,
                        |s| s.open_create_tag_modal(None),
                    ));
            }

            menu = menu
                .child(popover_divider(t))
                .child(popover_item("menu-palette", s.i18n.t(s.locale, "palette.title"), Some("Ctrl+K"), false, false, t, |s| {
                    s.open_dropdown = None;
                    s.command_palette_open = true;
                }))
                .child(popover_item("menu-terminal", s.i18n.t(s.locale, "terminal.toggleCommand"), Some("Ctrl+`"), false, !has_repo, t, |s| {
                    s.open_dropdown = None;
                    s.terminal_open = !s.terminal_open;
                }))
                .child(popover_item("menu-ws-tools", s.i18n.t(s.locale, "wsTools.menuLabel"), None, false, !has_repo, t, |s| {
                    s.open_tools_modal(ToolsModalTab::Reflog);
                }))
                .child(popover_item("menu-worktrees", s.i18n.t(s.locale, "tools.worktreeTitle"), None, false, !has_commits, t, |s| {
                    s.open_dropdown = None;
                    s.worktrees = forge_core::git::list_worktrees(&s.repo_path).unwrap_or_default();
                    s.active_modal = Some(ModalKind::Worktree);
                }))
                .child(popover_item("menu-bisect", s.i18n.t(s.locale, "bisect.toolsMenu"), None, false, !has_commits, t, |s| {
                    s.open_dropdown = None;
                    s.active_modal = Some(ModalKind::BisectWizard);
                }))
                .child(popover_item("menu-ai", &format!("✦ {}", s.i18n.t(s.locale, "ai.assistantTitle")), None, false, false, t, |s| {
                    s.open_dropdown = None;
                    s.ai_task = "custom_ask".into();
                    s.active_modal = Some(ModalKind::AiAssistant);
                }))
                .child(popover_divider(t))
                .child(
                    el().key("menu-accounts")
                        .w_full()
                        .px(8.0)
                        .py(6.0)
                        .radius(t.radius_sm)
                        .fill(c(t.surface_elevated))
                        .hover_fill(c(t.bg_hover))
                        .cursor(Cursor::Pointer)
                        .focusable(true)
                        .on_press(|s: &mut ForgeAppState| s.open_accounts_modal())
                        .child(
                            row()
                                .w_full()
                                .justify_between()
                                .items_center()
                                .gap(8.0)
                                .child(acc_row_content)
                                .child(if let Some(b) = acc_badge_text {
                                    badge_pill(b, t.bg_subtle, t.text_muted, t.border_muted, t)
                                } else {
                                    el().size(1.0, 1.0)
                                }),
                        ),
                )
                .child(popover_item("menu-diagnostics", s.i18n.t(s.locale, "app.menu.diagnostics"), None, false, false, t, |s| {
                    s.open_diagnostics_modal();
                }))
                .child(
                    el().key("menu-logs")
                        .w_full()
                        .px(8.0)
                        .py(6.0)
                        .radius(t.radius_sm)
                        .fill(c(t.surface_elevated))
                        .hover_fill(c(t.bg_hover))
                        .cursor(Cursor::Pointer)
                        .focusable(true)
                        .on_press(|s: &mut ForgeAppState| s.open_logs_modal())
                        .child(
                            row()
                                .w_full()
                                .justify_between()
                                .items_center()
                                .child(text(s.i18n.t(s.locale, "app.menu.appLogs")).font(type_::BODY).color(c(t.text)))
                                .child(if !s.error_logs.is_empty() {
                                    badge_pill(s.error_logs.len().to_string(), t.danger_bg, t.deleted, t.danger_border, t)
                                } else {
                                    el().size(1.0, 1.0)
                                }),
                        ),
                )
                .child(popover_item("menu-settings", s.i18n.t(s.locale, "app.menu.settings"), None, false, false, t, |s| {
                    s.open_settings_modal(SettingsTab::Git);
                }));

            (AnchorAlign::Right, 280.0, 480.0, wrap_menu_panel(id, menu, t))
        }
        DropdownId::WorkspaceSettings => {
            let panel_row = |key: &str, label: &str, visible: bool, on_toggle: fn(&mut ForgeAppState)| -> El {
                row()
                    .w_full()
                    .justify_between()
                    .items_center()
                    .px(6.0)
                    .py(4.0)
                    .radius(t.radius_sm)
                    .fill(c(t.surface))
                    .border(1.0, c(t.border_muted))
                    .child(text(label.to_string()).font(type_::BODY).color(c(t.text)))
                    .child(
                        el().key(key.to_string())
                            .size(26.0, 24.0)
                            .center()
                            .radius(t.radius_sm)
                            .fill(if visible { c(t.bg_selected) } else { c(t.bg_subtle) })
                            .border(1.0, if visible { c(t.accent) } else { c(t.border_muted) })
                            .hover_fill(c(t.bg_hover))
                            .cursor(Cursor::Pointer)
                            .on_press(on_toggle)
                            .child(icon(
                                if visible { Icon::Eye } else { Icon::EyeOff },
                                13.0,
                                if visible { t.text_accent } else { t.text_muted },
                            )),
                    )
            };

            let menu = col()
                .key("workspace-settings-popover")
                .w(292.0)
                .padding(10.0)
                .gap(8.0)
                .radius(t.radius_md)
                .fill(c(t.surface_elevated))
                .border(t.panel_border_width, c(t.border))
                .child(
                    row()
                        .w_full()
                        .justify_between()
                        .items_center()
                        .child(text(s.i18n.t(s.locale, "workspaceSettings.title")).font(type_::TITLE).color(c(t.text)))
                        .child(
                            link_btn("ws-reset", s.i18n.t(s.locale, "workspaceSettings.reset"), t)
                                .on_press(|s: &mut ForgeAppState| {
                                    s.panel_order_reversed = false;
                                    s.workspace_commit_above_files = false;
                                    s.show_file_panel = true;
                                    s.show_commit_panel = true;
                                    s.show_diff_panel = true;
                                    s.workspace_divider_pct = 0.34;
                                    s.workspace_vertical_pct = 0.56;
                                    s.persist_prefs();
                                }),
                        ),
                )
                .child(
                    col()
                        .w_full()
                        .gap(4.0)
                        .child(panel_row(
                            "ws-toggle-file",
                            s.i18n.t(s.locale, "workspaceSettings.panelFile"),
                            s.show_file_panel,
                            |s| s.show_file_panel = !s.show_file_panel,
                        ))
                        .child(panel_row(
                            "ws-toggle-commit",
                            s.i18n.t(s.locale, "workspaceSettings.panelCommit"),
                            s.show_commit_panel,
                            |s| s.show_commit_panel = !s.show_commit_panel,
                        ))
                        .child(panel_row(
                            "ws-toggle-diff",
                            s.i18n.t(s.locale, "workspaceSettings.panelDiff"),
                            s.show_diff_panel,
                            |s| s.show_diff_panel = !s.show_diff_panel,
                        )),
                )
                .child(
                    col()
                        .w_full()
                        .padding(8.0)
                        .gap(4.0)
                        .radius(t.radius_sm)
                        .fill(c(t.surface))
                        .border(1.0, c(t.border_muted))
                        .child(text(s.i18n.t(s.locale, "workspaceSettings.layout")).font(type_::LABEL).color(c(t.text_muted)))
                        .child(radio_row(
                            "ws-layout-left",
                            s.i18n.t(s.locale, "workspaceSettings.layoutGroupLeft"),
                            !s.panel_order_reversed,
                            t,
                            |s| {
                                s.panel_order_reversed = false;
                                s.persist_prefs();
                            },
                        ))
                        .child(radio_row(
                            "ws-layout-right",
                            s.i18n.t(s.locale, "workspaceSettings.layoutGroupRight"),
                            s.panel_order_reversed,
                            t,
                            |s| {
                                s.panel_order_reversed = true;
                                s.persist_prefs();
                            },
                        )),
                )
                .child(
                    col()
                        .w_full()
                        .padding(8.0)
                        .gap(4.0)
                        .radius(t.radius_sm)
                        .fill(c(t.surface))
                        .border(1.0, c(t.border_muted))
                        .child(text(s.i18n.t(s.locale, "workspaceSettings.stackOrder")).font(type_::LABEL).color(c(t.text_muted)))
                        .child(radio_row(
                            "ws-order-files-top",
                            s.i18n.t(s.locale, "workspaceSettings.fileAboveCommit"),
                            !s.workspace_commit_above_files,
                            t,
                            |s| {
                                s.workspace_commit_above_files = false;
                                s.persist_prefs();
                            },
                        ))
                        .child(radio_row(
                            "ws-order-commit-top",
                            s.i18n.t(s.locale, "workspaceSettings.commitAboveFile"),
                            s.workspace_commit_above_files,
                            t,
                            |s| {
                                s.workspace_commit_above_files = true;
                                s.persist_prefs();
                            },
                        )),
                )
                .child(text(s.i18n.t(s.locale, "workspaceSettings.hint")).font(type_::LABEL).color(c(t.text_muted)));

            (AnchorAlign::Right, 292.0, 390.0, wrap_menu_panel(id, menu, t))
        }
        DropdownId::HistoryBranchFilter => {
            let query = s.dropdown_search_edit.text.trim().to_ascii_lowercase();
            let mut list = col().gap(2.0).w_full();
            list = list.child(popover_check_item(
                "hb-all",
                s.i18n.t(s.locale, "history.branchFilterAll"),
                None,
                s.history_all_branches,
                t,
                |s| {
                    s.history_all_branches = true;
                    s.history_selected_branches.clear();
                    s.open_dropdown = None;
                    s.refresh_repo();
                },
            ));
            for (idx, b) in s.branch_infos.iter().enumerate() {
                if !query.is_empty() && !b.name.to_ascii_lowercase().contains(&query) {
                    continue;
                }
                let name = b.name.clone();
                let selected = !s.history_all_branches && s.history_selected_branches.contains(&name);
                let hint = if b.is_remote { "remote" } else { "local" };
                list = list.child(popover_check_item(
                    format!("hb-item-{idx}"),
                    &b.name,
                    Some(hint),
                    selected,
                    t,
                    move |s: &mut ForgeAppState| {
                        s.history_all_branches = false;
                        if let Some(pos) = s.history_selected_branches.iter().position(|x| x == &name) {
                            s.history_selected_branches.remove(pos);
                            if s.history_selected_branches.is_empty() {
                                s.history_all_branches = true;
                            }
                        } else {
                            s.history_selected_branches.push(name.clone());
                        }
                        s.refresh_repo();
                    },
                ));
            }
            let menu = col()
                .key("history-branch-filter-popover")
                .w(290.0)
                .max_h(340.0)
                .padding(8.0)
                .gap(6.0)
                .radius(t.radius_md)
                .fill(c(t.surface_elevated))
                .border(t.panel_border_width, c(t.border))
                .child(
                    el().w_full()
                        .px(8.0)
                        .py(5.0)
                        .radius(t.radius_sm)
                        .fill(c(t.bg_input))
                        .border(t.control_border_width, c(t.border))
                        .child(
                            text_input(&s.dropdown_search_edit, rune::TextStyle::new(12.0, 400.0))
                                .key("hb-search-input")
                                .single_line()
                                .placeholder(s.i18n.t(s.locale, "history.branchFilterSearch"), c(t.text_muted))
                                .on_edit(|s: &mut ForgeAppState| &mut s.dropdown_search_edit),
                        ),
                )
                .child(col().w_full().max_h(260.0).scroll(ScrollSpec::default()).child(list));
            (AnchorAlign::Left, 290.0, 340.0, wrap_menu_panel(id, menu, t))
        }
        DropdownId::HistoryTagFilter => {
            let query = s.dropdown_search_edit.text.trim().to_ascii_lowercase();
            let mut list = col().gap(2.0).w_full();
            if s.history_selected_tag.is_some() {
                list = list.child(popover_item(
                    "ht-clear",
                    s.i18n.t(s.locale, "history.clearTagFilter"),
                    None,
                    false,
                    false,
                    t,
                    |s| {
                        s.history_selected_tag = None;
                        s.open_dropdown = None;
                    },
                ));
            }
            for (idx, tag) in s.tags.iter().enumerate() {
                if !query.is_empty() && !tag.to_ascii_lowercase().contains(&query) {
                    continue;
                }
                let tag_name = tag.clone();
                let active = s.history_selected_tag.as_deref() == Some(tag_name.as_str());
                list = list.child(popover_check_item(
                    format!("ht-item-{idx}"),
                    tag,
                    None,
                    active,
                    t,
                    move |s: &mut ForgeAppState| {
                        s.history_selected_tag = Some(tag_name.clone());
                        s.open_dropdown = None;
                    },
                ));
            }
            let menu = col()
                .key("history-tag-filter-popover")
                .w(250.0)
                .max_h(290.0)
                .padding(8.0)
                .gap(6.0)
                .radius(t.radius_md)
                .fill(c(t.surface_elevated))
                .border(t.panel_border_width, c(t.border))
                .child(
                    el().w_full()
                        .px(8.0)
                        .py(5.0)
                        .radius(t.radius_sm)
                        .fill(c(t.bg_input))
                        .border(t.control_border_width, c(t.border))
                        .child(
                            text_input(&s.dropdown_search_edit, rune::TextStyle::new(12.0, 400.0))
                                .key("ht-search-input")
                                .single_line()
                                .placeholder(s.i18n.t(s.locale, "history.tagSearchPlaceholder"), c(t.text_muted))
                                .on_edit(|s: &mut ForgeAppState| &mut s.dropdown_search_edit),
                        ),
                )
                .child(col().w_full().max_h(210.0).scroll(ScrollSpec::default()).child(list));
            (AnchorAlign::Left, 250.0, 290.0, wrap_menu_panel(id, menu, t))
        }
        DropdownId::HistoryColSettings => {
            let menu = col()
                .key("history-col-settings-popover")
                .w(252.0)
                .padding(10.0)
                .gap(6.0)
                .radius(t.radius_md)
                .fill(c(t.surface_elevated))
                .border(t.panel_border_width, c(t.border))
                .child(text(s.i18n.t(s.locale, "history.columnVisibility")).font(type_::LABEL).color(c(t.text_muted)))
                .child(checkbox_row("hc-changes", s.i18n.t(s.locale, "history.colChanges"), s.history_show_changes, t, |s| s.history_show_changes = !s.history_show_changes))
                .child(checkbox_row("hc-author", s.i18n.t(s.locale, "history.colAuthor"), s.history_show_author, t, |s| s.history_show_author = !s.history_show_author))
                .child(checkbox_row("hc-sha", s.i18n.t(s.locale, "history.colSha"), s.history_show_sha, t, |s| s.history_show_sha = !s.history_show_sha))
                .child(checkbox_row("hc-date", s.i18n.t(s.locale, "history.colDateTime"), s.history_show_date, t, |s| s.history_show_date = !s.history_show_date))
                .child(popover_divider(t))
                .child(text(s.i18n.t(s.locale, "history.rowDensity")).font(type_::LABEL).color(c(t.text_muted)))
                .child(radio_row("hc-dens-comf", "Comfortable", s.row_density == RowDensity::Comfortable, t, |s| s.row_density = RowDensity::Comfortable))
                .child(radio_row("hc-dens-comp", "Compact", s.row_density == RowDensity::Compact, t, |s| s.row_density = RowDensity::Compact))
                .child(radio_row("hc-dens-dens", "Dense", s.row_density == RowDensity::Dense, t, |s| s.row_density = RowDensity::Dense))
                .child(popover_divider(t))
                .child(text(s.i18n.t(s.locale, "history.dateFormat")).font(type_::LABEL).color(c(t.text_muted)))
                .child(radio_row("hc-fmt-rel", s.i18n.t(s.locale, "history.dateRelative"), s.history_date_relative, t, |s| s.history_date_relative = true))
                .child(radio_row("hc-fmt-abs", s.i18n.t(s.locale, "history.dateAbsolute"), !s.history_date_relative, t, |s| s.history_date_relative = false));

            (AnchorAlign::Right, 252.0, 360.0, wrap_menu_panel(id, menu, t))
        }
        DropdownId::CompareBase | DropdownId::CompareTarget => {
            let is_base = id == DropdownId::CompareBase;
            let query = s.dropdown_search_edit.text.trim().to_ascii_lowercase();
            let mut list = col().gap(2.0).w_full();
            let mut candidates: Vec<(String, &str)> = Vec::new();
            candidates.push(("HEAD".into(), "ref"));
            for b in &s.branches {
                candidates.push((b.clone(), "branch"));
            }
            for tg in &s.tags {
                candidates.push((tg.clone(), "tag"));
            }
            for (idx, (ref_name, kind)) in candidates.into_iter().enumerate() {
                if !query.is_empty() && !ref_name.to_ascii_lowercase().contains(&query) {
                    continue;
                }
                let r_owned = ref_name.clone();
                let active = if is_base {
                    s.compare_base == r_owned
                } else {
                    s.compare_target == r_owned
                };
                list = list.child(popover_check_item(
                    format!("cmp-ref-{idx}"),
                    &ref_name,
                    Some(kind),
                    active,
                    t,
                    move |s| {
                        if is_base {
                            s.compare_base = r_owned.clone();
                        } else {
                            s.compare_target = r_owned.clone();
                        }
                        s.open_dropdown = None;
                        s.run_compare();
                    },
                ));
            }
            let menu = col()
                .key("compare-ref-popover")
                .w(268.0)
                .max_h(290.0)
                .padding(8.0)
                .gap(6.0)
                .radius(t.radius_md)
                .fill(c(t.surface_elevated))
                .border(t.panel_border_width, c(t.border))
                .child(
                    el().w_full()
                        .px(8.0)
                        .py(5.0)
                        .radius(t.radius_sm)
                        .fill(c(t.bg_input))
                        .border(t.control_border_width, c(t.border))
                        .child(
                            text_input(&s.dropdown_search_edit, rune::TextStyle::new(12.0, 400.0))
                                .key("cmp-ref-search")
                                .single_line()
                                .placeholder(s.i18n.t(s.locale, "compareModal.searchRefPlaceholder"), c(t.text_muted))
                                .on_edit(|s: &mut ForgeAppState| &mut s.dropdown_search_edit),
                        ),
                )
                .child(col().w_full().max_h(210.0).scroll(ScrollSpec::default()).child(list));
            (AnchorAlign::Left, 268.0, 290.0, wrap_menu_panel(id, menu, t))
        }
        DropdownId::PullMessageBranch => {
            let mut list = col().gap(2.0).w_full();
            for (idx, b) in s.branches.iter().enumerate() {
                let b_owned = b.clone();
                let active = s.modal_input_1 == b_owned;
                list = list.child(popover_check_item(
                    format!("pm-branch-{idx}"),
                    b,
                    None,
                    active,
                    t,
                    move |s: &mut ForgeAppState| {
                        s.modal_input_1 = b_owned.clone();
                        set_text_edit(&mut s.modal_input_1_edit, &b_owned);
                        s.open_dropdown = None;
                    },
                ));
            }
            let menu = col()
                .key("pull-msg-branch-popover")
                .w(240.0)
                .max_h(240.0)
                .padding(6.0)
                .radius(t.radius_md)
                .fill(c(t.surface_elevated))
                .border(t.panel_border_width, c(t.border))
                .scroll(ScrollSpec::default())
                .child(list);
            (AnchorAlign::Left, 240.0, 240.0, wrap_menu_panel(id, menu, t))
        }
        DropdownId::ConventionalType => {
            let mut list = col().gap(2.0).w_full();
            for ty in ["feat", "fix", "docs", "style", "refactor", "perf", "test", "build", "ci", "chore"] {
                let ty_s = ty.to_string();
                let active = s.conventional_type == ty_s;
                list = list.child(popover_check_item(
                    format!("conv-ty-{ty}"),
                    ty,
                    None,
                    active,
                    t,
                    move |s| {
                        s.conventional_type = ty_s.clone();
                        s.open_dropdown = None;
                    },
                ));
            }
            let menu = col()
                .key("conv-type-popover")
                .w(180.0)
                .padding(6.0)
                .radius(t.radius_md)
                .fill(c(t.surface_elevated))
                .border(t.panel_border_width, c(t.border))
                .child(list);
            (AnchorAlign::Left, 180.0, 280.0, wrap_menu_panel(id, menu, t))
        }
        DropdownId::EmojiPicker | DropdownId::CommitAutocomplete => {
            let is_auto = id == DropdownId::CommitAutocomplete;
            let kind = s.autocomplete_kind.unwrap_or("emoji");
            let q = if is_auto {
                s.autocomplete_query.clone()
            } else {
                String::new()
            };

            let mut list = col().gap(2.0).w_full();
            if kind == "issue" && is_auto {
                let mut hits = 0usize;
                for (i, iss) in s.issues.iter().enumerate() {
                    if !q.is_empty()
                        && !iss.number.to_string().contains(&q)
                        && !iss.title.to_ascii_lowercase().contains(&q)
                    {
                        continue;
                    }
                    hits += 1;
                    let num_str = format!("#{}", iss.number);
                    let target = s.autocomplete_target;
                    list = list.child(popover_item(
                        format!("ac-issue-{i}"),
                        &format!("#{} {}", iss.number, iss.title),
                        None,
                        false,
                        false,
                        t,
                        move |s| {
                            if target == "description" {
                                if let Some(pos) = s.commit_body_edit.text.rfind('#') {
                                    let mut next = s.commit_body_edit.text[..pos].to_string();
                                    next.push_str(&format!("{num_str} "));
                                    set_text_edit(&mut s.commit_body_edit, &next);
                                }
                            } else if let Some(pos) = s.commit_summary_edit.text.rfind('#') {
                                let mut next = s.commit_summary_edit.text[..pos].to_string();
                                next.push_str(&format!("{num_str} "));
                                set_text_edit(&mut s.commit_summary_edit, &next);
                            }
                            s.autocomplete_kind = None;
                            s.open_dropdown = None;
                        },
                    ));
                }
                if hits == 0 {
                    list = list.child(
                        text(s.i18n.t(s.locale, "hgModal.noOpenIssues"))
                            .font(type_::LABEL)
                            .color(c(t.text_muted)),
                    );
                }
            } else {
                let emojis = [
                    (":sparkles:", "✨", "New feature"),
                    (":bug:", "🐛", "Bug fix"),
                    (":memo:", "📝", "Documentation"),
                    (":art:", "🎨", "Formatting / UI"),
                    (":recycle:", "♻️", "Refactor"),
                    (":zap:", "⚡", "Performance"),
                    (":tada:", "🎉", "Initial / Milestone"),
                    (":rocket:", "🚀", "Release / Deploy"),
                    (":wrench:", "🔧", "Tooling / Config"),
                    (":fire:", "🔥", "Remove code / files"),
                    (":white_check_mark:", "✅", "Tests"),
                    (":lock:", "🔒", "Security"),
                ];
                let target = s.autocomplete_target;
                for (i, (code, em, desc)) in emojis.iter().enumerate() {
                    if !q.is_empty()
                        && !code.to_ascii_lowercase().contains(&q)
                        && !desc.to_ascii_lowercase().contains(&q)
                    {
                        continue;
                    }
                    let em_s = em.to_string();
                    list = list.child(popover_item(
                        format!("emoji-opt-{i}"),
                        &format!("{em}  {desc}"),
                        Some(code),
                        false,
                        false,
                        t,
                        move |s| {
                            if is_auto {
                                if target == "description" {
                                    if let Some(pos) = s.commit_body_edit.text.rfind(':') {
                                        let mut next = s.commit_body_edit.text[..pos].to_string();
                                        next.push_str(&format!("{em_s} "));
                                        set_text_edit(&mut s.commit_body_edit, &next);
                                    }
                                } else if let Some(pos) = s.commit_summary_edit.text.rfind(':') {
                                    let mut next = s.commit_summary_edit.text[..pos].to_string();
                                    next.push_str(&format!("{em_s} "));
                                    set_text_edit(&mut s.commit_summary_edit, &next);
                                }
                            } else {
                                let cur = s.commit_summary_edit.text.clone();
                                set_text_edit(&mut s.commit_summary_edit, &format!("{em_s} {cur}"));
                            }
                            s.autocomplete_kind = None;
                            s.open_dropdown = None;
                        },
                    ));
                }
            }
            let menu = col()
                .key("emoji-picker-popover")
                .w(290.0)
                .max_h(260.0)
                .padding(6.0)
                .radius(t.radius_md)
                .fill(c(t.surface_elevated))
                .border(t.panel_border_width, c(t.border))
                .scroll(ScrollSpec::default())
                .child(list);
            (AnchorAlign::Left, 290.0, 260.0, wrap_menu_panel(id, menu, t))
        }
        DropdownId::RepoPicker => {
            // Kept for backwards compatibility if triggered programmatically
            let mut list = col().gap(2.0).w_full();
            for (idx, rp) in s.prefs.recent_repos.iter().enumerate() {
                let path = rp.clone();
                let active = path == s.repo_path;
                let name = std::path::Path::new(&path)
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or(&path)
                    .to_string();
                list = list.child(popover_check_item(
                    format!("repo-pick-{idx}"),
                    &name,
                    None,
                    active,
                    t,
                    move |s| {
                        s.open_dropdown = None;
                        s.try_open_startup_repo(&path);
                    },
                ));
            }
            list = list.child(popover_divider(t)).child(popover_item(
                "repo-pick-open-modal",
                s.i18n.t(s.locale, "app.menu.openRepo"),
                Some("Ctrl+O"),
                false,
                false,
                t,
                |s| s.open_open_repo_modal(),
            ));
            let menu = col()
                .key("repo-picker-popover")
                .w(260.0)
                .padding(6.0)
                .radius(t.radius_md)
                .fill(c(t.surface_elevated))
                .border(t.panel_border_width, c(t.border))
                .child(list);
            (AnchorAlign::Left, 260.0, 240.0, wrap_menu_panel(id, menu, t))
        }
        DropdownId::TerminalShell => {
            let mut list = col().gap(2.0).w_full();
            for sh in ["powershell", "bash", "cmd", "zsh"] {
                let sh_s = sh.to_string();
                let active = s.terminal_shell == sh;
                list = list.child(popover_check_item(
                    format!("term-sh-{sh}"),
                    sh,
                    None,
                    active,
                    t,
                    move |s| {
                        s.terminal_shell = sh_s.clone();
                        s.open_dropdown = None;
                    },
                ));
            }
            let menu = col()
                .key("terminal-shell-popover")
                .w(180.0)
                .padding(6.0)
                .radius(t.radius_md)
                .fill(c(t.surface_elevated))
                .border(t.panel_border_width, c(t.border))
                .child(list);
            (AnchorAlign::Left, 180.0, 150.0, wrap_menu_panel(id, menu, t))
        }
    };

    let [menu_w, menu_h] = s
        .dropdown_menu_sizes
        .get(&id)
        .copied()
        .unwrap_or([est_w, est_h]);
    let (x, y) = clamp_menu_pos(anchor, menu_w, menu_h, s.window_size, align);

    Some(
        el().key("floating-dropdown-overlay")
            .absolute(0.0, 0.0)
            .w_full()
            .h_full()
            .on_escape(|s: &mut ForgeAppState, _tx| {
                s.open_dropdown = None;
                s.sync_popover_open = false;
            })
            .child(
                el().key("floating-dropdown-backdrop")
                    .absolute(0.0, 0.0)
                    .w_full()
                    .h_full()
                    .on_press(|s: &mut ForgeAppState| {
                        s.open_dropdown = None;
                        s.sync_popover_open = false;
                    }),
            )
            .child(panel.absolute(x, y)),
    )
}
