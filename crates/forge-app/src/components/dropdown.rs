use crate::components::icons::{icon, Icon};
use crate::components::{
    avatar_chip, badge_pill, checkbox_row, forge_text_input, input_box, link_btn,
    radio_row, with_shadow,
};
use crate::platform::primary_modifier_label;
use crate::state::{
    c, AnchorRect, ConfirmAction, DropdownId, ForgeAppState, ModalKind, RowDensity, SettingsTab,
    ToolsModalTab,
};
use crate::utils::set_text_edit;
use forge_theme::ForgeTokens;
use rune::tok::type_;
use rune::{col, el, row, text, Cursor, El, ScrollSpec};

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
    dropdown_trigger_inner(key, id, None, None, label, is_open, t, on_toggle)
}

/// Trigger button with a leading vector icon and optional max width for filter dropdowns.
pub fn dropdown_trigger_icon_capped<F>(
    key: impl Into<String>,
    id: DropdownId,
    leading_icon: Icon,
    label: &str,
    max_w: f32,
    is_open: bool,
    t: ForgeTokens,
    on_toggle: F,
) -> El
where
    F: Fn(&mut ForgeAppState) + 'static,
{
    dropdown_trigger_inner(key, id, Some(leading_icon), Some(max_w), label, is_open, t, on_toggle)
}

fn dropdown_trigger_inner<F>(
    key: impl Into<String>,
    id: DropdownId,
    leading_icon: Option<Icon>,
    max_w: Option<f32>,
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
        .min_w(0.0)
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
            s.set_dropdown_anchor(id, rect);
        })
        .on_press(on_toggle);

    if let Some(mw) = max_w {
        trigger = trigger.max_w(mw);
    }
    if t.hard_shadow {
        trigger = with_shadow(trigger, t, t.shadow_sm_offset);
    }

    let mut left = row().min_w(0.0).grow(1.0).shrink().gap(6.0).items_center();
    if let Some(ic) = leading_icon {
        left = left.child(icon(ic, 12.0, if is_open { t.text_accent } else { t.text_muted }).shrink_by(0.0));
    }
    left = left.child(
        text(label.to_string())
            .font(type_::BODY)
            .color(c(t.text))
            .min_w(0.0)
            .shrink()
            .truncate(),
    );

    trigger.child(
        row()
            .min_w(0.0)
            .gap(8.0)
            .items_center()
            .justify_between()
            .child(left)
            .child(
                icon(
                    if is_open { Icon::ChevronUp } else { Icon::ChevronDown },
                    12.0,
                    t.text_muted,
                )
                .shrink_by(0.0),
            ),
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
        .min_w(0.0)
        .justify_between()
        .items_center()
        .gap(12.0)
        .child(
            text(label.to_string())
                .font(type_::BODY)
                .color(text_col)
                .min_w(0.0)
                .grow(1.0)
                .shrink()
                .truncate(),
        );
    if let Some(h) = hint {
        r = r.child(
            text(h.to_string())
                .font(type_::LABEL)
                .color(c(t.text_muted))
                .shrink_by(0.0),
        );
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
    let mut left = row().min_w(0.0).grow(1.0).shrink().gap(8.0).items_center();
    left = left.child(if active {
        icon(Icon::Check, 13.0, t.accent).shrink_by(0.0)
    } else {
        el().size(13.0, 13.0).shrink_by(0.0)
    });
    left = left.child(
        text(label.to_string())
            .font(type_::BODY)
            .color(if active { c(t.text_accent) } else { c(t.text) })
            .min_w(0.0)
            .shrink()
            .truncate(),
    );
    let mut r = row().w_full().min_w(0.0).justify_between().items_center().gap(10.0).child(left);
    if let Some(h) = hint {
        r = r.child(
            text(h.to_string())
                .font(type_::LABEL)
                .color(c(t.text_muted))
                .shrink_by(0.0),
        );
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
        .role("menu")
        .modal(true, |s: &mut ForgeAppState| {
            s.open_dropdown = None;
        })
        .on_drawn_layout(move |s: &mut ForgeAppState, r: [f32; 4]| {
            s.set_dropdown_size(id, r[2], r[3]);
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
                        if s.prefs.confirm_force_push {
                            let br = if s.current_branch.is_empty() {
                                s.i18n.t(s.locale, "app.status.activeFallbackBranch").to_string()
                            } else {
                                s.current_branch.clone()
                            };
                            s.confirm_title = s.i18n.t(s.locale, "app.status.forcePushTitle").into();
                            s.confirm_message = s.i18n.t_with(
                                s.locale,
                                "app.status.forcePushMsg",
                                &[("branch", &br)],
                            );
                            s.confirm_target = br;
                            s.confirm_action = ConfirmAction::ForcePush;
                            s.active_modal = Some(ModalKind::Confirm);
                        } else {
                            s.force_push_lease();
                        }
                    },
                ));
            let unpushed_tags_total = s.effective_unpushed_tag_count();
            if unpushed_tags_total > 0 && !s.remotes.is_empty() {
                let count_s = unpushed_tags_total.to_string();
                let label = s.i18n.t_with(
                    s.locale,
                    "app.pushLocalTagsMenu",
                    &[("count", &count_s)],
                );
                menu = menu.child(popover_item(
                    "sync-push-tags-item",
                    &label,
                    Some("tags"),
                    false,
                    !has_commits,
                    t,
                    |s| {
                        s.open_push_tags_modal();
                    },
                ));
            }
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
                    .child(avatar_chip(
                        &acc.login,
                        s.account_avatars.get(&acc.id),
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

            let mod_lbl = primary_modifier_label();
            let open_sc = format!("{mod_lbl}+O");
            let palette_sc = format!("{mod_lbl}+K");
            let term_sc = format!("{mod_lbl}+`");
            let mut menu = col()
                .key("tools-popover-menu")
                .w(280.0)
                .padding(6.0)
                .gap(2.0)
                .radius(t.radius_md)
                .fill(c(t.surface_elevated))
                .border(t.panel_border_width, c(t.border))
                .child(popover_item("menu-open-repo", s.i18n.t(s.locale, "app.menu.openRepo"), Some(&open_sc), false, false, t, |s| {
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
                .child(popover_item("menu-palette", s.i18n.t(s.locale, "palette.title"), Some(&palette_sc), false, false, t, |s| {
                    s.open_dropdown = None;
                    s.command_palette_open = true;
                }))
                .child(popover_item("menu-terminal", s.i18n.t(s.locale, "terminal.toggleCommand"), Some(&term_sc), false, !has_repo, t, |s| {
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
                );
            let settings_sc = format!("{mod_lbl}+,");
            menu = menu
                .child(popover_item("menu-settings", s.i18n.t(s.locale, "app.menu.settings"), Some(&settings_sc), false, false, t, |s| {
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
                            |s| {
                                s.show_file_panel = !s.show_file_panel;
                                s.persist_prefs();
                            },
                        ))
                        .child(panel_row(
                            "ws-toggle-commit",
                            s.i18n.t(s.locale, "workspaceSettings.panelCommit"),
                            s.show_commit_panel,
                            |s| {
                                s.show_commit_panel = !s.show_commit_panel;
                                s.persist_prefs();
                            },
                        ))
                        .child(panel_row(
                            "ws-toggle-diff",
                            s.i18n.t(s.locale, "workspaceSettings.panelDiff"),
                            s.show_diff_panel,
                            |s| {
                                s.show_diff_panel = !s.show_diff_panel;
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
                .child(
                    text(s.i18n.t(s.locale, "workspaceSettings.hint"))
                        .font(type_::LABEL)
                        .color(c(t.text_muted))
                        .w_full()
                        .min_w(0.0)
                        .wrap(),
                );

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
                .child(input_box(
                    row()
                        .w_full()
                        .min_w(0.0)
                        .items_center()
                        .pl(8.0)
                        .gap(4.0)
                        .child(icon(Icon::Search, 12.0, t.text_muted))
                        .child(
                            forge_text_input(
                                &s.dropdown_search_edit,
                                "hb-search-input",
                                s.i18n.t(s.locale, "history.branchFilterSearch"),
                                12.0,
                                t,
                            )
                            .autofocus()
                            .on_edit(|s: &mut ForgeAppState| &mut s.dropdown_search_edit)
                            .grow(1.0),
                        ),
                    false,
                    t,
                ))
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
                let tag_del = tag.clone();
                let active = s.history_selected_tag.as_deref() == Some(tag_name.as_str());
                list = list.child(
                    row()
                        .w_full()
                        .min_w(0.0)
                        .gap(4.0)
                        .items_center()
                        .child(
                            el().min_w(0.0).grow(1.0).shrink().child(popover_check_item(
                                format!("ht-item-{idx}"),
                                tag,
                                None,
                                active,
                                t,
                                move |s: &mut ForgeAppState| {
                                    s.history_selected_tag = Some(tag_name.clone());
                                    s.open_dropdown = None;
                                },
                            )),
                        )
                        .child(
                            el().key(format!("ht-del-{idx}"))
                                .size(22.0, 22.0)
                                .center()
                                .shrink_by(0.0)
                                .radius(t.radius_sm)
                                .hover_fill(c(t.danger_bg))
                                .cursor(Cursor::Pointer)
                                .on_press(move |s: &mut ForgeAppState| {
                                    s.open_dropdown = None;
                                    s.confirm_title = s.i18n.t(s.locale, "app.status.deleteTagTitle").into();
                                    s.confirm_message = s.i18n.t_with(
                                        s.locale,
                                        "app.status.deleteTagMsg",
                                        &[("name", &tag_del)],
                                    );
                                    s.confirm_target = tag_del.clone();
                                    s.confirm_action = ConfirmAction::DeleteTag;
                                    s.active_modal = Some(ModalKind::Confirm);
                                })
                                .child(icon(Icon::Close, 10.0, t.text_muted)),
                        ),
                );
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
                .child(input_box(
                    row()
                        .w_full()
                        .min_w(0.0)
                        .items_center()
                        .pl(8.0)
                        .gap(4.0)
                        .child(icon(Icon::Search, 12.0, t.text_muted))
                        .child(
                            forge_text_input(
                                &s.dropdown_search_edit,
                                "ht-search-input",
                                s.i18n.t(s.locale, "history.tagSearchPlaceholder"),
                                12.0,
                                t,
                            )
                            .autofocus()
                            .on_edit(|s: &mut ForgeAppState| &mut s.dropdown_search_edit)
                            .grow(1.0),
                        ),
                    false,
                    t,
                ))
                .child(col().w_full().max_h(210.0).scroll(ScrollSpec::default()).child(list));
            (AnchorAlign::Left, 250.0, 290.0, wrap_menu_panel(id, menu, t))
        }
        DropdownId::HistoryColSettings => {
            let mut order_rows = col().w_full().gap(4.0);
            for (i, col_id) in s.history_column_order.iter().enumerate() {
                if *col_id == "graph" || *col_id == "commit" {
                    continue;
                }
                let label = match col_id.as_str() {
                    "changes" => s.i18n.t(s.locale, "history.colChanges"),
                    "author" => s.i18n.t(s.locale, "history.colAuthor"),
                    "sha" => s.i18n.t(s.locale, "history.colSha"),
                    _ => s.i18n.t(s.locale, "history.colDateTime"),
                };
                let can_up = i > 2 && i < s.history_column_order.len();
                let can_dn = i + 1 < s.history_column_order.len();
                let mut up_btn = el()
                    .key(format!("col-up-{i}"))
                    .size(22.0, 20.0)
                    .center()
                    .radius(t.radius_sm)
                    .fill(if can_up { c(t.surface) } else { c(t.bg_subtle) })
                    .border(1.0, c(t.border_muted))
                    .help(s.i18n.t(s.locale, "app.tooltip.colMoveUp"));
                if can_up {
                    up_btn = up_btn
                        .hover_fill(c(t.bg_hover))
                        .cursor(Cursor::Pointer)
                        .on_press(move |s: &mut ForgeAppState| {
                            if i > 2 && i < s.history_column_order.len() {
                                s.history_column_order.swap(i, i - 1);
                                s.persist_prefs();
                            }
                        });
                } else {
                    up_btn = up_btn.disabled(true).opacity(0.45).cursor(Cursor::NotAllowed);
                }

                let mut dn_btn = el()
                    .key(format!("col-dn-{i}"))
                    .size(22.0, 20.0)
                    .center()
                    .radius(t.radius_sm)
                    .fill(if can_dn { c(t.surface) } else { c(t.bg_subtle) })
                    .border(1.0, c(t.border_muted))
                    .help(s.i18n.t(s.locale, "app.tooltip.colMoveDown"));
                if can_dn {
                    dn_btn = dn_btn
                        .hover_fill(c(t.bg_hover))
                        .cursor(Cursor::Pointer)
                        .on_press(move |s: &mut ForgeAppState| {
                            if i + 1 < s.history_column_order.len() {
                                s.history_column_order.swap(i, i + 1);
                                s.persist_prefs();
                            }
                        });
                } else {
                    dn_btn = dn_btn.disabled(true).opacity(0.45).cursor(Cursor::NotAllowed);
                }

                order_rows = order_rows.child(
                    row()
                        .w_full()
                        .justify_between()
                        .items_center()
                        .child(text(label).font(type_::LABEL).color(c(t.text_secondary)))
                        .child(
                            row()
                                .gap(4.0)
                                .child(up_btn.child(icon(Icon::ChevronUp, 11.0, if can_up { t.text } else { t.text_muted })))
                                .child(dn_btn.child(icon(Icon::ChevronDown, 11.0, if can_dn { t.text } else { t.text_muted }))),
                        ),
                );
            }
            let menu = col()
                .key("history-col-settings-popover")
                .w(260.0)
                .padding(10.0)
                .gap(6.0)
                .radius(t.radius_md)
                .fill(c(t.surface_elevated))
                .border(t.panel_border_width, c(t.border))
                .child(text(s.i18n.t(s.locale, "history.columnVisibility")).font(type_::LABEL).color(c(t.text_muted)))
                .child(checkbox_row("hc-changes", s.i18n.t(s.locale, "history.colChanges"), s.history_show_changes, t, |s| {
                    s.history_show_changes = !s.history_show_changes;
                    s.persist_prefs();
                }))
                .child(checkbox_row("hc-author", s.i18n.t(s.locale, "history.colAuthor"), s.history_show_author, t, |s| {
                    s.history_show_author = !s.history_show_author;
                    s.persist_prefs();
                }))
                .child(checkbox_row("hc-sha", s.i18n.t(s.locale, "history.colSha"), s.history_show_sha, t, |s| {
                    s.history_show_sha = !s.history_show_sha;
                    s.persist_prefs();
                }))
                .child(checkbox_row("hc-date", s.i18n.t(s.locale, "history.colDateTime"), s.history_show_date, t, |s| {
                    s.history_show_date = !s.history_show_date;
                    s.persist_prefs();
                }))
                .child(popover_divider(t))
                .child(text(s.i18n.t(s.locale, "uiText.columnOrder")).font(type_::LABEL).color(c(t.text_muted)))
                .child(order_rows)
                .child(popover_divider(t))
                .child(text(s.i18n.t(s.locale, "history.rowDensity")).font(type_::LABEL).color(c(t.text_muted)))
                .child(radio_row("hc-dens-comf", s.i18n.t(s.locale, "uiText.densityComfortableShort"), s.row_density == RowDensity::Comfortable, t, |s| {
                    s.row_density = RowDensity::Comfortable;
                    s.persist_prefs();
                }))
                .child(radio_row("hc-dens-comp", s.i18n.t(s.locale, "uiText.densityCompactShort"), s.row_density == RowDensity::Compact, t, |s| {
                    s.row_density = RowDensity::Compact;
                    s.persist_prefs();
                }))
                .child(radio_row("hc-dens-dens", s.i18n.t(s.locale, "uiText.densityDenseShort"), s.row_density == RowDensity::Dense, t, |s| {
                    s.row_density = RowDensity::Dense;
                    s.persist_prefs();
                }))
                .child(popover_divider(t))
                .child(text(s.i18n.t(s.locale, "history.dateFormat")).font(type_::LABEL).color(c(t.text_muted)))
                .child(radio_row("hc-fmt-rel", s.i18n.t(s.locale, "history.dateRelative"), s.history_date_relative, t, |s| {
                    s.history_date_relative = true;
                    s.persist_prefs();
                }))
                .child(radio_row("hc-fmt-abs", s.i18n.t(s.locale, "history.dateAbsolute"), !s.history_date_relative, t, |s| {
                    s.history_date_relative = false;
                    s.persist_prefs();
                }));

            (AnchorAlign::Right, 260.0, 460.0, wrap_menu_panel(id, menu, t))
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
                .child(input_box(
                    row()
                        .w_full()
                        .min_w(0.0)
                        .items_center()
                        .pl(8.0)
                        .gap(4.0)
                        .child(icon(Icon::Search, 12.0, t.text_muted))
                        .child(
                            forge_text_input(
                                &s.dropdown_search_edit,
                                "cmp-ref-search",
                                s.i18n.t(s.locale, "compareModal.searchRefPlaceholder"),
                                12.0,
                                t,
                            )
                            .autofocus()
                            .on_edit(|s: &mut ForgeAppState| &mut s.dropdown_search_edit)
                            .grow(1.0),
                        ),
                    false,
                    t,
                ))
                .child(col().w_full().max_h(210.0).scroll(ScrollSpec::default()).child(list));
            (AnchorAlign::Left, 268.0, 290.0, wrap_menu_panel(id, menu, t))
        }
        DropdownId::PullMessageBranch => {
            let mut list = col().gap(2.0).w_full();
            for (idx, b) in s.branches.iter().enumerate() {
                let b_owned = b.clone();
                let active = s.modal_input_1_edit.text == b_owned;
                list = list.child(popover_check_item(
                    format!("pm-branch-{idx}"),
                    b,
                    None,
                    active,
                    t,
                    move |s: &mut ForgeAppState| {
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
        DropdownId::CommitAutocomplete => {
            let q = s.autocomplete_query.clone();
            let mut list = col().gap(2.0).w_full();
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
            let menu = col()
                .key("commit-autocomplete-popover")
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
                let (name, folder_opt) = s.repo_display_with_folder(&path);
                let disp = if let Some(f) = folder_opt {
                    format!("{name} ({f})")
                } else {
                    name
                };
                list = list.child(popover_check_item(
                    format!("repo-pick-{idx}"),
                    &disp,
                    None,
                    active,
                    t,
                    move |s| {
                        s.open_dropdown = None;
                        s.try_open_startup_repo(&path);
                    },
                ));
            }
            let open_sc = format!("{}+O", primary_modifier_label());
            list = list.child(popover_divider(t)).child(popover_item(
                "repo-pick-open-modal",
                s.i18n.t(s.locale, "app.menu.openRepo"),
                Some(&open_sc),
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
        DropdownId::TerminalShell | DropdownId::TerminalLaunch => {
            let mut list = col().gap(2.0).w_full();
            let profiles = s.terminal_cached_profiles.clone();
            for p in &profiles {
                let pid = p.id.clone();
                let mut label = p.label.clone();
                if p.is_custom {
                    label.push_str(s.i18n.t(s.locale, "uiText.customSuffix"));
                }
                let is_def = p.is_default;
                let default_lbl = s.i18n.t(s.locale, "uiText.defaultBadge");
                list = list.child(popover_check_item(
                    format!("term-launch-{}", p.id),
                    &label,
                    is_def.then_some(default_lbl),
                    is_def,
                    t,
                    move |s| {
                        s.add_terminal_tab_with_profile(Some(&pid));
                        s.open_dropdown = None;
                    },
                ));
            }
            list = list
                .child(el().w_full().h(1.0).my(3.0).fill(c(t.border_muted)))
                .child(popover_item(
                    "term-configure-profiles",
                    s.i18n.t(s.locale, "uiText.configureProfiles"),
                    None,
                    false,
                    false,
                    t,
                    |s| {
                        s.open_dropdown = None;
                        s.open_settings_modal(crate::state::SettingsTab::Terminal);
                    },
                ));
            let est_h = (profiles.len() as f32 * 28.0 + 48.0).clamp(120.0, 340.0);
            let menu = col()
                .key("terminal-shell-popover")
                .w(240.0)
                .padding(6.0)
                .radius(t.radius_md)
                .fill(c(t.surface_elevated))
                .border(t.panel_border_width, c(t.border))
                .child(list);
            (AnchorAlign::Left, 240.0, est_h, wrap_menu_panel(id, menu, t))
        }
        DropdownId::TerminalPaneContext => {
            let pane_id = s
                .terminal_pane_ctx_pane_id
                .clone()
                .or_else(|| s.active_terminal_pane_id())
                .unwrap_or_default();
            let pid_copy = pane_id.clone();
            let pid_paste = pane_id.clone();
            let pid_sel = pane_id.clone();
            let pid_clear = pane_id.clone();
            let pid_kill = pane_id.clone();
            let list = col()
                .gap(2.0)
                .w_full()
                .child(popover_item(
                    "term-ctx-copy",
                    s.i18n.t(s.locale, "uiText.copy"),
                    Some("Ctrl+Shift+C"),
                    false,
                    false,
                    t,
                    move |s| {
                        if let Some(sel) = s.terminal_manager.selected_text(&pid_copy) {
                            let _ = sel;
                            let msg = s.i18n.t(s.locale, "statusMsg.terminalCopyHint").to_string();
                            s.set_status(msg, false);
                        }
                        s.open_dropdown = None;
                    },
                ))
                .child(popover_item(
                    "term-ctx-paste",
                    s.i18n.t(s.locale, "uiText.paste"),
                    Some("Ctrl+V"),
                    false,
                    false,
                    t,
                    move |s| {
                        let _ = &pid_paste;
                        let msg = s.i18n.t(s.locale, "statusMsg.terminalPasteHint").to_string();
                        s.set_status(msg, false);
                        s.open_dropdown = None;
                    },
                ))
                .child(popover_item(
                    "term-ctx-select-all",
                    s.i18n.t(s.locale, "uiText.selectAll"),
                    None,
                    false,
                    false,
                    t,
                    move |s| {
                        s.terminal_manager.select_all(&pid_sel);
                        s.terminal_revision = s.terminal_revision.wrapping_add(1);
                        s.open_dropdown = None;
                    },
                ))
                .child(el().w_full().h(1.0).my(2.0).fill(c(t.border_muted)))
                .child(popover_item(
                    "term-ctx-split-h",
                    s.i18n.t(s.locale, "uiText.splitRight"),
                    Some("Ctrl+Shift+5"),
                    false,
                    false,
                    t,
                    |s| {
                        s.split_active_terminal_pane(crate::state::SplitDirection::Horizontal);
                        s.open_dropdown = None;
                    },
                ))
                .child(popover_item(
                    "term-ctx-split-v",
                    s.i18n.t(s.locale, "uiText.splitDown"),
                    None,
                    false,
                    false,
                    t,
                    |s| {
                        s.split_active_terminal_pane(crate::state::SplitDirection::Vertical);
                        s.open_dropdown = None;
                    },
                ))
                .child(el().w_full().h(1.0).my(2.0).fill(c(t.border_muted)))
                .child(popover_item(
                    "term-ctx-clear",
                    s.i18n.t(s.locale, "uiText.clearTerminal"),
                    Some("Ctrl+K"),
                    false,
                    false,
                    t,
                    move |s| {
                        s.terminal_manager.clear_screen(&pid_clear);
                        s.terminal_revision = s.terminal_revision.wrapping_add(1);
                        s.open_dropdown = None;
                    },
                ))
                .child(popover_item(
                    "term-ctx-kill",
                    s.i18n.t(s.locale, "uiText.killPane"),
                    None,
                    false,
                    false,
                    t,
                    move |s| {
                        s.close_terminal_pane(&pid_kill);
                        s.open_dropdown = None;
                    },
                ));
            let menu = col()
                .key("terminal-pane-ctx-popover")
                .w(210.0)
                .padding(6.0)
                .radius(t.radius_md)
                .fill(c(t.surface_elevated))
                .border(t.panel_border_width, c(t.border))
                .child(list);
            (AnchorAlign::Left, 210.0, 230.0, wrap_menu_panel(id, menu, t))
        }
        DropdownId::TerminalTabContext => {
            let idx = s.terminal_tab_ctx_idx.unwrap_or(s.active_terminal_idx);
            let list = col()
                .gap(2.0)
                .w_full()
                .child(popover_item(
                    "term-tab-ctx-rename",
                    s.i18n.t(s.locale, "uiText.renameTab"),
                    None,
                    false,
                    false,
                    t,
                    move |s| {
                        if let Some(tab) = s.terminal_tabs.get(idx) {
                            let cur = tab.display_title(&s.terminal_panes);
                            crate::utils::set_text_edit(&mut s.terminal_rename_edit, &cur);
                            s.terminal_renaming_tab = Some(idx);
                        }
                        s.open_dropdown = None;
                    },
                ))
                .child(popover_item(
                    "term-tab-ctx-dup",
                    s.i18n.t(s.locale, "uiText.newTabSameShell"),
                    None,
                    false,
                    false,
                    t,
                    move |s| {
                        let sh = s.terminal_tabs.get(idx).map(|t| t.shell_kind.clone());
                        s.add_terminal_tab_with_profile(sh.as_deref());
                        s.open_dropdown = None;
                    },
                ))
                .child(popover_item(
                    "term-tab-ctx-close",
                    s.i18n.t(s.locale, "uiText.closeTab"),
                    None,
                    false,
                    s.terminal_tabs.len() <= 1,
                    t,
                    move |s| {
                        s.close_terminal_tab(idx);
                        s.open_dropdown = None;
                    },
                ));
            let menu = col()
                .key("terminal-tab-ctx-popover")
                .w(200.0)
                .padding(6.0)
                .radius(t.radius_md)
                .fill(c(t.surface_elevated))
                .border(t.panel_border_width, c(t.border))
                .child(list);
            (AnchorAlign::Left, 200.0, 100.0, wrap_menu_panel(id, menu, t))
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
            })
            .child(
                el().key("floating-dropdown-backdrop")
                    .absolute(0.0, 0.0)
                    .w_full()
                    .h_full(),
            )
            .child(panel.absolute(x, y)),
    )
}
