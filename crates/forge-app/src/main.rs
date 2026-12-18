mod components;
mod modals;
mod platform;
mod state;
mod utils;
mod views;

use components::context_menu::{open_branch_header_context_menu, open_repo_header_context_menu};
use components::dropdown::floating_dropdown_overlay;
use components::icons::{icon, Icon};
use components::{
    avatar_badge, badge_pill, command_palette_overlay, context_menu_overlay, control_btn,
    icon_btn, input_box, primary_btn, provider_icon, round_pill, secondary_btn, status_dot,
    with_shadow,
};
use forge_core::git::providers::HostingProvider;
use forge_theme::ForgeTokens;
use modals::modal_overlay;
use rune::tok::type_;
use rune::{col, el, row, text, text_input, AppSpec, Cursor, Cx, El, Key, KeyEvent, PointerPress, ScrollSpec};
use state::{
    c, ActiveView, DropdownId, ForgeAppState, ModalKind, SettingsTab,
};
use views::{changes_view, diff_view, history_view};

pub fn view(s: &ForgeAppState, _cx: &mut Cx<ForgeAppState>) -> El {
    let t = s.tokens();
    let has_repo = s.repo_status.is_some();
    let has_commits = s.repo_status.as_ref().is_some_and(|st| st.has_commits);
    let has_remote = !s.remotes.is_empty();

    let branch_sync_badge = if !s.ahead_behind.has_remote {
        (
            s.i18n.t(s.locale, "app.branchMeta.local").to_string(),
            t.bg_subtle,
            t.text_muted,
        )
    } else if s.behind > 0 || s.ahead > 0 {
        let mut parts = Vec::new();
        if s.behind > 0 {
            parts.push(format!("↓{}", s.behind));
        }
        if s.ahead > 0 {
            parts.push(format!("↑{}", s.ahead));
        }
        (parts.join(" "), t.warn_bg, t.warning)
    } else {
        (
            s.i18n.t(s.locale, "app.branchMeta.synced").to_string(),
            t.diff_add_bg,
            t.diff_add_text,
        )
    };

    let pull_label = if s.behind > 0 {
        format!("{} ↓{}", s.i18n.t(s.locale, "app.pull"), s.behind)
    } else {
        s.i18n.t(s.locale, "app.pull").to_string()
    };
    let push_count = if s.ahead_behind.has_upstream {
        s.ahead
    } else {
        s.ahead_behind.unpushed_commits
    };
    let needs_publish_branch = has_commits && !s.ahead_behind.has_upstream;
    let push_base = if needs_publish_branch {
        s.i18n.t(s.locale, "app.pushBranch")
    } else {
        s.i18n.t(s.locale, "app.push")
    };
    let push_label = if push_count > 0 {
        format!("{push_base} ↑{push_count}")
    } else {
        push_base.to_string()
    };

    let display_repo_name = if has_repo {
        s.prefs
            .repo_aliases
            .get(&s.repo_path)
            .cloned()
            .unwrap_or_else(|| s.repo_name.clone())
    } else {
        s.i18n.t(s.locale, "app.openRepo").to_string()
    };

    // Header Left: Repo Pill + Branch Pill
    let mut header_left = row().key("header-left").gap(6.0).items_center().child(
        with_shadow(
            el().key("repo-picker-pill")
                .h(30.0)
                .px(10.0)
                .radius(t.radius_sm)
                .fill(c(t.bg_panel))
                .hover_fill(c(t.bg_subtle))
                .hover_border(c(t.border_strong))
                .border(t.control_border_width, c(t.border))
                .cursor(Cursor::Pointer)
                .focusable(true)
                .on_press(|s: &mut ForgeAppState| s.open_open_repo_modal())
                .on_secondary_press(|s: &mut ForgeAppState, p: PointerPress, _tx| {
                    open_repo_header_context_menu(s, p.x, p.y);
                })
                .child(
                    row()
                        .gap(6.0)
                        .items_center()
                        .child(provider_icon(if has_repo { &s.provider } else { "local" }, t))
                        .child(text(display_repo_name).font(type_::TITLE).color(c(t.text)))
                        .child(icon(Icon::ChevronDown, 12.0, t.text_muted)),
                ),
            t,
            t.shadow_sm_offset,
        ),
    );

    if has_repo {
        header_left = header_left.child(
            with_shadow(
                el().key("branch-pill")
                    .h(30.0)
                    .px(10.0)
                    .radius(t.radius_sm)
                    .fill(c(t.bg_panel))
                    .hover_fill(c(t.bg_subtle))
                    .hover_border(c(t.border_strong))
                    .border(t.control_border_width, c(t.border))
                    .cursor(Cursor::Pointer)
                    .focusable(true)
                    .on_press(|s: &mut ForgeAppState| {
                        s.modal_error = None;
                        s.active_modal = Some(ModalKind::Branch);
                    })
                    .on_secondary_press(|s: &mut ForgeAppState, p: PointerPress, _tx| {
                        open_branch_header_context_menu(s, p.x, p.y);
                    })
                    .child(
                        row()
                            .gap(6.0)
                            .items_center()
                            .child(icon(Icon::Branch, 13.0, t.text_accent))
                            .child(text(s.current_branch.clone()).font(type_::BODY).color(c(t.text)))
                            .child(round_pill(
                                branch_sync_badge.0,
                                branch_sync_badge.1,
                                branch_sync_badge.2,
                                t,
                            )),
                    ),
                t,
                t.shadow_sm_offset,
            ),
        );
    }

    // Header Center: Segmented Nav Tabs
    let header_center = row()
        .key("header-center")
        .items_center()
        .child(
            el().key("header-tabs")
                .padding(2.0)
                .radius(t.radius_sm)
                .fill(c(t.bg))
                .border(t.control_border_width, c(t.border))
                .child(
                    row()
                        .gap(2.0)
                        .items_center()
                        .child(nav_tab(
                            "nav-tab-changes",
                            s.i18n.t(s.locale, "app.tabChanges"),
                            if has_repo { Some(s.files.len()) } else { None },
                            ActiveView::Changes,
                            s.active_view,
                            t,
                        ))
                        .child(nav_tab(
                            "nav-tab-history",
                            s.i18n.t(s.locale, "app.tabHistory"),
                            None,
                            ActiveView::History,
                            s.active_view,
                            t,
                        )),
                ),
        );

    // Header Right: Sync Group / Actions / Quick Icons / Account Chip / Tools Menu
    let mut header_right = row()
        .key("header-right")
        .flex_wrap()
        .gap(6.0)
        .items_center();

    if has_repo {
        if !has_remote {
            header_right = header_right
                .child(
                    secondary_btn("connect-remote-btn", s.i18n.t(s.locale, "app.connectRemote"), t)
                        .on_press(|s: &mut ForgeAppState| s.open_remotes_modal()),
                )
                .child(
                    primary_btn("publish-github-btn", s.i18n.t(s.locale, "app.publishToGithub"), false, t)
                        .on_press(|s: &mut ForgeAppState| s.open_publish_modal()),
                );
        } else {
            let sync_group = with_shadow(
                row()
                    .key("sync-btn-group")
                    .gap(0.0)
                    .items_center()
                    .radius(t.radius_sm)
                    .border(t.control_border_width, c(t.border)),
                t,
                t.shadow_sm_offset,
            )
                .child(
                    el().key("fetch-btn")
                        .h(28.0)
                        .px(9.0)
                        .center()
                        .fill(c(t.surface_elevated))
                        .hover_fill(c(t.bg_subtle))
                        .border_sides([0.0, 1.0, 0.0, 0.0], c(t.border))
                        .cursor(Cursor::Pointer)
                        .on_press(|s: &mut ForgeAppState| {
                            s.open_dropdown = None;
                            s.fetch_origin();
                        })
                        .child(text(s.i18n.t(s.locale, "app.fetch")).font(type_::BODY).color(c(t.text))),
                )
                .child(
                    el().key("pull-btn")
                        .h(28.0)
                        .px(9.0)
                        .center()
                        .fill(if s.behind > 0 { c(t.bg_selected) } else { c(t.surface_elevated) })
                        .hover_fill(c(t.bg_subtle))
                        .border_sides([0.0, 1.0, 0.0, 0.0], c(t.border))
                        .cursor(if has_commits { Cursor::Pointer } else { Cursor::NotAllowed })
                        .disabled(!has_commits)
                        .opacity(if has_commits { 1.0 } else { 0.5 })
                        .on_press(|s: &mut ForgeAppState| {
                            s.open_dropdown = None;
                            s.pull_origin();
                        })
                        .child(text(pull_label).font(type_::BODY).color(if s.behind > 0 { c(t.text_accent) } else { c(t.text) })),
                )
                .child(
                    el().key("push-btn")
                        .h(28.0)
                        .px(9.0)
                        .center()
                        .fill(if (push_count > 0 || needs_publish_branch) && has_commits {
                            c(t.bg_selected)
                        } else {
                            c(t.surface_elevated)
                        })
                        .hover_fill(c(t.bg_subtle))
                        .border_sides([0.0, 1.0, 0.0, 0.0], c(t.border))
                        .cursor(if has_commits { Cursor::Pointer } else { Cursor::NotAllowed })
                        .disabled(!has_commits)
                        .opacity(if has_commits { 1.0 } else { 0.5 })
                        .on_press(|s: &mut ForgeAppState| {
                            s.open_dropdown = None;
                            s.push_origin();
                        })
                        .child(text(push_label).font(type_::BODY).color(
                            if (push_count > 0 || needs_publish_branch) && has_commits {
                                c(t.text_accent)
                            } else {
                                c(t.text)
                            },
                        )),
                )
                .child(
                    el().key("sync-popover-toggle")
                        .h(28.0)
                        .px(6.0)
                        .center()
                        .fill(if s.open_dropdown == Some(DropdownId::SyncMenu) {
                            c(t.bg_selected)
                        } else {
                            c(t.surface_elevated)
                        })
                        .hover_fill(c(t.bg_subtle))
                        .cursor(Cursor::Pointer)
                        .on_drawn_layout(|s: &mut ForgeAppState, r| {
                            s.dropdown_anchors.insert(
                                DropdownId::SyncMenu,
                                state::AnchorRect { x: r[0], y: r[1], w: r[2], h: r[3] },
                            );
                        })
                        .on_press(|s: &mut ForgeAppState| s.toggle_dropdown(DropdownId::SyncMenu))
                        .child(icon(Icon::ChevronDown, 12.0, t.text)),
                );
            header_right = header_right.child(sync_group);
        }

        if s.hosting_web_url.is_some() || s.provider == "github" {
            header_right = header_right.child(
                secondary_btn("pr-btn", s.i18n.t(s.locale, "app.prIssuesBtn"), t)
                    .on_press(|s: &mut ForgeAppState| s.open_pr_modal(0)),
            );
        }

        header_right = header_right
            .child(
                secondary_btn("ai-toolbar-btn", "✦ AI", t).on_press(|s: &mut ForgeAppState| {
                    s.ai_task = "custom_ask".into();
                    s.active_modal = Some(ModalKind::AiAssistant);
                }),
            )
            .child(
                control_btn("terminal-toggle-btn", ">_", s.terminal_open, t)
                    .on_press(|s: &mut ForgeAppState| s.terminal_open = !s.terminal_open),
            )
            .child(
                secondary_btn(
                    "cmd-palette-btn",
                    format!("{}+K", platform::primary_modifier_label()),
                    t,
                )
                .on_press(|s: &mut ForgeAppState| s.command_palette_open = !s.command_palette_open),
            )
            .child(el().w(1.0).h(18.0).mx(2.0).fill(c(t.border_muted)))
            .child(
                icon_btn("quick-editor-btn", Icon::Code, "Open in editor", false, false, t).on_press(
                    |s: &mut ForgeAppState| {
                        let _ = platform::open_external(&s.repo_path);
                    },
                ),
            )
            .child(
                icon_btn("quick-terminal-btn", Icon::Terminal, "Open in terminal", false, false, t).on_press(
                    |s: &mut ForgeAppState| {
                        s.terminal_open = true;
                    },
                ),
            )
            .child(
                icon_btn("quick-folder-btn", Icon::Folder, "Reveal in file manager", false, false, t).on_press(
                    |s: &mut ForgeAppState| {
                        let _ = platform::open_external(&s.repo_path);
                    },
                ),
            )
            .child(
                icon_btn("quick-stash-btn", Icon::Archive, "Manage stash", false, false, t).on_press(
                    |s: &mut ForgeAppState| s.active_modal = Some(ModalKind::StashPrompt),
                ),
            )
            .child(
                icon_btn(
                    "workspace-layout-dd",
                    Icon::Sliders,
                    "Workspace layout",
                    s.open_dropdown == Some(DropdownId::WorkspaceSettings),
                    false,
                    t,
                )
                .on_drawn_layout(|s: &mut ForgeAppState, r| {
                    s.dropdown_anchors.insert(
                        DropdownId::WorkspaceSettings,
                        state::AnchorRect { x: r[0], y: r[1], w: r[2], h: r[3] },
                    );
                })
                .on_press(|s: &mut ForgeAppState| s.toggle_dropdown(DropdownId::WorkspaceSettings)),
            )
            .child(
                icon_btn("refresh-repo-btn", Icon::Refresh, "Refresh repository", false, false, t).on_press(
                    |s: &mut ForgeAppState| {
                        s.refresh_repo();
                        s.set_status("Refreshed repository", false);
                    },
                ),
            );

        // Header Account Chip
        let account_chip = if let Some(acc) = &s.active_account {
            let initial = acc
                .login
                .chars()
                .next()
                .unwrap_or('?')
                .to_uppercase()
                .to_string();
            let is_warn = s
                .account_health_map
                .get(&acc.id)
                .is_some_and(|h| h == "expired" || h == "sso_required");
            let label = if acc.host != "github.com" {
                format!("@{} · {}", acc.login, acc.host)
            } else {
                format!("@{}", acc.login)
            };
            row()
                .gap(6.0)
                .items_center()
                .child(avatar_badge(&initial, 20.0, is_warn, t))
                .child(text(label).font(type_::BODY).color(c(t.text)))
        } else {
            row()
                .gap(6.0)
                .items_center()
                .child(status_dot(7.0, t.text_muted, t))
                .child(
                    text(s.i18n.t(s.locale, "app.signInGithub"))
                        .font(type_::BODY)
                        .color(c(t.text)),
                )
        };

        header_right = header_right.child(
            with_shadow(
                el().key("account-chip-btn")
                    .h(28.0)
                    .px(9.0)
                    .center()
                    .radius(t.radius_sm)
                    .fill(c(t.surface_elevated))
                    .hover_fill(c(t.bg_subtle))
                    .hover_border(c(t.border_strong))
                    .border(t.control_border_width, c(t.border))
                    .cursor(Cursor::Pointer)
                    .on_press(|s: &mut ForgeAppState| s.open_accounts_modal())
                    .child(account_chip),
                t,
                t.shadow_sm_offset,
            ),
        );
    }

    // Tools menu (···) with optional error/update badge dot
    let has_err_dot = !s.error_logs.is_empty();
    let has_upd_dot = s.update_info.as_ref().is_some_and(|u| u.has_update);
    let mut tools_btn = icon_btn(
        "tools-menu-dd",
        Icon::DotsHorizontal,
        "Tools menu",
        s.open_dropdown == Some(DropdownId::ToolsMenu),
        false,
        t,
    )
    .on_drawn_layout(|s: &mut ForgeAppState, r| {
        s.dropdown_anchors.insert(
            DropdownId::ToolsMenu,
            state::AnchorRect { x: r[0], y: r[1], w: r[2], h: r[3] },
        );
    })
    .on_press(|s: &mut ForgeAppState| s.toggle_dropdown(DropdownId::ToolsMenu));

    if has_err_dot || has_upd_dot {
        tools_btn = tools_btn.child(
            el().absolute(20.0, 2.0)
                .size(7.0, 7.0)
                .radius(t.radius_pill)
                .fill(if has_err_dot { c(t.deleted) } else { c(t.accent) })
                .border(1.0, c(t.bg_sidebar)),
        );
    }
    header_right = header_right.child(tools_btn);

    let app_header = row()
        .key("app-header")
        .w_full()
        .min_h(46.0)
        .flex_wrap()
        .px(12.0)
        .py(6.0)
        .gap(10.0)
        .items_center()
        .justify_between()
        .fill(c(t.bg_sidebar))
        .border_sides([0.0, 0.0, t.panel_border_width, 0.0], c(t.border))
        .child(header_left)
        .child(header_center)
        .child(header_right);

    let main_content = if !has_repo {
        welcome_or_onboarding_view(s, t)
    } else {
        let view_body = match s.active_view {
            ActiveView::Changes => changes_view(s, t),
            ActiveView::History => history_view(s, t),
            ActiveView::Diff => diff_view(s, t),
        };
        let mut workspace_col = col()
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .padding(8.0)
            .gap(8.0)
            .fill(c(t.bg_canvas))
            .child(view_body);
        if s.terminal_open {
            workspace_col = workspace_col.child(components::terminal_drawer::terminal_drawer(s, t));
        }
        workspace_col
    };

    let status_dot_col = if s.status_is_error {
        t.deleted
    } else {
        t.added
    };

    let mut status_bar = row()
        .key("app-status-bar")
        .w_full()
        .min_h(26.0)
        .px(12.0)
        .py(4.0)
        .gap(12.0)
        .items_center()
        .justify_between()
        .fill(c(t.bg_sidebar))
        .border_sides([t.panel_border_width, 0.0, 0.0, 0.0], c(t.border))
        .child(
            row()
                .gap(8.0)
                .items_center()
                .child(status_dot(7.0, status_dot_col, t))
                .child(text(s.status_message.clone()).font(type_::LABEL).color(c(t.text))),
        );

    let mut footer_right = row().gap(10.0).items_center();
    if let Some(upd) = &s.update_info {
        if upd.has_update {
            footer_right = footer_right.child(
                el().key("footer-update-pill")
                    .px(8.0)
                    .py(2.0)
                    .radius(t.radius_pill)
                    .fill(c(t.accent_soft))
                    .hover_fill(c(t.bg_selected))
                    .border(1.0, c(t.accent))
                    .cursor(Cursor::Pointer)
                    .on_press(|s: &mut ForgeAppState| s.open_settings_modal(SettingsTab::Updates))
                    .child(
                        text(s.i18n.t_with(
                            s.locale,
                            "app.status.updateAvailablePill",
                            &[("version", &upd.latest_version)],
                        ))
                        .font(type_::LABEL)
                        .color(c(t.text_accent)),
                    ),
            );
        }
    }
    footer_right = footer_right
        .child(
            text(if has_repo {
                s.repo_path.clone()
            } else {
                s.i18n.t(s.locale, "app.noActiveRepo").to_string()
            })
            .font(type_::LABEL)
            .color(c(t.text_muted)),
        )
        .child(
            text(format!(
                "{} · {} · {}",
                s.skin.label(),
                match s.theme_mode {
                    forge_theme::ThemeMode::Light => "Light",
                    forge_theme::ThemeMode::Dark => "Dark",
                },
                s.locale.code().to_uppercase()
            ))
            .font(type_::LABEL)
            .color(c(t.text_muted)),
        );
    status_bar = status_bar.child(footer_right);

    let mut shell = col()
        .key("app-shell")
        .w_full()
        .h_full()
        .min_h(0.0)
        .fill(c(t.bg_canvas))
        .on_escape(|s: &mut ForgeAppState, _tx| {
            s.close_overlays();
        })
        .on_key_up(|s: &mut ForgeAppState, e: &KeyEvent, _tx| {
            if e.mods.ctrl || e.mods.cmd {
                if e.key == Key::Text("k".into()) || e.key == Key::Text("K".into()) {
                    s.command_palette_open = !s.command_palette_open;
                    return true;
                }
                if e.key == Key::Text("o".into()) || e.key == Key::Text("O".into()) {
                    s.open_open_repo_modal();
                    return true;
                }
                if e.key == Key::Text("`".into()) {
                    s.terminal_open = !s.terminal_open;
                    return true;
                }
            }
            false
        })
        .child(app_header)
        .child(main_content)
        .child(status_bar);

    if let Some(dd) = floating_dropdown_overlay(s, t) {
        shell = shell.child(dd);
    }

    if !s.status_message.is_empty()
        && s.status_message != "Ready"
        && s.status_message != "Ready (no repository opened)"
        && (s.status_is_error
            || s.status_message.to_ascii_lowercase().contains("error")
            || s.status_message.to_ascii_lowercase().contains("failed"))
    {
        shell = shell.child(components::toast::toast_banner(s, t));
    }

    if s.context_menu.open {
        shell = shell.child(context_menu_overlay(s, t));
    }

    if let Some(modal) = s.active_modal {
        shell = shell.child(modal_overlay(modal, s, t));
    }

    if s.command_palette_open {
        shell = shell.child(command_palette_overlay(s, t));
    }

    shell
}

fn welcome_or_onboarding_view(s: &ForgeAppState, t: ForgeTokens) -> El {
    if let Some(pending_dir) = &s.pending_init_repo {
        let dir_owned = pending_dir.clone();
        let form = with_shadow(
            col()
                .key("onboarding-panel")
                .w(560.0)
                .padding(22.0)
                .gap(12.0)
                .radius(t.radius_lg)
                .fill(c(t.bg_panel))
                .border(t.panel_border_width, c(t.border)),
            t,
            t.shadow_md_offset,
        )
            .child(
                row()
                    .gap(8.0)
                    .items_center()
                    .child(badge_pill(
                        s.i18n.t(s.locale, "app.onboarding.noGitBadge"),
                        t.warn_bg,
                        t.warning,
                        t.warn_border,
                        t,
                    ))
                    .child(text(pending_dir.clone()).font(type_::LABEL).color(c(t.text_muted))),
            )
            .child(text(s.i18n.t(s.locale, "app.onboarding.title")).font(type_::TITLE).color(c(t.text)))
            .child(text(s.i18n.t(s.locale, "app.onboarding.subtitle")).font(type_::BODY).color(c(t.text_muted)))
            .child(text(s.i18n.t(s.locale, "app.onboarding.defaultBranch")).font(type_::LABEL).color(c(t.text)))
            .child(input_box(
                text_input(&s.modal_input_2_edit, rune::TextStyle::new(13.0, 400.0))
                    .key("onboard-branch-input")
                    .single_line()
                    .placeholder("main", c(t.text_muted))
                    .on_edit(|s: &mut ForgeAppState| &mut s.modal_input_2_edit),
                false,
                t,
            ))
            .child(text(s.i18n.t(s.locale, "app.onboarding.remoteUrlOptional")).font(type_::LABEL).color(c(t.text)))
            .child(input_box(
                text_input(&s.init_remote_url_edit, rune::TextStyle::new(13.0, 400.0))
                    .key("onboard-remote-input")
                    .single_line()
                    .placeholder(s.i18n.t(s.locale, "app.onboarding.remotePlaceholder"), c(t.text_muted))
                    .on_edit(|s: &mut ForgeAppState| &mut s.init_remote_url_edit),
                false,
                t,
            ))
            .child(
                row()
                    .gap(8.0)
                    .pt(4.0)
                    .child(
                        primary_btn("onboard-init-btn", s.i18n.t(s.locale, "app.onboarding.initHereBtn"), false, t)
                            .on_press(move |s: &mut ForgeAppState| {
                                let br = if s.modal_input_2_edit.text.trim().is_empty() {
                                    "main".to_string()
                                } else {
                                    s.modal_input_2_edit.text.trim().to_string()
                                };
                                match forge_core::git::init_repository(&dir_owned, Some(&br), None, None, Some("sha1")) {
                                    Ok(_) => {
                                        let remote = s.init_remote_url_edit.text.trim().to_string();
                                        if !remote.is_empty() {
                                            let _ = forge_core::git::add_remote(&dir_owned, "origin", &remote);
                                        }
                                        s.pending_init_repo = None;
                                        s.try_open_startup_repo(&dir_owned);
                                    }
                                    Err(e) => s.set_status(e, true),
                                }
                            }),
                    )
                    .child(
                        secondary_btn("onboard-open-another", s.i18n.t(s.locale, "app.onboarding.openAnotherFolder"), t)
                            .on_press(|s: &mut ForgeAppState| s.open_open_repo_modal()),
                    )
                    .child(
                        secondary_btn("onboard-back", s.i18n.t(s.locale, "app.onboarding.back"), t)
                            .on_press(|s: &mut ForgeAppState| s.pending_init_repo = None),
                    ),
            );
        return el().w_full().grow(1.0).center().child(form);
    }

    let mut panel = with_shadow(
        col()
            .key("welcome-panel")
            .w(640.0)
            .max_h(640.0)
            .padding(24.0)
            .gap(16.0)
            .radius(t.radius_lg)
            .fill(c(t.bg_panel))
            .border(t.panel_border_width, c(t.border)),
        t,
        t.shadow_md_offset,
    )
        .child(
            row()
                .gap(14.0)
                .items_center()
                .child(
                    el().size(48.0, 48.0)
                        .center()
                        .radius(t.radius_md)
                        .fill(c(t.accent_soft))
                        .border(t.control_border_width, c(t.accent))
                        .child(icon(Icon::ForgeLogo, 28.0, t.accent)),
                )
                .child(
                    col()
                        .gap(4.0)
                        .child(text("Forge Desktop").font(type_::TITLE).color(c(t.text)))
                        .child(text(s.i18n.t(s.locale, "app.welcome.tagline")).font(type_::BODY).color(c(t.text_muted))),
                ),
        )
        .child(
            row()
                .w_full()
                .flex_wrap()
                .gap(8.0)
                .child(
                    primary_btn("welcome-open-btn", s.i18n.t(s.locale, "app.welcome.openRepo"), false, t)
                        .on_press(|s: &mut ForgeAppState| s.open_open_repo_modal()),
                )
                .child(
                    secondary_btn("welcome-clone-btn", s.i18n.t(s.locale, "app.welcome.cloneUrl"), t)
                        .on_press(|s: &mut ForgeAppState| s.open_clone_modal()),
                )
                .child(
                    secondary_btn("welcome-init-btn", s.i18n.t(s.locale, "app.welcome.newRepo"), t)
                        .on_press(|s: &mut ForgeAppState| s.open_init_modal()),
                )
                .child(
                    secondary_btn(
                        "welcome-account-btn",
                        if let Some(acc) = &s.active_account {
                            s.i18n.t_with(s.locale, "app.welcome.githubAccount", &[("login", &acc.login)])
                        } else {
                            s.i18n.t(s.locale, "app.welcome.signInGithub").to_string()
                        },
                        t,
                    )
                    .on_press(|s: &mut ForgeAppState| s.open_accounts_modal()),
                )
                .child(
                    secondary_btn("welcome-settings-btn", s.i18n.t(s.locale, "app.welcome.settings"), t)
                        .on_press(|s: &mut ForgeAppState| s.open_settings_modal(SettingsTab::Git)),
                ),
        );

    if !s.prefs.recent_repos.is_empty() {
        let mut recent_col = col().w_full().gap(6.0).max_h(280.0).scroll(ScrollSpec::default());
        for (idx, rp) in s.prefs.recent_repos.iter().take(6).enumerate() {
            let rp_open = rp.clone();
            let sum = s.repo_summaries.get(rp);
            let is_missing = sum.map(|x| !x.exists).unwrap_or(false);
            let name = s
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
            let mut card = row()
                .key(format!("welcome-recent-{idx}"))
                .w_full()
                .padding(10.0)
                .justify_between()
                .items_center()
                .radius(t.radius_sm)
                .fill(c(t.surface_elevated))
                .hover_fill(c(t.bg_hover))
                .border(1.0, c(t.border_muted));
            if !is_missing {
                card = card.cursor(Cursor::Pointer).on_press(move |s: &mut ForgeAppState| {
                    s.try_open_startup_repo(&rp_open);
                });
            }
            recent_col = recent_col.child(
                card.child(
                    row()
                        .gap(10.0)
                        .items_center()
                        .child(provider_icon(
                            if is_missing {
                                "missing"
                            } else {
                                match sum.and_then(|x| x.provider.as_ref()) {
                                    Some(HostingProvider::Github) => "github",
                                    Some(HostingProvider::Gitlab) => "gitlab",
                                    Some(HostingProvider::Bitbucket) => "bitbucket",
                                    Some(HostingProvider::AzureDevops) => "azure",
                                    None => "local",
                                }
                            },
                            t,
                        ))
                        .child(
                            col()
                                .gap(2.0)
                                .child(text(name).font(type_::BODY).color(c(t.text)))
                                .child(text(rp.clone()).font(type_::LABEL).color(c(t.text_muted))),
                        ),
                )
                .child(if is_missing {
                    badge_pill(
                        s.i18n.t(s.locale, "wsModal.open.missingBadge"),
                        t.warn_bg,
                        t.warning,
                        t.warn_border,
                        t,
                    )
                } else {
                    text(format!("{} →", s.i18n.t(s.locale, "wsModal.open.openCardHint")))
                        .font(type_::LABEL)
                        .color(c(t.text_accent))
                }),
            );
        }

        panel = panel
            .child(
                text(s.i18n.t(s.locale, "app.welcome.recentRepos"))
                    .font(type_::LABEL)
                    .color(c(t.text_muted)),
            )
            .child(recent_col);
    }

    el().w_full().grow(1.0).center().child(panel)
}

fn nav_tab(
    key: &str,
    label: &str,
    count: Option<usize>,
    target: ActiveView,
    active: ActiveView,
    t: forge_theme::ForgeTokens,
) -> El {
    let is_active = target == active;
    let mut inner = row().gap(6.0).items_center().child(
        text(label.to_string())
            .font(type_::BODY)
            .color(if is_active { c(t.text) } else { c(t.text_secondary) }),
    );
    if let Some(cnt) = count {
        inner = inner.child(round_pill(
            cnt.to_string(),
            if is_active { t.accent_soft } else { t.bg_subtle },
            if is_active { t.text_accent } else { t.text_muted },
            t,
        ));
    }

    let mut tab = el()
        .key(key.to_string())
        .h(24.0)
        .px(10.0)
        .center()
        .radius(t.radius_sm)
        .fill(if is_active { c(t.surface_elevated) } else { c(t.bg) })
        .hover_fill(if is_active { c(t.surface_elevated) } else { c(t.bg_hover) })
        .cursor(Cursor::Pointer)
        .focusable(true)
        .on_press(move |s: &mut ForgeAppState| {
            if s.active_view != target {
                s.transitions.last_view = s.active_view;
                s.transitions.view_progress = 1.0;
                s.active_view = target;
            }
        });
    if is_active {
        tab = tab.border(1.0, c(t.border));
    }
    tab.child(inner)
}

fn main() {
    rune::run(AppSpec::<ForgeAppState> {
        scenes: &[
            ("history", |s| s.active_view = ActiveView::History),
            ("blueprint", |s| s.skin = forge_theme::Skin::Blueprint),
            ("terminal", |s| s.terminal_open = true),
        ],
        ..AppSpec::new("Forge", (1280.0, 800.0), ForgeAppState::startup, view)
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use forge_theme::{Skin, ThemeMode};
    use rune::{Env, Runtime};

    fn sample_repo_state() -> ForgeAppState {
        let mut state = ForgeAppState::default();
        state.repo_status = Some(forge_core::git::RepoStatus {
            branch: "main".into(),
            has_commits: true,
            has_conflicts: false,
            in_merge: false,
            in_rebase: false,
            in_cherry_pick: false,
            in_revert: false,
            in_bisect: false,
            is_detached: false,
            files: Vec::new(),
        });
        state.remotes = vec!["origin".into()];
        state.files = vec![
            state::FileChange {
                path: "Cargo.toml".into(),
                status: "M".into(),
                staged: false,
                is_conflict: false,
            },
            state::FileChange {
                path: "README.md".into(),
                status: "M".into(),
                staged: false,
                is_conflict: false,
            },
        ];
        state
    }

    #[test]
    fn headless_unified_header_navigation_and_theme_switching() {
        let env = Env {
            system_dark: false,
            scale: 1.0,
        };
        let state = sample_repo_state();
        let mut rt = Runtime::new(state, view, (1280.0, 800.0), env);
        rt.frame(0.0);

        // 1. Unified single header (no second toolbar row), Neobrutalism Light default
        assert_eq!(rt.state.skin, Skin::Neobrutalism);
        assert_eq!(rt.state.theme_mode, ThemeMode::Light);
        assert!(rt.find("app-header").is_some());
        assert!(rt.find("app-toolbar").is_none());
        assert!(rt.find("app-sidebar").is_none());
        assert_eq!(rt.state.active_view, ActiveView::Changes);
        assert!(rt.find("diff-viewer").is_some());
        assert!(rt.find("changes-commit-panel").is_some());

        // 2. Clicking Repo Pill opens OpenRepo modal directly (Svelte parity)
        let (rx, ry) = rt.find("repo-picker-pill").expect("repo-picker-pill");
        rt.pointer_down(rx, ry);
        rt.pointer_up(rx, ry);
        rt.frame(1.0 / 60.0);
        assert_eq!(rt.state.active_modal, Some(ModalKind::OpenRepo));
        let (cx, cy) = rt.find("modal-close-btn").expect("modal-close-btn");
        rt.pointer_down(cx, cy);
        rt.pointer_up(cx, cy);
        rt.frame(1.0 / 60.0);

        // 3. Switch to History tab
        let (hx, hy) = rt.find("nav-tab-history").expect("nav-tab-history");
        rt.pointer_down(hx, hy);
        rt.pointer_up(hx, hy);
        rt.frame(1.0 / 60.0);
        assert_eq!(rt.state.active_view, ActiveView::History);
        assert!(rt.find("history-view").is_some());

        // 4. Open Tools Menu (···) and open Settings modal, then switch skin, theme mode, & language
        let (tx, ty) = rt.find("tools-menu-dd").expect("tools-menu-dd");
        rt.pointer_down(tx, ty);
        rt.pointer_up(tx, ty);
        rt.frame(1.0 / 60.0);
        assert_eq!(rt.state.open_dropdown, Some(DropdownId::ToolsMenu));

        let (msx, msy) = rt.find("menu-settings").expect("menu-settings");
        rt.pointer_down(msx, msy);
        rt.pointer_up(msx, msy);
        rt.frame(1.0 / 60.0);
        assert_eq!(rt.state.active_modal, Some(ModalKind::Settings));

        let (apx, apy) = rt.find("settings-tab-appearance").expect("settings-tab-appearance");
        rt.pointer_down(apx, apy);
        rt.pointer_up(apx, apy);
        rt.frame(1.0 / 60.0);
        assert_eq!(rt.state.settings_tab, state::SettingsTab::Appearance);

        let (skx, sky) = rt.find("settings-skin-btn").expect("settings-skin-btn");
        rt.pointer_down(skx, sky);
        rt.pointer_up(skx, sky);
        rt.frame(1.0 / 60.0);
        assert_eq!(rt.state.skin, Skin::Riso);

        let (tmx, tmy) = rt.find("settings-theme-mode-btn").expect("settings-theme-mode-btn");
        rt.pointer_down(tmx, tmy);
        rt.pointer_up(tmx, tmy);
        rt.frame(1.0 / 60.0);
        assert_eq!(rt.state.theme_mode, ThemeMode::Dark);

        let (idx, idy) = rt.find("settings-lang-id-btn").expect("settings-lang-id-btn");
        rt.pointer_down(idx, idy);
        rt.pointer_up(idx, idy);
        rt.frame(1.0 / 60.0);
        assert_eq!(rt.state.locale, forge_i18n::Locale::Id);
    }

    #[test]
    fn headless_welcome_view_when_no_repo_open() {
        let env = Env {
            system_dark: false,
            scale: 1.0,
        };
        let state = ForgeAppState::default();
        let mut rt = Runtime::new(state, view, (1280.0, 800.0), env);
        rt.frame(0.0);
        assert!(rt.find("welcome-panel").is_some());
        assert!(rt.find("diff-viewer").is_none());
    }

    #[test]
    fn headless_all_dedicated_modals_render_and_close() {
        let env = Env {
            system_dark: false,
            scale: 1.0,
        };
        for kind in state::ModalKind::ALL {
            let mut state = sample_repo_state();
            state.active_modal = Some(kind);
            let mut rt = Runtime::new(state, view, (1280.0, 800.0), env.clone());
            rt.frame(0.0);
            assert!(rt.find("modal-dialog").is_some(), "modal-dialog missing for {:?}", kind);
            let (cx, cy) = rt.find("modal-close-btn").expect("modal-close-btn");
            rt.pointer_down(cx, cy);
            rt.pointer_up(cx, cy);
            rt.frame(1.0 / 60.0);
            assert!(rt.state.active_modal.is_none(), "modal did not close for {:?}", kind);
        }
    }

    #[test]
    fn headless_floating_dropdowns_workspace_settings_and_large_diff_guard() {
        let env = Env {
            system_dark: false,
            scale: 1.0,
        };
        let mut state = sample_repo_state();
        state.diff_lines = (0..3200)
            .map(|i| state::DiffLine {
                kind: state::DiffLineKind::Added,
                old_line: None,
                new_line: Some(i + 1),
                content: format!("line {i}"),
            })
            .collect();
        state.selected_file = Some("Cargo.lock".into());

        let mut rt = Runtime::new(state, view, (1280.0, 800.0), env);
        rt.frame(0.0);

        // Large diff guard is active above 3000 lines until explicitly loaded
        assert!(rt.find("diff-large-guard").is_some());
        let (lx, ly) = rt.find("diff-load-anyway-btn").expect("diff-load-anyway-btn");
        rt.pointer_down(lx, ly);
        rt.pointer_up(lx, ly);
        rt.frame(1.0 / 60.0);
        assert!(rt.state.diff_full_loaded);
        assert!(rt.find("diff-large-guard").is_none());

        // Workspace Settings popover opens with eye toggles & radio options and stays open on toggle
        let (wx, wy) = rt.find("workspace-layout-dd").expect("workspace-layout-dd");
        rt.pointer_down(wx, wy);
        rt.pointer_up(wx, wy);
        rt.frame(1.0 / 60.0);
        assert_eq!(rt.state.open_dropdown, Some(DropdownId::WorkspaceSettings));
        assert!(rt.find("workspace-settings-popover").is_some());
        let (ex, ey) = rt.find("ws-toggle-commit").expect("ws-toggle-commit");
        rt.pointer_down(ex, ey);
        rt.pointer_up(ex, ey);
        rt.frame(1.0 / 60.0);
        assert!(!rt.state.show_commit_panel);
        assert_eq!(rt.state.open_dropdown, Some(DropdownId::WorkspaceSettings));

        // Backdrop click closes dropdown
        rt.pointer_down(10.0, 400.0);
        rt.pointer_up(10.0, 400.0);
        rt.frame(1.0 / 60.0);
        assert!(rt.state.open_dropdown.is_none());

        // Sync popover opens anchored and closes on backdrop click
        let (sx, sy) = rt.find("sync-popover-toggle").expect("sync-popover-toggle");
        rt.pointer_down(sx, sy);
        rt.pointer_up(sx, sy);
        rt.frame(1.0 / 60.0);
        assert_eq!(rt.state.open_dropdown, Some(DropdownId::SyncMenu));
        assert!(rt.find("sync-popover-menu").is_some());

        rt.pointer_down(10.0, 400.0);
        rt.pointer_up(10.0, 400.0);
        rt.frame(1.0 / 60.0);
        assert!(rt.state.open_dropdown.is_none());

        // Command palette opens and closes
        let (px, py) = rt.find("cmd-palette-btn").expect("cmd-palette-btn");
        rt.pointer_down(px, py);
        rt.pointer_up(px, py);
        rt.frame(1.0 / 60.0);
        assert!(rt.state.command_palette_open);
        assert!(rt.find("command-palette").is_some());
        let (cpx, cpy) = rt.find("close-command-palette").expect("close-command-palette");
        rt.pointer_down(cpx, cpy);
        rt.pointer_up(cpx, cpy);
        rt.frame(1.0 / 60.0);
        assert!(!rt.state.command_palette_open);
    }

    #[test]
    fn headless_i18n_keys_resolve_without_raw_fallbacks() {
        let i18n = forge_i18n::I18n::new();
        let required_keys = [
            "app.tabChanges",
            "app.tabHistory",
            "app.fetch",
            "app.pull",
            "app.push",
            "app.prIssuesBtn",
            "app.branchMeta.synced",
            "changes.headerTitle",
            "changes.stageAllBtn",
            "changes.unstageAllBtn",
            "changes.filterAll",
            "changes.filterStaged",
            "changes.filterUnstaged",
            "changes.commitMessageTitle",
            "changes.summaryFieldLabel",
            "changes.descToggle",
            "changes.coAuthorToggle",
            "changes.formatToggle",
            "diff.unified",
            "diff.split",
            "diff.wrap",
            "diff.ignoreWs",
            "diff.blameBtn",
            "diff.fileHistoryBtn",
            "diff.largeDiffWarning",
            "diff.loadAnywayBtn",
            "history.colGraph",
            "history.colCommit",
            "history.colChanges",
            "history.colAuthor",
            "history.colSha",
            "history.colDateTime",
            "history.allBranchesShort",
            "history.createTagBtn",
            "history.compareBtn",
            "branchModal.title",
            "branchSwitch.title",
            "divergentModal.title",
            "compareModal.title",
            "conflict.title",
            "bisect.title",
            "terminal.title",
            "palette.title",
        ];
        for locale in [forge_i18n::Locale::En, forge_i18n::Locale::Id] {
            for key in required_keys {
                assert!(i18n.has_key(locale, key), "Missing i18n key {key} in {:?}", locale);
            }
        }
    }

    #[test]
    fn startup_handles_non_repo_without_external_dialogs() {
        let mut state = ForgeAppState::default();
        state.try_open_startup_repo("Z:\\nonexistent_forge_repo_path");
        assert!(state.active_modal.is_none());
        assert_eq!(state.status_message, "Ready (no repository opened)");
    }

    #[test]
    fn headless_workspace_layout_radios_diff_hunks_and_all_skins() {
        let env = Env {
            system_dark: false,
            scale: 1.0,
        };
        let mut state = sample_repo_state();
        state.selected_file = Some("Cargo.toml".into());
        state.diff_lines = vec![
            state::DiffLine {
                kind: state::DiffLineKind::Header,
                old_line: None,
                new_line: None,
                content: "@@ -1,2 +1,3 @@".into(),
            },
            state::DiffLine {
                kind: state::DiffLineKind::Removed,
                old_line: Some(1),
                new_line: None,
                content: "old".into(),
            },
            state::DiffLine {
                kind: state::DiffLineKind::Added,
                old_line: None,
                new_line: Some(1),
                content: "new".into(),
            },
        ];

        let mut rt = Runtime::new(state, view, (1280.0, 800.0), env);
        rt.frame(0.0);

        // Inline hunk stage/discard buttons render directly on @@ header
        assert!(rt.find("hunk-stage-0").is_some());
        assert!(rt.find("hunk-discard-0").is_some());

        // Toggle Split diff mode
        let (sp_x, sp_y) = rt.find("diff-mode-split").expect("diff-mode-split");
        rt.pointer_down(sp_x, sp_y);
        rt.pointer_up(sp_x, sp_y);
        rt.frame(1.0 / 60.0);
        assert_eq!(rt.state.diff_mode, state::DiffMode::SideBySide);
        assert!(rt.find("sbs-h-0").is_some());

        // Workspace Settings layout & stack order radios + reset
        let (wx, wy) = rt.find("workspace-layout-dd").expect("workspace-layout-dd");
        rt.pointer_down(wx, wy);
        rt.pointer_up(wx, wy);
        rt.frame(1.0 / 60.0);
        let (lx, ly) = rt.find("ws-layout-right").expect("ws-layout-right");
        rt.pointer_down(lx, ly);
        rt.pointer_up(lx, ly);
        rt.frame(1.0 / 60.0);
        assert!(rt.state.panel_order_reversed);

        let (ox, oy) = rt.find("ws-order-commit-top").expect("ws-order-commit-top");
        rt.pointer_down(ox, oy);
        rt.pointer_up(ox, oy);
        rt.frame(1.0 / 60.0);
        assert!(rt.state.workspace_commit_above_files);

        let (rsx, rsy) = rt.find("ws-reset").expect("ws-reset");
        rt.pointer_down(rsx, rsy);
        rt.pointer_up(rsx, rsy);
        rt.frame(1.0 / 60.0);
        assert!(!rt.state.panel_order_reversed);
        assert!(!rt.state.workspace_commit_above_files);

        // Verify all 4 skins x 2 modes render without panicking
        for sk in Skin::ALL {
            for mode in [ThemeMode::Light, ThemeMode::Dark] {
                rt.state.skin = sk;
                rt.state.theme_mode = mode;
                rt.frame(1.0 / 60.0);
                assert!(rt.find("app-header").is_some());
            }
        }
    }
}
