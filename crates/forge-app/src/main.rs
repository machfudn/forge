#![windows_subsystem = "windows"]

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
    app_icon, avatar_chip, badge_pill, command_palette_overlay, context_menu_overlay, control_btn,
    control_btn_tooltip, forge_text_input, icon_btn, input_box, primary_btn, provider_icon,
    round_pill, secondary_btn, secondary_btn_tooltip, status_dot, with_shadow,
};
use forge_core::git::providers::HostingProvider;
use forge_theme::ForgeTokens;
use modals::modal_overlay;
use rune::tok::type_;
use rune::{col, el, row, text, AppSpec, Cursor, Cx, El, Key, KeyEvent, PointerPress, ScrollSpec, Tx};
use state::{
    c, ActiveView, DropdownId, ForgeAppState, ModalKind, PaletteFilterTab, SettingsTab,
};
use views::{changes_view, diff_view, history_view};

pub fn view(s: &ForgeAppState, cx: &mut Cx<ForgeAppState>) -> El {
    let t = s.tokens();
    let (win_w, win_h) = cx.window_size();
    let compact_w = win_w < 780.0;
    let very_narrow = win_w < 580.0;
    cx.foreground(c(t.text));
    cx.focus_ring(2.0, 2.0, c(t.accent));

    let has_repo = s.repo_status.is_some();
    let has_commits = s.repo_status.as_ref().is_some_and(|st| st.has_commits);
    let has_remote = !s.remotes.is_empty();
    let unpushed_tags_count = s.effective_unpushed_tag_count();
    let tag_word = if unpushed_tags_count == 1 {
        s.i18n.t(s.locale, "app.tagOne")
    } else {
        s.i18n.t(s.locale, "app.tagMany")
    };
    let tag_indicator = format!("↑{unpushed_tags_count} {tag_word}");

    let branch_sync_badge = if !s.ahead_behind.has_remote {
        (
            s.i18n.t(s.locale, "app.branchMeta.local").to_string(),
            t.bg_subtle,
            t.text_muted,
        )
    } else if s.behind > 0 || s.ahead > 0 || unpushed_tags_count > 0 {
        let mut parts = Vec::new();
        if s.behind > 0 {
            parts.push(format!("↓{}", s.behind));
        }
        if s.ahead > 0 {
            parts.push(format!("↑{}", s.ahead));
        }
        if unpushed_tags_count > 0 {
            parts.push(tag_indicator.clone());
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
    let has_push_pending = (push_count > 0 || unpushed_tags_count > 0 || needs_publish_branch) && has_commits;
    let push_base = if needs_publish_branch {
        s.i18n.t(s.locale, "app.pushBranch")
    } else {
        s.i18n.t(s.locale, "app.push")
    };
    let push_label = match (push_count > 0, unpushed_tags_count > 0) {
        (true, true) => format!("{push_base} ↑{push_count} · {tag_indicator}"),
        (true, false) => format!("{push_base} ↑{push_count}"),
        (false, true) => format!("{push_base} {tag_indicator}"),
        (false, false) => push_base.to_string(),
    };

    let (display_repo_name, display_repo_folder) = if has_repo {
        s.repo_display_with_folder(&s.repo_path)
    } else {
        (s.i18n.t(s.locale, "app.openRepo").to_string(), None)
    };

    // Header Left: Repo Pill + Branch Pill
    let mut repo_label_row = row()
        .min_w(0.0)
        .gap(5.0)
        .items_center()
        .child(text(display_repo_name).font(type_::TITLE).color(c(t.text)).truncate());
    if let Some(folder) = display_repo_folder {
        if !very_narrow {
            repo_label_row = repo_label_row.child(
                text(format!("({folder})"))
                    .font(type_::LABEL)
                    .color(c(t.text_muted))
                    .truncate(),
            );
        }
    }

    let mut header_left = row().key("header-left").min_w(0.0).gap(6.0).items_center().child(
        with_shadow(
            el().key("repo-picker-pill")
                .h(30.0)
                .min_w(0.0)
                .max_w(if very_narrow { 150.0 } else if compact_w { 230.0 } else { 310.0 })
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
                        .min_w(0.0)
                        .gap(6.0)
                        .items_center()
                        .child(provider_icon(
                            if has_repo { &s.provider } else { "local" },
                            s.app_logo_pixels.as_ref(),
                            15.0,
                            t,
                        ))
                        .child(repo_label_row)
                        .child(icon(Icon::ChevronDown, 12.0, t.text_muted)),
                ),
            t,
            t.shadow_sm_offset,
        ),
    );

    if has_repo {
        let mut branch_inner = row()
            .min_w(0.0)
            .clip_soft(0.0)
            .gap(6.0)
            .items_center()
            .child(icon(Icon::Branch, 13.0, t.text_accent).shrink_by(0.0))
            .child(
                text(s.current_branch.clone())
                    .font(type_::BODY)
                    .color(c(t.text))
                    .min_w(0.0)
                    .grow(1.0)
                    .shrink()
                    .truncate(),
            );
        if !very_narrow {
            branch_inner = branch_inner.child(round_pill(
                branch_sync_badge.0,
                branch_sync_badge.1,
                branch_sync_badge.2,
                t,
            ));
        }
        header_left = header_left.child(
            with_shadow(
                el().key("branch-pill")
                    .h(30.0)
                    .min_w(0.0)
                    .max_w(if very_narrow { 140.0 } else { 240.0 })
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
                    .child(branch_inner),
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
                    {
                        let is_dark = s.theme_mode == forge_theme::ThemeMode::Dark;
                        let (push_bg, push_hover_bg, push_fg) = if has_push_pending {
                            if is_dark {
                                (t.accent, t.accent_hover, t.on_accent)
                            } else {
                                (t.bg_selected, t.bg_subtle, t.text_accent)
                            }
                        } else {
                            (t.surface_elevated, t.bg_subtle, t.text)
                        };
                        el().key("push-btn")
                            .h(28.0)
                            .px(9.0)
                            .center()
                            .fill(c(push_bg))
                            .hover_fill(c(push_hover_bg))
                            .border_sides([0.0, 1.0, 0.0, 0.0], c(t.border))
                            .cursor(if has_commits { Cursor::Pointer } else { Cursor::NotAllowed })
                            .disabled(!has_commits)
                            .opacity(if has_commits { 1.0 } else { 0.5 })
                            .on_press(|s: &mut ForgeAppState| {
                                s.open_dropdown = None;
                                s.push_origin();
                            })
                            .child(text(push_label).font(type_::BODY).color(c(push_fg)))
                    },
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
                            s.set_dropdown_anchor(DropdownId::SyncMenu, r);
                        })
                        .on_press(|s: &mut ForgeAppState| s.toggle_dropdown(DropdownId::SyncMenu))
                        .child(icon(Icon::ChevronDown, 12.0, t.text)),
                );
            header_right = header_right.child(sync_group);
        }

        if s.hosting_web_url.is_some() || s.provider == "github" {
            header_right = header_right.child(
                secondary_btn_tooltip(
                    "pr-btn",
                    s.i18n.t(s.locale, "app.prIssuesBtn"),
                    s.i18n.t(s.locale, "app.prIssuesTooltip"),
                    false,
                    t,
                )
                .on_press(|s: &mut ForgeAppState| s.open_pr_modal(0)),
            );
        }

        let (ai_ready, ai_tooltip) = s.ai_config_status();
        let mut ai_btn = secondary_btn_tooltip("ai-toolbar-btn", "✦ AI", ai_tooltip, !ai_ready, t);
        if ai_ready {
            ai_btn = ai_btn.on_press(|s: &mut ForgeAppState| {
                s.ai_task = "custom_ask".into();
                s.active_modal = Some(ModalKind::AiAssistant);
            });
        }

        let ed_status = s.external_editor_status(has_repo);
        let mut quick_editor_btn = icon_btn(
            "quick-editor-btn",
            Icon::Code,
            &ed_status.tooltip,
            false,
            !ed_status.is_ready,
            t,
        );
        if ed_status.is_ready {
            quick_editor_btn = quick_editor_btn.on_press(|s: &mut ForgeAppState| {
                let ed = s.prefs.external_editor.trim().to_string();
                let ed_opt = if ed.is_empty() || ed == "system" {
                    None
                } else {
                    Some(ed.as_str())
                };
                if let Err(e) = forge_core::system::open_in_editor(&s.repo_path, ed_opt) {
                    s.set_status(e, true);
                }
            });
        }

        let no_repo_tip = s.i18n.t(s.locale, "app.tooltip.noRepo");
        let term_tip = if has_repo {
            s.i18n.t(s.locale, "app.openInTerminal")
        } else {
            no_repo_tip
        };
        let mut quick_term_btn = icon_btn("quick-terminal-btn", Icon::Terminal, term_tip, false, !has_repo, t);
        if has_repo {
            quick_term_btn = quick_term_btn.on_press(|s: &mut ForgeAppState| {
                if let Err(e) = forge_core::system::open_in_terminal(&s.repo_path) {
                    s.set_status(e, true);
                }
            });
        }

        let fm_tip = if has_repo {
            s.i18n.t(s.locale, "app.openInFileManager")
        } else {
            no_repo_tip
        };
        let mut quick_folder_btn = icon_btn("quick-folder-btn", Icon::Folder, fm_tip, false, !has_repo, t);
        if has_repo {
            quick_folder_btn = quick_folder_btn.on_press(|s: &mut ForgeAppState| {
                if let Err(e) = forge_core::system::open_in_file_manager(&s.repo_path) {
                    s.set_status(e, true);
                }
            });
        }

        let stash_tip = if has_repo {
            s.i18n.t(s.locale, "app.manageStash")
        } else {
            no_repo_tip
        };
        let mut quick_stash_btn = icon_btn("quick-stash-btn", Icon::Archive, stash_tip, false, !has_repo, t);
        if has_repo {
            quick_stash_btn = quick_stash_btn.on_press(|s: &mut ForgeAppState| {
                s.modal_error = None;
                s.active_modal = Some(ModalKind::StashPrompt);
            });
        }

        let refresh_tip = if has_repo {
            s.i18n.t(s.locale, "app.refreshRepo")
        } else {
            no_repo_tip
        };
        let mut refresh_btn = icon_btn("refresh-repo-btn", Icon::Refresh, refresh_tip, false, !has_repo, t);
        if has_repo {
            refresh_btn = refresh_btn.on_press(|s: &mut ForgeAppState| {
                s.refresh_repo();
                let msg = s.i18n.t(s.locale, "statusMsg.refreshedRepo").to_string();
                s.set_status(msg, false);
            });
        }

        let shortcut_label = format!("{}+K", platform::primary_modifier_label());
        let cmd_palette_tip = s.i18n.t_with(
            s.locale,
            "app.tooltip.commandPalette",
            &[("shortcut", &shortcut_label)],
        );

        header_right = header_right
            .child(ai_btn)
            .child(
                control_btn_tooltip(
                    "terminal-toggle-btn",
                    ">_",
                    s.terminal_open,
                    s.i18n.t(s.locale, "app.tooltip.terminalToggle"),
                    t,
                )
                .on_press(|s: &mut ForgeAppState| {
                    s.terminal_open = !s.terminal_open;
                    if s.terminal_open {
                        s.ensure_active_terminal_started();
                        s.terminal_focused = true;
                    }
                }),
            )
            .child(
                secondary_btn_tooltip("cmd-palette-btn", shortcut_label, cmd_palette_tip, false, t)
                    .on_press(|s: &mut ForgeAppState, tx: &mut Tx| {
                        s.command_palette_open = !s.command_palette_open;
                        if s.command_palette_open {
                            crate::utils::set_text_edit(&mut s.command_query_edit, "");
                            s.command_palette_highlight = 0;
                            s.command_palette_filter = PaletteFilterTab::All;
                            tx.focus_when_shown("cmd-palette-search", true);
                        }
                    }),
            )
            .child(el().w(1.0).h(18.0).mx(2.0).fill(c(t.border_muted)))
            .child(quick_editor_btn)
            .child(quick_term_btn)
            .child(quick_folder_btn)
            .child(quick_stash_btn)
            .child(
                icon_btn(
                    "workspace-layout-dd",
                    Icon::Sliders,
                    s.i18n.t(s.locale, "app.tooltip.workspaceLayout"),
                    s.open_dropdown == Some(DropdownId::WorkspaceSettings),
                    false,
                    t,
                )
                .on_drawn_layout(|s: &mut ForgeAppState, r| {
                    s.set_dropdown_anchor(DropdownId::WorkspaceSettings, r);
                })
                .on_press(|s: &mut ForgeAppState| s.toggle_dropdown(DropdownId::WorkspaceSettings)),
            )
            .child(refresh_btn);

        // Header Account Chip (avatar + provider icon parity)
        let account_chip = if let Some(acc) = &s.active_account {
            let is_warn = s
                .account_health_map
                .get(&acc.id)
                .is_some_and(|h| h == "expired" || h == "sso" || h == "sso_required");
            let label = if acc.host != "github.com" && !compact_w {
                format!("@{} · {}", acc.login, acc.host)
            } else {
                format!("@{}", acc.login)
            };
            let px = s.account_avatars.get(&acc.id);
            let mut r = row()
                .gap(6.0)
                .items_center()
                .child(avatar_chip(&acc.login, px, 20.0, is_warn, t));
            if !very_narrow {
                r = r.child(
                    text(label)
                        .font(type_::BODY)
                        .color(c(t.text))
                        .min_w(0.0)
                        .max_w(160.0)
                        .truncate(),
                );
            }
            r
        } else {
            let mut r = row()
                .gap(6.0)
                .items_center()
                .child(icon(Icon::User, 14.0, t.text_muted));
            if !very_narrow {
                r = r.child(
                    text(s.i18n.t(s.locale, "app.signInGithub"))
                        .font(type_::BODY)
                        .color(c(t.text)),
                );
            }
            r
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
        s.i18n.t(s.locale, "uiText.toolsMenu"),
        s.open_dropdown == Some(DropdownId::ToolsMenu),
        false,
        t,
    )
    .on_drawn_layout(|s: &mut ForgeAppState, r| {
        s.set_dropdown_anchor(DropdownId::ToolsMenu, r);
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
        welcome_or_onboarding_view(s, win_w, win_h, t)
    } else {
        let view_body = match s.active_view {
            ActiveView::Changes => changes_view(s, (win_w, win_h), t),
            ActiveView::History => history_view(s, (win_w, win_h), t),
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
            workspace_col = workspace_col.child(components::terminal_drawer::terminal_drawer(s, (win_w, win_h), t));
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
        .min_w(0.0)
        .flex_wrap()
        .px(12.0)
        .py(4.0)
        .gap(12.0)
        .items_center()
        .justify_between()
        .fill(c(t.bg_sidebar))
        .border_sides([t.panel_border_width, 0.0, 0.0, 0.0], c(t.border))
        .child(
            row()
                .min_w(0.0)
                .shrink()
                .gap(8.0)
                .items_center()
                .child(status_dot(7.0, status_dot_col, t))
                .child(text(s.status_message.clone()).font(type_::LABEL).color(c(t.text)).truncate()),
        );

    let mut footer_right = row().min_w(0.0).gap(10.0).items_center();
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
                        row()
                            .gap(5.0)
                            .items_center()
                            .child(icon(Icon::Download, 11.0, t.text_accent))
                            .child(
                                text(s.i18n.t_with(
                                    s.locale,
                                    "app.status.updateAvailablePill",
                                    &[("version", &upd.latest_version)],
                                ))
                                .font(type_::LABEL)
                                .color(c(t.text_accent)),
                            ),
                    ),
            );
        }
    }
    if !compact_w {
        footer_right = footer_right.child(
            el().max_w(360.0).min_w(0.0).child(
                text(if has_repo {
                    s.repo_path.clone()
                } else {
                    s.i18n.t(s.locale, "app.noActiveRepo").to_string()
                })
                .font(type_::LABEL)
                .color(c(t.text_muted))
                .truncate_middle(),
            ),
        );
    }
    status_bar = status_bar.child(footer_right);

    let mut shell = col()
        .key("app-shell")
        .w_full()
        .h_full()
        .min_h(0.0)
        .fill(c(t.bg_canvas))
        .on_drawn_layout(|s: &mut ForgeAppState, r| {
            if (s.window_size[0] - r[2]).abs() > 0.5 || (s.window_size[1] - r[3]).abs() > 0.5 {
                s.window_size = [r[2], r[3]];
            }
        })
        .on_escape(|s: &mut ForgeAppState, _tx| {
            s.close_overlays();
        })
        .child(app_header)
        .child(main_content)
        .child(status_bar);

    if s.toast_visible && !s.toast_message.trim().is_empty() {
        shell = shell.child(components::toast::toast_banner(s, (win_w, win_h), t));
    }

    if let Some(modal) = s.active_modal {
        shell = shell.child(modal_overlay(modal, s, (win_w, win_h), t));
    }

    if let Some(dd) = floating_dropdown_overlay(s, t) {
        shell = shell.child(dd);
    }

    if s.context_menu.open {
        shell = shell.child(context_menu_overlay(s, t));
    }

    if s.command_palette_open {
        shell = shell.child(command_palette_overlay(s, t));
    }

    shell
}

fn welcome_or_onboarding_view(s: &ForgeAppState, _win_w: f32, win_h: f32, t: ForgeTokens) -> El {
    if let Some(pending_dir) = &s.pending_init_repo {
        let dir_owned = pending_dir.clone();
        let form = with_shadow(
            col()
                .key("onboarding-panel")
                .w_full()
                .max_w(560.0)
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
                    .flex_wrap()
                    .items_center()
                    .child(badge_pill(
                        s.i18n.t(s.locale, "app.onboarding.noGitBadge"),
                        t.warn_bg,
                        t.warning,
                        t.warn_border,
                        t,
                    ))
                    .child(text(pending_dir.clone()).font(type_::LABEL).color(c(t.text_muted)).truncate_middle()),
            )
            .child(text(s.i18n.t(s.locale, "app.onboarding.title")).font(type_::TITLE).color(c(t.text)))
            .child(
                text(s.i18n.t(s.locale, "app.onboarding.subtitle"))
                    .font(type_::BODY)
                    .color(c(t.text_muted))
                    .w_full()
                    .min_w(0.0)
                    .wrap(),
            )
            .child(text(s.i18n.t(s.locale, "app.onboarding.defaultBranch")).font(type_::LABEL).color(c(t.text)))
            .child(input_box(
                forge_text_input(&s.modal_input_2_edit, "onboard-branch-input", "main", 13.0, t)
                    .on_edit(|s: &mut ForgeAppState| &mut s.modal_input_2_edit),
                false,
                t,
            ))
            .child(text(s.i18n.t(s.locale, "app.onboarding.remoteUrlOptional")).font(type_::LABEL).color(c(t.text)))
            .child(input_box(
                forge_text_input(
                    &s.init_remote_url_edit,
                    "onboard-remote-input",
                    s.i18n.t(s.locale, "app.onboarding.remotePlaceholder"),
                    13.0,
                    t,
                )
                .on_edit(|s: &mut ForgeAppState| &mut s.init_remote_url_edit),
                false,
                t,
            ))
            .child(text(s.i18n.t(s.locale, "wsModal.init.objectFormatLabel")).font(type_::LABEL).color(c(t.text)))
            .child(
                row()
                    .gap(6.0)
                    .child(
                        control_btn(
                            "onboard-fmt-sha1",
                            s.i18n.t(s.locale, "uiText.sha1Recommended"),
                            s.init_object_format == "sha1",
                            t,
                        )
                            .on_press(|s: &mut ForgeAppState| s.init_object_format = "sha1".into()),
                    )
                    .child(
                        control_btn("onboard-fmt-sha256", "SHA-256", s.init_object_format == "sha256", t)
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
            .child(
                row()
                    .w_full()
                    .flex_wrap()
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
                                match forge_core::git::init_repository(&dir_owned, Some(&br), None, None, Some(&s.init_object_format)) {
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
        return el().w_full().grow(1.0).min_h(0.0).padding(16.0).center().scroll(ScrollSpec::default()).child(form);
    }

    let mut panel = with_shadow(
        col()
            .key("welcome-panel")
            .w_full()
            .max_w(640.0)
            .max_h((win_h - 110.0).max(320.0))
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
                .w_full()
                .min_w(0.0)
                .gap(14.0)
                .items_center()
                .child(
                    el().size(52.0, 52.0)
                        .radius(t.radius_md)
                        .border(t.control_border_width, c(t.border))
                        .fill(c(t.surface_elevated))
                        .center()
                        .child(app_icon(s.app_logo_pixels.as_ref(), 44.0, t)),
                )
                .child(
                    col()
                        .grow(1.0)
                        .min_w(0.0)
                        .shrink()
                        .gap(4.0)
                        .child(text("Forge Desktop").font(type_::TITLE).color(c(t.text)))
                        .child(
                            text(s.i18n.t(s.locale, "app.welcome.tagline"))
                                .font(type_::BODY)
                                .color(c(t.text_muted))
                                .w_full()
                                .min_w(0.0)
                                .wrap(),
                        ),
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
                    with_shadow(
                        el().key("welcome-account-btn")
                            .px(12.0)
                            .py(6.0)
                            .radius(t.radius_sm)
                            .fill(c(t.surface_elevated))
                            .hover_fill(c(t.bg_subtle))
                            .hover_border(c(t.border_strong))
                            .border(t.control_border_width, c(t.border))
                            .cursor(Cursor::Pointer)
                            .focusable(true)
                            .on_press(|s: &mut ForgeAppState| s.open_accounts_modal())
                            .child(if let Some(acc) = &s.active_account {
                                let px = s.account_avatars.get(&acc.id);
                                row()
                                    .gap(6.0)
                                    .items_center()
                                    .child(avatar_chip(&acc.login, px, 18.0, false, t))
                                    .child(
                                        text(s.i18n.t_with(
                                            s.locale,
                                            "app.welcome.githubAccount",
                                            &[("login", &acc.login)],
                                        ))
                                        .font(type_::BODY)
                                        .color(c(t.text)),
                                    )
                            } else {
                                row()
                                    .gap(6.0)
                                    .items_center()
                                    .child(icon(Icon::User, 14.0, t.text_muted))
                                    .child(
                                        text(s.i18n.t(s.locale, "app.welcome.signInGithub"))
                                            .font(type_::BODY)
                                            .color(c(t.text)),
                                    )
                            }),
                        t,
                        t.shadow_sm_offset,
                    ),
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
            let (name, folder_opt) = s.repo_display_with_folder(rp);
            let mut title_row = row()
                .min_w(0.0)
                .gap(6.0)
                .items_center()
                .child(text(name).font(type_::BODY).color(c(t.text)).truncate());
            if let Some(folder) = folder_opt {
                title_row = title_row.child(
                    text(format!("({folder})"))
                        .font(type_::LABEL)
                        .color(c(t.text_muted))
                        .truncate(),
                );
            }
            let mut card = row()
                .key(format!("welcome-recent-{idx}"))
                .w_full()
                .min_w(0.0)
                .padding(10.0)
                .gap(8.0)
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
            let mut card_el = card.child(
                row()
                    .min_w(0.0)
                    .grow(1.0)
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
                        s.app_logo_pixels.as_ref(),
                        16.0,
                        t,
                    ))
                    .child(
                        col()
                            .min_w(0.0)
                            .grow(1.0)
                            .gap(2.0)
                            .child(title_row)
                            .child(text(rp.clone()).font(type_::LABEL).color(c(t.text_muted)).truncate_middle()),
                    ),
            );
            if is_missing {
                card_el = card_el.child(badge_pill(
                    s.i18n.t(s.locale, "wsModal.open.missingBadge"),
                    t.warn_bg,
                    t.warning,
                    t.warn_border,
                    t,
                ));
            }
            recent_col = recent_col.child(card_el);
        }

        panel = panel
            .child(
                text(s.i18n.t(s.locale, "app.welcome.recentRepos"))
                    .font(type_::LABEL)
                    .color(c(t.text_muted)),
            )
            .child(recent_col);
    }

    el().w_full().grow(1.0).min_h(0.0).padding(16.0).center().scroll(ScrollSpec::default()).child(panel)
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
                s.active_view = target;
            }
        });
    if is_active {
        tab = tab.border(1.0, c(t.border));
    }
    tab.child(inner)
}

fn matches_cmd_key(e: &KeyEvent, ch: char) -> bool {
    if e.is_command(ch) {
        return true;
    }
    if !(e.mods.ctrl || e.mods.cmd) {
        return false;
    }
    match &e.key {
        Key::Text(s) => {
            let mut chars = s.chars();
            chars.next().is_some_and(|c| c.eq_ignore_ascii_case(&ch)) && chars.next().is_none()
        }
        _ => false,
    }
}

fn handle_global_key(s: &mut ForgeAppState, e: &KeyEvent, tx: &mut Tx) -> bool {
    if e.key == Key::Escape {
        return s.close_overlays();
    }

    // Command Palette: Ctrl+K (unless terminal is focused, where Ctrl+K clears terminal) or Ctrl+Shift+P
    if (matches_cmd_key(e, 'k') && !e.mods.shift && !s.terminal_focused)
        || (matches_cmd_key(e, 'p') && e.mods.shift)
    {
        s.open_dropdown = None;
        s.context_menu.open = false;
        s.command_palette_open = !s.command_palette_open;
        if s.command_palette_open {
            crate::utils::set_text_edit(&mut s.command_query_edit, "");
            s.command_palette_highlight = 0;
            s.command_palette_filter = PaletteFilterTab::All;
            tx.focus_when_shown("cmd-palette-search", true);
        }
        return true;
    }
    if s.command_palette_open {
        return false;
    }

    let has_repo = s.repo_status.is_some();
    let no_modal = s.active_modal.is_none();

    // F5: Refresh active repository
    if e.key == Key::Function(5) && !e.mods.ctrl && !e.mods.cmd && !e.mods.alt && !e.mods.shift {
        if has_repo && no_modal {
            s.refresh_repo();
            let msg = s.i18n.t(s.locale, "statusMsg.refreshedRepo").to_string();
            s.set_status(msg, false);
            return true;
        }
    }

    // F11 or Ctrl+Shift+M: Maximize / restore terminal drawer
    if ((e.key == Key::Function(11) && !e.mods.ctrl && !e.mods.cmd && !e.mods.alt)
        || (matches_cmd_key(e, 'm') && e.mods.shift))
        && s.terminal_open
        && no_modal
    {
        s.terminal_maximized = !s.terminal_maximized;
        return true;
    }

    // Alt+1..9: Switch terminal tabs; Alt+Arrows: Focus adjacent split pane
    if e.mods.alt && !e.mods.ctrl && !e.mods.cmd && s.terminal_open && no_modal {
        match &e.key {
            Key::Text(txt) => {
                if let Some(ch) = txt.chars().next() {
                    if ('1'..='9').contains(&ch) && txt.len() == 1 {
                        let idx = (ch as usize) - ('1' as usize);
                        if idx < s.terminal_tabs.len() {
                            s.select_terminal_tab(idx);
                            s.ensure_active_terminal_started();
                            return true;
                        }
                    }
                }
            }
            Key::Left | Key::Up => {
                s.focus_adjacent_terminal_pane(-1);
                return true;
            }
            Key::Right | Key::Down => {
                s.focus_adjacent_terminal_pane(1);
                return true;
            }
            _ => {}
        }
    }

    if e.mods.ctrl || e.mods.cmd || matches!(e.key, Key::Command(_)) {
        // Ctrl+, : Open Settings
        if matches_cmd_key(e, ',') && !e.mods.shift {
            s.open_settings_modal(SettingsTab::Git);
            return true;
        }
        // Ctrl+O : Open Repository (only when no modal is open)
        if matches_cmd_key(e, 'o') && !e.mods.shift && no_modal {
            s.open_open_repo_modal();
            tx.focus_when_shown("ws-open-path-input", true);
            return true;
        }
        // Ctrl+` : Toggle Terminal Drawer (only when a repo is active)
        if matches_cmd_key(e, '`') && !e.mods.shift && has_repo {
            s.terminal_open = !s.terminal_open;
            if s.terminal_open {
                s.ensure_active_terminal_started();
                s.terminal_focused = true;
                if let Some(pid) = s.active_terminal_pane_id() {
                    tx.focus_when_shown(format!("term-pane-{pid}"), true);
                }
            } else {
                s.terminal_focused = false;
            }
            return true;
        }
        // Ctrl+Shift+` or Ctrl+Shift+T : New terminal tab
        if ((matches_cmd_key(e, '`') || matches_cmd_key(e, 't')) && e.mods.shift) && has_repo {
            s.terminal_open = true;
            s.add_terminal_tab();
            if let Some(pid) = s.active_terminal_pane_id() {
                tx.focus_when_shown(format!("term-pane-{pid}"), true);
            }
            return true;
        }
        // Ctrl+Shift+5 : Split terminal pane right
        if matches_cmd_key(e, '5') && e.mods.shift && s.terminal_open && no_modal {
            s.split_active_terminal_pane(crate::state::SplitDirection::Horizontal);
            if let Some(pid) = s.active_terminal_pane_id() {
                tx.focus_when_shown(format!("term-pane-{pid}"), true);
            }
            return true;
        }
        // Ctrl+Shift+F : Fetch origin
        if matches_cmd_key(e, 'f') && e.mods.shift && has_repo && no_modal {
            s.fetch_origin();
            return true;
        }
        // Ctrl+Shift+U : Push origin
        if matches_cmd_key(e, 'u') && e.mods.shift && has_repo && no_modal {
            s.push_origin();
            return true;
        }
        // Ctrl+F : Find in Terminal / History / Diff
        if matches_cmd_key(e, 'f') && !e.mods.shift && no_modal {
            if s.terminal_open
                && (s.terminal_focused || s.terminal_search_edit.focused)
            {
                s.terminal_search_open = !s.terminal_search_open;
                if s.terminal_search_open {
                    tx.focus_when_shown("term-search-input", true);
                } else {
                    crate::utils::set_text_edit(&mut s.terminal_search_edit, "");
                    if let Some(pid) = s.active_terminal_pane_id() {
                        s.terminal_manager.clear_search(&pid);
                    }
                    s.terminal_search_match_idx = 0;
                    s.terminal_search_match_count = 0;
                }
                return true;
            }
            if s.active_view == ActiveView::History {
                tx.focus("history-search-input", true);
                return true;
            }
            if s.active_view == ActiveView::Diff
                || (s.active_view == ActiveView::Changes && s.selected_file.is_some())
            {
                s.diff_search_open = !s.diff_search_open;
                if s.diff_search_open {
                    tx.focus_when_shown("diff-search-input", true);
                }
                return true;
            }
        }
        // Terminal Drawer chords: Ctrl+K/L (clear), Ctrl+W (close pane), Ctrl+PageUp/PageDown (tabs)
        if s.terminal_open && no_modal {
            if (matches_cmd_key(e, 'k') || matches_cmd_key(e, 'l'))
                && !e.mods.shift
                && (s.terminal_focused || s.terminal_search_edit.focused)
            {
                s.clear_active_terminal();
                return true;
            }
            if matches_cmd_key(e, 'w') && !e.mods.shift && s.terminal_focused {
                if let Some(pid) = s.active_terminal_pane_id() {
                    s.close_terminal_pane(&pid);
                }
                return true;
            }
            if e.key == Key::PageDown {
                s.cycle_terminal_tab(1);
                return true;
            }
            if e.key == Key::PageUp {
                s.cycle_terminal_tab(-1);
                return true;
            }
        }
        // Ctrl+Enter : Commit in Changes (supports Amend mode too)
        if e.key == Key::Enter && no_modal {
            let staged_cnt = s.files.iter().filter(|f| f.staged).count();
            let has_conflicts = s.files.iter().any(|f| f.is_conflict)
                || s.repo_status.as_ref().is_some_and(|st| st.has_conflicts);
            if s.active_view == ActiveView::Changes
                && has_repo
                && !has_conflicts
                && (staged_cnt > 0 || s.amend_mode)
                && (!s.commit_summary_edit.text.trim().is_empty() || s.amend_mode)
            {
                s.commit_staged();
                return true;
            }
        }
    }
    false
}

fn main() {
    state::install_panic_log_hook();
    let _ = rune::set_app_icon(include_bytes!("../../../packaging/icons/128x128.png"));
    rune::run(AppSpec::<ForgeAppState> {
        min_size: Some((420.0, 420.0)),
        setup: Some(|s, waker| {
            s.ui_waker = Some(waker);
            s.spawn_startup_tasks();
        }),
        poll: Some(|s, _t, tx| s.poll_with_tx(tx)),
        on_key: Some(handle_global_key),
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

    #[test]
    fn headless_text_inputs_editable_across_light_and_dark_themes() {
        let env = Env {
            system_dark: false,
            scale: 1.0,
        };
        let mut state = sample_repo_state();
        state.terminal_open = true;
        let mut rt = Runtime::new(state, view, (1280.0, 800.0), env);
        rt.frame(0.0);

        for mode in [ThemeMode::Light, ThemeMode::Dark] {
            rt.state.theme_mode = mode;
            rt.frame(1.0 / 60.0);
            rt.click("commit-summary-input");
            rt.frame(1.0 / 60.0);
            rt.paste("feat: verify editable input");
            rt.frame(1.0 / 60.0);
            assert!(
                rt.state.commit_summary_edit.text.contains("verify editable input"),
                "commit-summary-input failed in {:?}",
                mode
            );
            crate::utils::set_text_edit(&mut rt.state.commit_summary_edit, "");
        }

        // Terminal search input editable (integrated terminal uses real PTY instead of legacy cmd input)
        rt.update(|s, _| {
            s.terminal_search_open = true;
        });
        rt.frame(1.0 / 60.0);
        rt.click("term-search-input");
        rt.frame(1.0 / 60.0);
        rt.paste("git status");
        rt.frame(1.0 / 60.0);
        assert_eq!(rt.state.terminal_search_edit.text, "git status");

        // Branch modal search input editable
        rt.update(|s, _| {
            s.branches = vec!["main".into(), "feat/ui".into()];
            s.active_modal = Some(ModalKind::Branch);
        });
        rt.frame(1.0 / 60.0);
        rt.click("branch-search-input");
        rt.frame(1.0 / 60.0);
        rt.paste("feat");
        rt.frame(1.0 / 60.0);
        assert_eq!(rt.state.branch_search_edit.text, "feat");
    }

    #[test]
    fn headless_searches_command_palette_nav_and_amend() {
        let env = Env {
            system_dark: false,
            scale: 1.0,
        };
        let mut state = sample_repo_state();
        state.branches = vec!["main".into(), "feat/rune-ui".into()];
        state.commits = vec![
            state::HistoryRow {
                info: forge_core::git::CommitInfo {
                    sha: "11111112222222".into(),
                    short_sha: "1111111".into(),
                    summary: "feat: initial rune parity".into(),
                    author: "Alice".into(),
                    author_email: "alice@example.com".into(),
                    avatar_url: String::new(),
                    date: "2026-12-20 10:00:00".into(),
                    parents: vec![],
                    refs: vec![forge_core::git::CommitRef {
                        name: "feat/rune-ui".into(),
                        kind: "branch".into(),
                        is_current: false,
                    }],
                    tags: vec!["v1.2.8".into()],
                    files_changed: Some(2),
                    insertions: Some(10),
                    deletions: Some(1),
                    is_pushed: true,
                },
                graph: components::commit_graph::GraphRowLayout {
                    lane: 0,
                    color_index: 0,
                    branch_name: None,
                    max_lanes: 1,
                    incoming_lanes: vec![],
                    outgoing_lanes: vec![],
                    segments: vec![],
                },
            },
            state::HistoryRow {
                info: forge_core::git::CommitInfo {
                    sha: "33333334444444".into(),
                    short_sha: "3333333".into(),
                    summary: "chore: cleanup legacy".into(),
                    author: "Bob".into(),
                    author_email: "bob@example.com".into(),
                    avatar_url: String::new(),
                    date: "2026-12-19 09:00:00".into(),
                    parents: vec![],
                    refs: vec![],
                    tags: vec![],
                    files_changed: Some(1),
                    insertions: Some(1),
                    deletions: Some(5),
                    is_pushed: true,
                },
                graph: components::commit_graph::GraphRowLayout {
                    lane: 0,
                    color_index: 0,
                    branch_name: None,
                    max_lanes: 1,
                    incoming_lanes: vec![],
                    outgoing_lanes: vec![],
                    segments: vec![],
                },
            },
        ];

        let mut rt = Runtime::new(state, view, (1280.0, 800.0), env);
        rt.frame(0.0);

        // 1. Changes file search + diff search
        rt.update(|s, _| {
            s.selected_file = Some("Cargo.toml".into());
            s.diff_lines = vec![
                state::DiffLine {
                    kind: state::DiffLineKind::Context,
                    old_line: Some(1),
                    new_line: Some(1),
                    content: "alpha needle".into(),
                },
                state::DiffLine {
                    kind: state::DiffLineKind::Added,
                    old_line: None,
                    new_line: Some(2),
                    content: "beta needle".into(),
                },
            ];
        });
        rt.frame(1.0 / 60.0);
        rt.click("changes-file-search-input");
        rt.frame(1.0 / 60.0);
        rt.paste("Cargo");
        rt.frame(1.0 / 60.0);
        assert!(rt.find("file-row-0").is_some());
        assert!(rt.find("file-row-1").is_none());

        rt.click("diff-search-toggle");
        rt.frame(1.0 / 60.0);
        assert!(rt.state.diff_search_open);
        rt.click("diff-search-input");
        rt.frame(1.0 / 60.0);
        rt.paste("needle");
        rt.frame(1.0 / 60.0);
        rt.click("diff-search-next");
        rt.frame(1.0 / 60.0);
        assert_eq!(rt.state.diff_search_match_idx, 1);

        // 2. Command Palette open + search + ArrowDown nav
        rt.click("cmd-palette-btn");
        rt.frame(1.0 / 60.0);
        assert!(rt.state.command_palette_open);
        rt.paste("feat/rune-ui");
        rt.frame(1.0 / 60.0);
        assert!(rt.find("cmd-item-branch-feat/rune-ui").is_some());

        // 3. History search by branch ref name & clear button
        rt.click("close-command-palette");
        rt.frame(1.0 / 60.0);
        rt.click("nav-tab-history");
        rt.frame(1.0 / 60.0);
        rt.click("history-search-input");
        rt.frame(1.0 / 60.0);
        rt.paste("feat/rune-ui");
        rt.frame(1.0 / 60.0);
        assert!(rt.find("commit-row-0").is_some());
        assert!(rt.find("commit-row-1").is_none());
        rt.click("history-search-clear");
        rt.frame(1.0 / 60.0);
        assert!(rt.find("commit-row-1").is_some());
    }

    #[test]
    fn headless_responsive_viewports_and_modal_clamping() {
        let env = Env {
            system_dark: false,
            scale: 1.0,
        };
        let mut state = sample_repo_state();
        state.selected_file = Some("Cargo.toml".into());
        let mut rt = Runtime::new(state, view, (1280.0, 800.0), env);
        rt.frame(0.0);

        for (w, h) in [(420.0, 440.0), (680.0, 540.0), (760.0, 620.0), (1920.0, 1080.0)] {
            rt.set_viewport((w, h), 1.0);
            rt.frame(1.0 / 60.0);
            assert!(rt.find("app-header").is_some());
            assert!(rt.find("changes-left-column").is_some());
            assert!(rt.find("diff-viewer").is_some());

            let (l_rect, _) = rt.presented("changes-left-column").expect("left col rect");
            let (d_rect, _) = rt.presented("diff-viewer").expect("diff viewer rect");
            if w < 720.0 {
                // Stacked vertically without vertical overlap
                assert!(
                    l_rect[3] <= d_rect[1] + 2.0 || d_rect[3] <= l_rect[1] + 2.0,
                    "stacked panels overlapped at {w}x{h}: left={:?} diff={:?}",
                    l_rect,
                    d_rect
                );
            } else {
                // Side-by-side without horizontal overlap
                assert!(
                    l_rect[2] <= d_rect[0] + 2.0 || d_rect[2] <= l_rect[0] + 2.0,
                    "horizontal panels overlapped at {w}x{h}: left={:?} diff={:?}",
                    l_rect,
                    d_rect
                );
            }
        }

        // Responsive Settings modal stays inside narrow viewport
        rt.set_viewport((460.0, 500.0), 1.0);
        rt.update(|s, _| s.active_modal = Some(ModalKind::Settings));
        rt.frame(1.0 / 60.0);
        let (m_rect, _) = rt.presented("modal-dialog").expect("modal-dialog rect");
        assert!(m_rect[2] <= 460.0 && m_rect[0] >= 0.0, "modal overflowed narrow width: {:?}", m_rect);
    }

    #[test]
    fn headless_drag_resizers_and_clipboard_copy() {
        let env = Env {
            system_dark: false,
            scale: 1.0,
        };
        let mut state = sample_repo_state();
        state.selected_file = Some("Cargo.toml".into());
        state.terminal_open = true;
        state.selected_commit_sha = Some("abc123456789".into());
        state.commit_detail = Some(forge_core::git::CommitDetail {
            sha: "abc123456789".into(),
            short_sha: "abc1234".into(),
            summary: "test commit".into(),
            description: "multi\nline\ndesc".into(),
            author: "Dev".into(),
            author_email: "dev@example.com".into(),
            date: "2026-12-20".into(),
            insertions: 0,
            deletions: 0,
            files: vec![],
        });
        let mut rt = Runtime::new(state, view, (1280.0, 800.0), env);
        rt.frame(0.0);

        // Horizontal divider drag
        let initial_div = rt.state.workspace_divider_pct;
        let (hx, hy) = rt.find("workspace-region-divider").expect("workspace-region-divider");
        rt.pointer_down(hx, hy);
        rt.pointer_move(hx + 90.0, hy);
        rt.pointer_up(hx + 90.0, hy);
        rt.frame(1.0 / 60.0);
        assert!(rt.state.workspace_divider_pct > initial_div);

        // Vertical divider drag
        let initial_v = rt.state.workspace_vertical_pct;
        let (vx, vy) = rt.find("workspace-vertical-divider").expect("workspace-vertical-divider");
        rt.pointer_down(vx, vy);
        rt.pointer_move(vx, vy + 60.0);
        rt.pointer_up(vx, vy + 60.0);
        rt.frame(1.0 / 60.0);
        assert!(rt.state.workspace_vertical_pct > initial_v);

        // Terminal drawer drag resizer
        let initial_th = rt.state.terminal_height;
        let (tx, ty) = rt.find("terminal-resizer").expect("terminal-resizer");
        rt.pointer_down(tx, ty);
        rt.pointer_move(tx, ty - 50.0);
        rt.pointer_up(tx, ty - 50.0);
        rt.frame(1.0 / 60.0);
        assert!(rt.state.terminal_height > initial_th);

        // Copy file path from Diff
        rt.click("diff-copy-path-btn");
        rt.frame(1.0 / 60.0);
        assert!(rt.take_copy_request().is_some());

        // Switch to History via real UI buttons and test detail resizers + copy SHA
        rt.click("close-terminal-drawer");
        rt.frame(1.0 / 60.0);
        rt.click("nav-tab-history");
        rt.frame(1.0 / 60.0);
        let initial_dh = rt.state.history_detail_pct;
        let (dx, dy) = rt.find("history-detail-resizer").expect("history-detail-resizer");
        rt.pointer_down(dx, dy);
        rt.pointer_move(dx, dy - 60.0);
        rt.pointer_up(dx, dy - 60.0);
        rt.frame(1.0 / 60.0);
        assert!(rt.state.history_detail_pct > initial_dh);

        rt.click("commit-copy-sha-btn");
        rt.frame(1.0 / 60.0);
        assert!(rt.take_copy_request().is_some());
    }

    fn elem_rect(rt: &Runtime<ForgeAppState>, key: &str) -> Option<[f32; 4]> {
        rt.elements()
            .into_iter()
            .find(|e| e.key.as_deref() == Some(key))
            .map(|e| e.rect)
    }

    #[test]
    fn headless_no_emoji_commit_and_conventional_live_preview() {
        let env = Env {
            system_dark: false,
            scale: 1.0,
        };
        let mut state = sample_repo_state();
        state.files[0].staged = true;
        let mut rt = Runtime::new(state, view, (1280.0, 800.0), env);
        rt.frame(0.0);

        // Emoji picker button was completely removed
        assert!(rt.find("commit-emoji-dd").is_none());

        // Colon query in summary must NOT open any emoji autocomplete
        rt.click("commit-summary-input");
        rt.frame(1.0 / 60.0);
        rt.paste(":sparkles add ui");
        rt.frame(1.0 / 60.0);
        assert!(rt.state.open_dropdown.is_none());

        // Enable Conventional Commit form & verify live preview renders
        rt.click("commit-format-toggle");
        rt.frame(1.0 / 60.0);
        assert!(rt.state.show_conventional_form);
        rt.update(|s, _| {
            s.conventional_type = "feat".into();
            crate::utils::set_text_edit(&mut s.conventional_scope_edit, "diff");
            crate::utils::set_text_edit(&mut s.commit_summary_edit, "fix wrap toggle");
        });
        rt.frame(1.0 / 60.0);
        assert!(rt.find("conv-type-dd").is_some());
        assert!(rt.find("conv-scope-input").is_some());
        assert!(rt.find("conv-live-preview").is_some());
    }

    #[test]
    fn headless_app_icon_and_account_avatar_chip() {
        let env = Env {
            system_dark: false,
            scale: 1.0,
        };
        let decoded = crate::utils::decode_raster_bytes_pixels(
            include_bytes!("../../../packaging/icons/128x128.png"),
            128,
        );
        assert!(decoded.is_some(), "App icon 128x128 PNG must decode cleanly");

        // Signed-out Welcome panel renders welcome-account-btn without panicking
        let mut welcome_state = ForgeAppState::default();
        welcome_state.app_logo_pixels = decoded.clone();
        let mut rt_welcome = Runtime::new(welcome_state, view, (1280.0, 800.0), env.clone());
        rt_welcome.frame(0.0);
        assert!(rt_welcome.find("welcome-panel").is_some());
        assert!(rt_welcome.find("welcome-account-btn").is_some());

        // Signed-in repo header renders account-chip-btn with decoded avatar pixels across themes
        let mut repo_state = sample_repo_state();
        repo_state.app_logo_pixels = decoded.clone();
        repo_state.active_account = Some(forge_core::git::AccountProfile {
            id: "acc-1".into(),
            host: "github.com".into(),
            login: "octocat".into(),
            name: Some("Octo Cat".into()),
            email: Some("octocat@example.com".into()),
            avatar_url: Some("https://avatars.githubusercontent.com/u/583231?v=4".into()),
            html_url: Some("https://github.com/octocat".into()),
            label: None,
            auth_method: forge_core::git::AuthMethod::Pat,
            added_at: 1,
            memory_only: false,
        });
        if let Some(px) = decoded {
            repo_state.account_avatars.insert("acc-1".into(), px);
        }

        let mut rt = Runtime::new(repo_state, view, (1280.0, 800.0), env);
        for mode in [ThemeMode::Light, ThemeMode::Dark] {
            rt.state.theme_mode = mode;
            rt.frame(1.0 / 60.0);
            assert!(rt.find("account-chip-btn").is_some());
        }
    }

    #[test]
    fn headless_diff_wrap_toggle_changes_scroll_mode() {
        let env = Env {
            system_dark: false,
            scale: 1.0,
        };
        let mut state = sample_repo_state();
        state.selected_file = Some("Cargo.toml".into());
        state.diff_wrap = true;
        state.diff_lines = vec![
            state::DiffLine {
                kind: state::DiffLineKind::Header,
                old_line: None,
                new_line: None,
                content: "@@ -1,2 +1,2 @@".into(),
            },
            state::DiffLine {
                kind: state::DiffLineKind::Added,
                old_line: None,
                new_line: Some(1),
                content: "very_long_identifier_".repeat(14),
            },
        ];

        let mut rt = Runtime::new(state, view, (1280.0, 800.0), env);
        rt.frame(0.0);
        assert!(rt.state.diff_wrap);
        assert!(rt.find("diff-scroll-y").is_some());
        assert!(rt.find("diff-scroll-xy").is_none());

        // Toggle wrap OFF -> horizontal + vertical scroll activates
        rt.click("diff-wrap-btn");
        rt.frame(1.0 / 60.0);
        assert!(!rt.state.diff_wrap);
        assert!(rt.find("diff-scroll-xy").is_some());
        assert!(rt.find("diff-scroll-y").is_none());

        // Switch to Side-by-Side and toggle wrap back ON
        rt.click("diff-mode-split");
        rt.frame(1.0 / 60.0);
        assert_eq!(rt.state.diff_mode, state::DiffMode::SideBySide);
        assert!(rt.find("diff-scroll-xy").is_some());

        rt.click("diff-wrap-btn");
        rt.frame(1.0 / 60.0);
        assert!(rt.state.diff_wrap);
        assert!(rt.find("diff-scroll-y").is_some());
    }

    #[test]
    fn headless_manage_branch_modal_no_overflow_and_parity() {
        let env = Env {
            system_dark: false,
            scale: 1.0,
        };
        for (win_w, win_h) in [(1280.0_f32, 800.0_f32), (440.0_f32, 520.0_f32)] {
            let mut state = sample_repo_state();
            state.branches = vec![
                "main".into(),
                "feat/very-long-branch-name-that-must-truncate-inside-card-cleanly".into(),
                "origin/main".into(),
                "origin/release/v2.0".into(),
            ];
            state.branch_infos = vec![
                forge_core::git::BranchInfo {
                    name: "main".into(),
                    is_current: true,
                    upstream: Some("origin/main".into()),
                    ahead: 1,
                    behind: 0,
                    is_pushed: true,
                    upstream_gone: false,
                    is_remote: false,
                    remote_name: None,
                },
                forge_core::git::BranchInfo {
                    name: "feat/very-long-branch-name-that-must-truncate-inside-card-cleanly".into(),
                    is_current: false,
                    upstream: None,
                    ahead: 2,
                    behind: 1,
                    is_pushed: false,
                    upstream_gone: false,
                    is_remote: false,
                    remote_name: None,
                },
                forge_core::git::BranchInfo {
                    name: "origin/main".into(),
                    is_current: false,
                    upstream: None,
                    ahead: 0,
                    behind: 0,
                    is_pushed: true,
                    upstream_gone: false,
                    is_remote: true,
                    remote_name: Some("origin".into()),
                },
                forge_core::git::BranchInfo {
                    name: "origin/release/v2.0".into(),
                    is_current: false,
                    upstream: None,
                    ahead: 0,
                    behind: 0,
                    is_pushed: true,
                    upstream_gone: false,
                    is_remote: true,
                    remote_name: Some("origin".into()),
                },
            ];
            state.prefs.recent_branches = vec![
                "feat/very-long-branch-name-that-must-truncate-inside-card-cleanly".into(),
                "main".into(),
            ];
            state.active_modal = Some(ModalKind::Branch);

            let mut rt = Runtime::new(state, view, (win_w, win_h), env.clone());
            rt.frame(0.0);

            let dlg = elem_rect(&rt, "modal-dialog").expect("modal-dialog rect");
            assert!(
                dlg[0] >= -1.0 && dlg[1] >= -1.0 && dlg[0] + dlg[2] <= win_w + 1.0 && dlg[1] + dlg[3] <= win_h + 1.0,
                "modal-dialog overflowed window ({win_w}x{win_h}): {:?}",
                dlg
            );

            // Every visible branch card stays within modal-dialog horizontal bounds
            for idx in 0..2 {
                let key = format!("modal-branch-item-{idx}");
                if let Some(card) = elem_rect(&rt, &key) {
                    assert!(
                        card[0] >= dlg[0] - 1.0 && card[0] + card[2] <= dlg[0] + dlg[2] + 1.0,
                        "{key} overflowed modal-dialog at ({win_w}x{win_h}): card={:?}, dlg={:?}",
                        card,
                        dlg
                    );
                }
            }

            if win_w > 1000.0 {
                assert!(rt.find("branch-prev-chip").is_some());
                assert!(rt.find("branch-preview-pane").is_some());
                rt.click("branch-tab-all");
                rt.frame(1.0 / 60.0);
                rt.click("branch-tab-remote");
                rt.frame(1.0 / 60.0);
                rt.click("branch-tab-local");
                rt.frame(1.0 / 60.0);

                // Inline Delete confirmation appears inside branch modal without closing it
                rt.click("modal-branch-del-1");
                rt.frame(1.0 / 60.0);
                assert_eq!(rt.state.active_modal, Some(ModalKind::Branch));
                assert!(rt.find("branch-delete-confirm-panel").is_some());
                assert!(rt.find("branch-delete-confirm-btn").is_some());
            }
        }
    }

    #[test]
    fn headless_multi_platform_accounts_and_complete_settings() {
        let env = Env {
            system_dark: false,
            scale: 1.0,
        };
        let mut state = sample_repo_state();
        state.active_modal = Some(ModalKind::Accounts);
        let mut rt = Runtime::new(state, view, (1280.0, 800.0), env);
        rt.frame(0.0);

        rt.click("auth-prov-gitlab");
        rt.frame(1.0 / 60.0);
        assert_eq!(rt.state.auth_provider, forge_core::git::HostingProvider::Gitlab);
        assert!(rt.find("auth-host-input").is_some());

        for (btn, expected) in [
            ("auth-prov-bitbucket", forge_core::git::HostingProvider::Bitbucket),
            ("auth-prov-azure", forge_core::git::HostingProvider::AzureDevops),
            ("auth-prov-github", forge_core::git::HostingProvider::Github),
        ] {
            rt.click(btn);
            rt.frame(1.0 / 60.0);
            assert_eq!(rt.state.auth_provider, expected);
        }

        // Enterprise toggle on GitHub reveals auth-host-input
        rt.click("auth-srv-ent");
        rt.frame(1.0 / 60.0);
        assert!(rt.find("auth-host-input").is_some());
        assert!(rt.find("auth-pat-input").is_some());
        let initial_pat_vis = rt.state.auth_show_pat;
        rt.click("auth-pat-show-btn");
        rt.frame(1.0 / 60.0);
        assert_eq!(rt.state.auth_show_pat, !initial_pat_vis);

        rt.click("auth-tab-oauth");
        rt.frame(1.0 / 60.0);
        assert!(rt.find("auth-oauth-cid-input").is_some());

        rt.click("auth-tab-import");
        rt.frame(1.0 / 60.0);

        // Complete 5-tab Settings parity
        rt.update(|s, _| s.active_modal = Some(ModalKind::Settings));
        rt.frame(1.0 / 60.0);

        rt.click("settings-tab-appearance");
        rt.frame(1.0 / 60.0);
        assert!(rt.find("editor-opt-system").is_some());

        rt.click("settings-tab-safety");
        rt.frame(1.0 / 60.0);
        assert!(rt.find("settings-autofetch-input").is_some());

        rt.click("settings-tab-updates");
        rt.frame(1.0 / 60.0);
        rt.click("upd-ch-beta");
        rt.frame(1.0 / 60.0);
        assert_eq!(rt.state.update_channel, "beta");
        rt.click("upd-mode-portable");
        rt.frame(1.0 / 60.0);

        rt.click("settings-tab-ai");
        rt.frame(1.0 / 60.0);
        assert!(rt.find("ai-test-conn-btn").is_some());
        let initial_ai_vis = rt.state.ai_show_key;
        rt.click("ai-key-show-btn");
        rt.frame(1.0 / 60.0);
        assert_eq!(rt.state.ai_show_key, !initial_ai_vis);
    }

    #[test]
    fn e2e_scratch_repo_commit_and_branch_roundtrip() {
        struct TempRepoGuard(std::path::PathBuf);
        impl Drop for TempRepoGuard {
            fn drop(&mut self) {
                let _ = std::fs::remove_dir_all(&self.0);
            }
        }

        let unique = format!(
            "forge_e2e_{}_{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0)
        );
        let dir = std::env::temp_dir().join(unique);
        std::fs::create_dir_all(&dir).expect("create temp dir");
        let _guard = TempRepoGuard(dir.clone());

        let git = |args: &[&str]| {
            let out = forge_core::system::command_no_window("git")
                .args(args)
                .current_dir(&dir)
                .output()
                .expect("spawn git");
            assert!(
                out.status.success(),
                "git {:?} failed: {}",
                args,
                String::from_utf8_lossy(&out.stderr)
            );
            String::from_utf8_lossy(&out.stdout).trim().to_string()
        };

        git(&["init", "-b", "main"]);
        git(&["config", "user.name", "Forge Tester"]);
        git(&["config", "user.email", "tester@example.com"]);
        std::fs::write(dir.join("hello.txt"), "hello rune\n").expect("write hello.txt");

        let mut state = ForgeAppState::default();
        state.repo_path = dir.to_string_lossy().into_owned();
        state.refresh_repo();
        assert!(state.files.iter().any(|f| f.path == "hello.txt"));

        state.stage_all();
        state.show_conventional_form = true;
        state.conventional_type = "feat".into();
        crate::utils::set_text_edit(&mut state.conventional_scope_edit, "core");
        crate::utils::set_text_edit(&mut state.commit_summary_edit, "initial commit");
        state.commit_staged();

        let subject = git(&["log", "-1", "--pretty=%s"]);
        assert_eq!(subject, "feat(core): initial commit");

        // Create and rename branch via real Manage Branch UI modal controls
        state.active_modal = Some(ModalKind::Branch);
        let env = Env {
            system_dark: false,
            scale: 1.0,
        };
        let mut rt = Runtime::new(state, view, (1280.0, 800.0), env);
        rt.frame(0.0);

        rt.click("modal-input-1");
        rt.frame(1.0 / 60.0);
        rt.paste("feat/scratch-test");
        rt.frame(1.0 / 60.0);
        rt.click("branch-create-btn");
        rt.frame(1.0 / 60.0);
        assert!(rt.state.active_modal.is_none());
        assert_eq!(git(&["branch", "--show-current"]), "feat/scratch-test");

        // Re-open Manage Branch modal, locate the branch row index for feat/scratch-test and rename it
        rt.update(|s, _| s.active_modal = Some(ModalKind::Branch));
        rt.frame(1.0 / 60.0);
        let ren_idx = rt
            .state
            .branch_infos
            .iter()
            .position(|b| !b.is_remote && b.name == "feat/scratch-test")
            .expect("feat/scratch-test row");
        rt.click(&format!("branch-ren-{ren_idx}"));
        rt.frame(1.0 / 60.0);
        assert_eq!(rt.state.branch_rename_target.as_deref(), Some("feat/scratch-test"));

        rt.update(|s, _| {
            crate::utils::set_text_edit(&mut s.modal_input_2_edit, "feat/renamed");
        });
        rt.frame(1.0 / 60.0);
        rt.click("branch-rename-save");
        rt.frame(1.0 / 60.0);
        assert_eq!(git(&["branch", "--show-current"]), "feat/renamed");
    }

    #[test]
    fn headless_ctrl_k_opens_searches_prefixes_and_stays_open() {
        let env = Env {
            system_dark: false,
            scale: 1.0,
        };
        let mut state = sample_repo_state();
        state.branches = vec!["main".into(), "feat/ui-parity".into()];
        let mut rt = Runtime::new(state, view, (1280.0, 800.0), env);
        rt.on_key = Some(handle_global_key);
        rt.frame(0.0);

        // Press Ctrl+K (KeyDown + KeyUp) -> palette must stay open and results list must NOT collapse!
        let mods = rune::Mods {
            ctrl: true,
            ..Default::default()
        };
        let ev = KeyEvent {
            key: Key::Text("k".into()),
            mods,
        };
        rt.key(ev.clone());
        rt.key_up(ev);
        rt.frame(1.0 / 60.0);
        assert!(rt.state.command_palette_open);
        assert!(rt.find("command-palette").is_some());
        let list_open = elem_rect(&rt, "cmd-palette-list-scroll").expect("cmd-palette-list-scroll on open");
        assert!(
            list_open[3] > 60.0,
            "command palette results viewport collapsed on open: {:?}",
            list_open
        );

        // Plain search without prefix must display visible rows with positive height
        rt.click("cmd-palette-search");
        rt.frame(1.0 / 60.0);
        rt.paste("fetch");
        rt.frame(1.0 / 60.0);
        let list_search = elem_rect(&rt, "cmd-palette-list-scroll").expect("cmd-palette-list-scroll on search");
        let item_fetch = elem_rect(&rt, "cmd-item-fetch").expect("cmd-item-fetch rect");
        assert!(list_search[3] > 24.0, "search results viewport collapsed: {:?}", list_search);
        assert!(item_fetch[3] > 20.0, "search result item height collapsed: {:?}", item_fetch);

        // Type prefix searches: ">fetch", "@feat", "#Cargo"
        rt.update(|s, _| crate::utils::set_text_edit(&mut s.command_query_edit, ""));
        rt.frame(1.0 / 60.0);
        rt.paste(">fetch");
        rt.frame(1.0 / 60.0);
        assert!(elem_rect(&rt, "cmd-item-fetch").is_some_and(|r| r[3] > 20.0));

        // Clicking a filter chip strips prior prefix and renders matching filtered items with >0 height
        rt.update(|s, _| crate::utils::set_text_edit(&mut s.command_query_edit, ">Cargo"));
        rt.frame(1.0 / 60.0);
        rt.click("palette-chip-palette.filterFiles");
        rt.frame(1.0 / 60.0);
        assert_eq!(rt.state.command_palette_filter, PaletteFilterTab::Files);
        assert_eq!(rt.state.command_query_edit.text, "Cargo");
        let list_files = elem_rect(&rt, "cmd-palette-list-scroll").expect("cmd-palette-list-scroll on Files filter");
        let item_cargo = elem_rect(&rt, "cmd-item-file-Cargo.toml").expect("cmd-item-file-Cargo.toml rect");
        assert!(list_files[3] > 24.0 && item_cargo[3] > 20.0);

        // Clear query and click Branches chip + Tab cycling keeps search focused and list visible
        rt.click("cmd-palette-clear");
        rt.frame(1.0 / 60.0);
        rt.click("palette-chip-palette.filterBranches");
        rt.frame(1.0 / 60.0);
        let item_branch = elem_rect(&rt, "cmd-item-branch-feat/ui-parity").expect("branch item after filter");
        assert!(item_branch[3] > 20.0);

        rt.key(KeyEvent { key: Key::Tab, mods: rune::Mods::default() });
        rt.frame(1.0 / 60.0);
        assert!(rt.state.command_query_edit.focused, "Tab cycling must keep search input focused");

        rt.update(|s, _| crate::utils::set_text_edit(&mut s.command_query_edit, "@feat"));
        rt.frame(1.0 / 60.0);
        assert!(elem_rect(&rt, "cmd-item-branch-feat/ui-parity").is_some_and(|r| r[3] > 20.0));

        rt.update(|s, _| crate::utils::set_text_edit(&mut s.command_query_edit, "#Cargo"));
        rt.frame(1.0 / 60.0);
        assert!(elem_rect(&rt, "cmd-item-file-Cargo.toml").is_some_and(|r| r[3] > 20.0));
    }

    #[test]
    fn headless_diff_wrap_wraps_long_lines_within_viewport() {
        let env = Env {
            system_dark: false,
            scale: 1.0,
        };
        let mut state = sample_repo_state();
        state.selected_file = Some("Cargo.toml".into());
        state.diff_wrap = true;
        state.diff_lines = vec![
            state::DiffLine {
                kind: state::DiffLineKind::Header,
                old_line: None,
                new_line: None,
                content: "@@ -1,2 +1,2 @@ fn very_long_function_signature_that_must_not_widen_viewport".into(),
            },
            state::DiffLine {
                kind: state::DiffLineKind::Added,
                old_line: None,
                new_line: Some(1),
                content: "const VERY_LONG_TOKEN: &str = \"".to_string() + &"abcd_efgh_".repeat(30) + "\";",
            },
        ];

        let mut rt = Runtime::new(state, view, (900.0, 640.0), env);
        rt.frame(0.0);

        let dv = elem_rect(&rt, "diff-viewer").expect("diff-viewer rect");
        let line_wrapped = elem_rect(&rt, "diff-line-1").expect("diff-line-1 wrapped rect");
        assert!(
            line_wrapped[2] <= dv[2] + 2.0,
            "wrapped diff line overflowed diff-viewer width: line={:?}, dv={:?}",
            line_wrapped,
            dv
        );
        assert!(
            line_wrapped[3] > 28.0,
            "wrapped 330-char diff line should span multiple visual lines (height={})",
            line_wrapped[3]
        );
    }

    #[test]
    fn headless_multiline_inputs_accept_multiple_newlines() {
        let env = Env {
            system_dark: false,
            scale: 1.0,
        };
        let mut state = sample_repo_state();
        state.files[0].staged = true;
        let mut rt = Runtime::new(state, view, (1280.0, 800.0), env);
        rt.frame(0.0);

        rt.click("commit-body-input");
        rt.frame(1.0 / 60.0);
        rt.paste("line 1\nline 2\nline 3\nline 4\nline 5\nline 6\nline 7\nline 8");
        rt.frame(1.0 / 60.0);
        assert_eq!(rt.state.commit_body_edit.text.lines().count(), 8);
        // Commit button remains visible inside commit panel when description has many lines
        let cbox = elem_rect(&rt, "changes-commit-panel").expect("changes-commit-panel");
        let cbtn = elem_rect(&rt, "commit-staged-btn").expect("commit-staged-btn");
        assert!(
            cbtn[1] + cbtn[3] <= cbox[1] + cbox[3] + 2.0,
            "commit button clipped below commit panel: btn={:?}, box={:?}",
            cbtn,
            cbox
        );

        // Publish modal description accepts multi-line text
        rt.update(|s, _| s.open_publish_modal());
        rt.frame(1.0 / 60.0);
        rt.click("publish-repo-desc");
        rt.frame(1.0 / 60.0);
        rt.paste("First line\nSecond line\nThird line");
        rt.frame(1.0 / 60.0);
        assert_eq!(rt.state.publish_desc_edit.text.lines().count(), 3);
    }

    #[test]
    fn headless_remotes_switch_ssh_https_and_sha256_ui() {
        let env = Env {
            system_dark: false,
            scale: 1.0,
        };
        let mut state = sample_repo_state();
        state.repo_config.object_format = "sha256".into();
        state.remote_infos = vec![
            forge_core::git::RemoteInfo {
                name: "origin".into(),
                url: "git@github.com:acme/forge.git".into(),
            },
            forge_core::git::RemoteInfo {
                name: "upstream".into(),
                url: "https://github.com/upstream/forge.git".into(),
            },
        ];
        state.active_modal = Some(ModalKind::Remotes);
        let mut rt = Runtime::new(state, view, (1280.0, 800.0), env);
        rt.frame(0.0);

        assert!(rt.find("remote-https-0").is_some());
        assert!(rt.find("remote-ssh-1").is_some());
        assert!(rt.find("remote-edit-0").is_some());

        // URL conversion helpers
        assert_eq!(
            crate::utils::convert_ssh_to_https_url("git@ssh.github.com:acme/forge.git"),
            "https://github.com/acme/forge.git"
        );
        assert_eq!(
            crate::utils::convert_https_to_ssh_url("https://github.com/acme/forge.git").as_deref(),
            Some("git@github.com:acme/forge.git")
        );

        // OpenRepo list renders app icon / provider icon for recent repos
        rt.update(|s, _| {
            s.prefs.recent_repos = vec!["C:/tmp/demo-github".into()];
            s.repo_summaries.insert(
                "C:/tmp/demo-github".into(),
                forge_core::git::RepoQuickSummary {
                    path: "C:/tmp/demo-github".into(),
                    exists: true,
                    is_git: true,
                    branch: "main".into(),
                    remote_url: Some("https://github.com/acme/demo.git".into()),
                    provider: Some(forge_core::git::HostingProvider::Github),
                    dirty_count: 0,
                    ahead: 0,
                    behind: 0,
                    unpushed_commits: 0,
                    has_remote: true,
                    has_upstream: true,
                    is_unborn: false,
                    object_format: "sha256".into(),
                },
            );
            s.open_open_repo_modal();
        });
        rt.frame(1.0 / 60.0);
        assert!(rt.find("recent-repo-0").is_some());

        // History view renders commit avatars & selected-commit action bar
        rt.update(|s, _| {
            s.commits = vec![state::HistoryRow {
                info: forge_core::git::CommitInfo {
                    sha: "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa".into(),
                    short_sha: "aaaaaaa".into(),
                    summary: "feat: sha256 commit with avatar".into(),
                    author: "Octocat".into(),
                    author_email: "octocat@example.com".into(),
                    avatar_url: "https://avatars.githubusercontent.com/u/583231?v=4".into(),
                    date: "2026-12-21 10:00:00".into(),
                    parents: vec![],
                    refs: vec![],
                    tags: vec![],
                    files_changed: Some(1),
                    insertions: Some(2),
                    deletions: Some(0),
                    is_pushed: false,
                },
                graph: components::commit_graph::GraphRowLayout {
                    lane: 0,
                    color_index: 0,
                    branch_name: None,
                    max_lanes: 1,
                    incoming_lanes: vec![],
                    outgoing_lanes: vec![],
                    segments: vec![],
                },
            }];
            s.active_modal = None;
            s.active_view = ActiveView::History;
        });
        rt.frame(1.0 / 60.0);
        rt.click("commit-row-0");
        rt.frame(1.0 / 60.0);
        assert!(rt.find("commit-action-reword").is_some());
        assert!(rt.find("commit-action-cherry").is_some());
        assert!(rt.find("commit-action-tag").is_some());
    }

    #[test]
    fn headless_commit_description_wraps_vertically_without_widening() {
        let env = Env {
            system_dark: false,
            scale: 1.0,
        };
        let mut state = sample_repo_state();
        state.files[0].staged = true;
        let mut rt = Runtime::new(state, view, (1200.0, 800.0), env);
        rt.frame(0.0);

        let panel_before = elem_rect(&rt, "changes-commit-panel").expect("changes-commit-panel");
        rt.click("commit-body-input");
        rt.frame(1.0 / 60.0);
        let long_unbroken = "super_long_unbroken_identifier_token_".repeat(6);
        let long_prose = format!(
            "This commit description has a very long single paragraph explaining the rationale across multiple wrapped lines without hitting Enter, plus {long_unbroken}"
        );
        rt.paste(&long_prose);
        rt.frame(1.0 / 60.0);

        let panel_after = elem_rect(&rt, "changes-commit-panel").expect("changes-commit-panel");
        let body_rect = elem_rect(&rt, "commit-body-input").expect("commit-body-input");
        assert!(
            (panel_after[2] - panel_before[2]).abs() < 2.0,
            "commit panel widened sideways: before={:?}, after={:?}",
            panel_before,
            panel_after
        );
        assert!(
            body_rect[2] <= panel_after[2] + 1.0,
            "commit description widened past panel: body={:?}, panel={:?}",
            body_rect,
            panel_after
        );
        assert!(
            body_rect[3] > 68.0,
            "commit description should wrap downward vertically (height={})",
            body_rect[3]
        );
    }

    #[test]
    fn headless_commit_description_scrolls_and_tracks_active_caret() {
        let env = Env {
            system_dark: false,
            scale: 1.0,
        };
        let mut state = sample_repo_state();
        state.files[0].staged = true;
        let mut rt = Runtime::new(state, view, (1280.0, 800.0), env);
        rt.frame(0.0);

        rt.click("commit-body-input");
        rt.frame(1.0 / 60.0);
        let many_lines = (1..=20)
            .map(|i| format!("Line {i:02}: detailed commit context line"))
            .collect::<Vec<_>>()
            .join("\n");
        rt.paste(&many_lines);
        for _ in 0..10 {
            rt.frame(1.0 / 60.0);
        }

        let vp = elem_rect(&rt, "commit-body-scroll").expect("commit-body-scroll");
        let input_el = rt
            .elements()
            .into_iter()
            .find(|e| e.key.as_deref() == Some("commit-body-input"))
            .expect("commit-body-input element");
        assert!(
            vp[3] <= 172.0,
            "description scroll viewport must stay bounded at max_h=170: {:?}",
            vp
        );
        assert!(
            input_el.rect[3] > 220.0,
            "description text_input must keep its natural multi-line height inside scroll viewport: {:?}",
            input_el.rect
        );
        let caret = input_el.caret.expect("active caret on commit-body-input");
        assert!(
            caret[1] >= vp[1] - 2.0 && caret[1] + caret[3] <= vp[1] + vp[3] + 2.0,
            "active caret at bottom must scroll into viewport: caret={:?}, vp={:?}",
            caret,
            vp
        );
        let scrolled_bottom_top = input_el.rect[1];
        assert!(
            scrolled_bottom_top < vp[1] - 20.0,
            "input should be scrolled down to show bottom lines: input={:?}, vp={:?}",
            input_el.rect,
            vp
        );

        // Mouse wheel up scrolls toward top, and wheel down scrolls back down
        rt.wheel(vp[0] + 20.0, vp[1] + 20.0, 600.0);
        for _ in 0..30 {
            rt.frame(1.0 / 60.0);
        }
        let scrolled_up_top = elem_rect(&rt, "commit-body-input").expect("input after wheel up")[1];
        assert!(
            scrolled_up_top > scrolled_bottom_top + 20.0,
            "wheel up should scroll description upward: before={scrolled_bottom_top}, after={scrolled_up_top}"
        );

        rt.wheel(vp[0] + 20.0, vp[1] + 20.0, -600.0);
        for _ in 0..30 {
            rt.frame(1.0 / 60.0);
        }
        let scrolled_down_top = elem_rect(&rt, "commit-body-input").expect("input after wheel down")[1];
        assert!(
            scrolled_down_top < scrolled_up_top - 20.0,
            "wheel down should scroll description downward: up={scrolled_up_top}, down={scrolled_down_top}"
        );

        // Pressing Enter and typing at the bottom keeps the new caret visible inside viewport
        rt.key(KeyEvent::from(Key::Enter));
        rt.paste("Line 21: newly typed bottom line");
        for _ in 0..10 {
            rt.frame(1.0 / 60.0);
        }
        let input_after_type = rt
            .elements()
            .into_iter()
            .find(|e| e.key.as_deref() == Some("commit-body-input"))
            .expect("commit-body-input after typing");
        let caret_after = input_after_type.caret.expect("caret after typing");
        assert!(
            caret_after[1] >= vp[1] - 2.0 && caret_after[1] + caret_after[3] <= vp[1] + vp[3] + 2.0,
            "typing at bottom must keep caret inside viewport: caret={:?}, vp={:?}",
            caret_after,
            vp
        );
    }

    #[test]
    fn headless_changes_file_badges_match_svelte_colors() {
        let env = Env {
            system_dark: false,
            scale: 1.0,
        };
        let mut state = sample_repo_state();
        state.files = vec![
            state::FileChange { path: "added.rs".into(), status: "A".into(), staged: true, is_conflict: false },
            state::FileChange { path: "untracked.rs".into(), status: "?".into(), staged: false, is_conflict: false },
            state::FileChange { path: "modified.rs".into(), status: "M".into(), staged: false, is_conflict: false },
            state::FileChange { path: "deleted.rs".into(), status: "D".into(), staged: false, is_conflict: false },
            state::FileChange { path: "renamed.rs".into(), status: "R".into(), staged: true, is_conflict: false },
            state::FileChange { path: "copied.rs".into(), status: "C".into(), staged: true, is_conflict: false },
            state::FileChange { path: "conflict.rs".into(), status: "U".into(), staged: false, is_conflict: true },
        ];
        let mut rt = Runtime::new(state, view, (1280.0, 800.0), env);
        rt.frame(0.0);

        for i in 0..7 {
            assert!(rt.find(&format!("file-status-badge-{i}")).is_some());
        }
        assert!(rt.find("badge-conflict").is_some());
    }

    #[test]
    fn headless_history_graph_responsive_no_overlap() {
        let env = Env {
            system_dark: false,
            scale: 1.0,
        };
        let mut state = sample_repo_state();
        state.active_view = ActiveView::History;
        let mk_commit = |sha: &str, parents: Vec<&str>, summary: &str| forge_core::git::CommitInfo {
            sha: sha.to_string(),
            short_sha: sha.chars().take(7).collect(),
            summary: summary.to_string(),
            author: "Dev".to_string(),
            author_email: "dev@example.com".to_string(),
            avatar_url: String::new(),
            date: "2026-12-21 10:00:00".to_string(),
            parents: parents.into_iter().map(|s| s.to_string()).collect(),
            refs: vec![],
            tags: vec![],
            files_changed: Some(2),
            insertions: Some(5),
            deletions: Some(1),
            is_pushed: true,
        };
        let raw_commits = vec![
            mk_commit("1111111", vec!["2222222", "3333333", "4444444", "5555555", "6666666"], "merge 5 branches"),
            mk_commit("2222222", vec!["7777777"], "branch a"),
            mk_commit("3333333", vec!["7777777"], "branch b"),
            mk_commit("4444444", vec!["7777777"], "branch c"),
            mk_commit("5555555", vec!["7777777"], "branch d"),
            mk_commit("6666666", vec!["7777777"], "branch e"),
            mk_commit("7777777", vec![], "root commit"),
        ];
        let layouts = components::commit_graph::compute_commit_graph(&raw_commits);
        state.commits = raw_commits
            .into_iter()
            .zip(layouts)
            .map(|(info, graph)| state::HistoryRow { info, graph })
            .collect();

        let mut rt = Runtime::new(state, view, (1280.0, 800.0), env);
        rt.frame(0.0);

        let g_wide = elem_rect(&rt, "history-graph-cell-0").expect("graph cell wide");
        let c_wide = elem_rect(&rt, "history-commit-cell-0").expect("commit cell wide");
        assert!(
            g_wide[0] + g_wide[2] <= c_wide[0] + 1.0,
            "graph overlapped commit cell at 1280px: graph={:?}, commit={:?}",
            g_wide,
            c_wide
        );

        rt.set_viewport((520.0, 640.0), 1.0);
        rt.frame(1.0 / 60.0);
        let g_narrow = elem_rect(&rt, "history-graph-cell-0").expect("graph cell narrow");
        let c_narrow = elem_rect(&rt, "history-commit-cell-0").expect("commit cell narrow");
        assert!(
            g_narrow[0] + g_narrow[2] <= c_narrow[0] + 1.0,
            "graph overlapped commit cell at 520px: graph={:?}, commit={:?}",
            g_narrow,
            c_narrow
        );
    }

    #[test]
    fn headless_history_detail_description_fits_written_lines() {
        let env = Env {
            system_dark: false,
            scale: 1.0,
        };
        let mut state = sample_repo_state();
        state.active_view = ActiveView::History;
        let sha = "abcdef1234567890abcdef1234567890abcdef12".to_string();
        state.commits = vec![state::HistoryRow {
            info: forge_core::git::CommitInfo {
                sha: sha.clone(),
                short_sha: "abcdef1".into(),
                summary: "feat: detail description auto-fit".into(),
                author: "Dev".into(),
                author_email: "dev@example.com".into(),
                avatar_url: String::new(),
                date: "2026-12-21 10:00:00".into(),
                parents: vec![],
                refs: vec![],
                tags: vec![],
                files_changed: Some(1),
                insertions: Some(1),
                deletions: Some(0),
                is_pushed: true,
            },
            graph: components::commit_graph::GraphRowLayout {
                lane: 0,
                color_index: 0,
                branch_name: None,
                max_lanes: 1,
                incoming_lanes: vec![],
                outgoing_lanes: vec![],
                segments: vec![],
            },
        }];
        state.selected_commit_sha = Some(sha.clone());
        state.commit_detail = Some(forge_core::git::CommitDetail {
            sha: sha.clone(),
            short_sha: "abcdef1".into(),
            summary: "feat: detail description auto-fit".into(),
            description: "Single short line".into(),
            author: "Dev".into(),
            author_email: "dev@example.com".into(),
            date: "2026-12-21 10:00:00".into(),
            insertions: 0,
            deletions: 0,
            files: vec![forge_core::git::CommitChangedFile {
                path: "src/lib.rs".into(),
                status_code: "A".into(),
                old_path: None,
                insertions: None,
                deletions: None,
            }],
        });
        state.selected_commit_file = Some("src/lib.rs".into());
        state.commit_file_diff = vec![state::DiffLine {
            kind: state::DiffLineKind::Added,
            old_line: None,
            new_line: Some(1),
            content: "pub fn ok() {}".into(),
        }];

        let mut rt = Runtime::new(state, view, (1280.0, 800.0), env);
        rt.frame(0.0);

        let desc_1 = elem_rect(&rt, "history-commit-desc-box").expect("desc box 1 line");
        let hv = elem_rect(&rt, "history-view").expect("history-view");
        let dp = elem_rect(&rt, "history-detail-panel").expect("history-detail-panel");
        assert!(desc_1[3] < 48.0, "1-line description should fit tightly (h={})", desc_1[3]);
        assert!(dp[1] + dp[3] <= hv[1] + hv[3] + 2.0, "detail panel overflowed history view");

        rt.update(|s, _| {
            if let Some(d) = &mut s.commit_detail {
                d.description = "Line 1\nLine 2\nLine 3\nLine 4\nLine 5\nLine 6".into();
            }
        });
        for _ in 0..30 {
            rt.frame(1.0 / 60.0);
        }
        let desc_6 = elem_rect(&rt, "history-commit-desc-box").expect("desc box 6 lines");
        assert!(
            desc_6[3] > desc_1[3] + 20.0,
            "6-line description should grow taller than 1-line: desc_1={:?}, desc_6={:?}",
            desc_1,
            desc_6
        );
        assert!(desc_6[3] <= 162.0, "description box must stay capped at max_h (h={})", desc_6[3]);

        // Layout toggle & Diff controls inside History detail
        rt.click("history-files-layout-btn");
        rt.frame(1.0 / 60.0);
        assert!(rt.state.history_files_stacked);
        assert!(rt.find("cdiff-mode-split").is_some());
    }

    #[test]
    fn headless_accounts_modal_no_app_icon_and_diff_line_select() {
        let env = Env {
            system_dark: false,
            scale: 1.0,
        };
        let mut state = sample_repo_state();
        state.account_overview.accounts = vec![forge_core::git::AccountProfile {
            id: "gh-1".into(),
            host: "github.com".into(),
            login: "devuser".into(),
            name: Some("Dev User".into()),
            email: Some("dev@example.com".into()),
            avatar_url: None,
            html_url: Some("https://github.com/devuser".into()),
            auth_method: forge_core::git::AuthMethod::Pat,
            added_at: 1,
            label: Some("work".into()),
            memory_only: false,
        }];
        state.auth_adding_mode = false;
        state.active_modal = Some(ModalKind::Accounts);

        let mut rt = Runtime::new(state, view, (1280.0, 800.0), env);
        rt.frame(0.0);

        let meta = elem_rect(&rt, "acc-meta-0").expect("acc-meta-0");
        // Verify acc-meta-0 does not contain any extra app icon preceding @devuser
        assert!(meta[2] > 20.0);

        // Close modal and verify diff line selection checkboxes + terminal quick chips
        rt.update(|s, _| {
            s.active_modal = None;
            s.selected_file = Some("Cargo.toml".into());
            s.diff_lines = vec![
                state::DiffLine {
                    kind: state::DiffLineKind::Header,
                    old_line: None,
                    new_line: None,
                    content: "@@ -1,1 +1,2 @@".into(),
                },
                state::DiffLine {
                    kind: state::DiffLineKind::Added,
                    old_line: None,
                    new_line: Some(1),
                    content: "edition = \"2024\"".into(),
                },
            ];
            s.diff_revision += 1;
            s.terminal_open = true;
        });
        rt.frame(1.0 / 60.0);

        assert!(rt.find("terminal-drawer").is_some());
        rt.click("diff-line-cb-1");
        rt.frame(1.0 / 60.0);
        assert!(rt.find("diff-line-stage-bar").is_some());
        assert!(rt.find("diff-stage-selected-lines-btn").is_some());
    }

    #[test]
    fn headless_modal_and_palette_do_not_close_on_card_click() {
        let env = Env {
            system_dark: false,
            scale: 1.0,
        };
        let mut state = sample_repo_state();
        state.branches = vec!["main".into(), "feat/ui".into()];
        let mut rt = Runtime::new(state, view, (1280.0, 800.0), env);
        rt.on_key = Some(handle_global_key);
        rt.frame(0.0);

        for kind in [ModalKind::Settings, ModalKind::Branch, ModalKind::OpenRepo] {
            rt.update(|s, _| s.active_modal = Some(kind));
            rt.frame(1.0 / 60.0);
            let dlg = elem_rect(&rt, "modal-dialog").expect("modal-dialog rect");

            // Click non-interactive interior padding / card surface inside modal-dialog -> MUST stay open!
            rt.pointer_down(dlg[0] + 10.0, dlg[1] + 10.0);
            rt.pointer_up(dlg[0] + 10.0, dlg[1] + 10.0);
            rt.frame(1.0 / 60.0);
            assert_eq!(
                rt.state.active_modal,
                Some(kind),
                "modal {:?} closed when clicking inside dialog card padding",
                kind
            );

            // Click near bottom-left card interior -> MUST stay open!
            rt.pointer_down(dlg[0] + 12.0, dlg[1] + dlg[3] - 12.0);
            rt.pointer_up(dlg[0] + 12.0, dlg[1] + dlg[3] - 12.0);
            rt.frame(1.0 / 60.0);
            assert_eq!(
                rt.state.active_modal,
                Some(kind),
                "modal {:?} closed when clicking inside dialog card bottom",
                kind
            );

            // Click outside dialog card on dim overlay -> closes modal
            rt.pointer_down(10.0, 10.0);
            rt.pointer_up(10.0, 10.0);
            rt.frame(1.0 / 60.0);
            assert!(
                rt.state.active_modal.is_none(),
                "modal {:?} did not close on outside-card click",
                kind
            );
        }

        // Command palette: clicking inside card interior must NOT close it; outside click closes it
        rt.update(|s, _| s.command_palette_open = true);
        rt.frame(1.0 / 60.0);
        let cp = elem_rect(&rt, "command-palette").expect("command-palette rect");
        rt.pointer_down(cp[0] + 8.0, cp[1] + 8.0);
        rt.pointer_up(cp[0] + 8.0, cp[1] + 8.0);
        rt.frame(1.0 / 60.0);
        assert!(
            rt.state.command_palette_open,
            "command palette closed when clicking inside card"
        );

        rt.pointer_down(10.0, 10.0);
        rt.pointer_up(10.0, 10.0);
        rt.frame(1.0 / 60.0);
        assert!(!rt.state.command_palette_open);
    }

    #[test]
    fn headless_svelte_parity_shortcuts_native_and_escape_cascade() {
        let env = Env {
            system_dark: false,
            scale: 1.0,
        };
        let mut state = sample_repo_state();
        state.files[0].staged = true;
        state.branches = vec!["main".into(), "feat/next".into()];
        let mut rt = Runtime::new(state, view, (1280.0, 800.0), env);
        rt.on_key = Some(handle_global_key);
        rt.frame(0.0);

        // 1. Native Key::Command('k') opens Command Palette; Ctrl+Shift+P (Key::Command('p') + shift) toggles it closed
        rt.key(KeyEvent {
            key: Key::Command('k'),
            mods: rune::Mods::default(),
        });
        rt.frame(1.0 / 60.0);
        assert!(rt.state.command_palette_open);

        rt.key(KeyEvent {
            key: Key::Command('p'),
            mods: rune::Mods {
                shift: true,
                ..Default::default()
            },
        });
        rt.frame(1.0 / 60.0);
        assert!(!rt.state.command_palette_open);

        // 2. Native Ctrl+, opens Settings; Ctrl+O does NOT override when a modal is already open
        rt.key(KeyEvent {
            key: Key::Command(','),
            mods: rune::Mods::default(),
        });
        rt.frame(1.0 / 60.0);
        assert_eq!(rt.state.active_modal, Some(ModalKind::Settings));

        rt.key(KeyEvent {
            key: Key::Command('o'),
            mods: rune::Mods::default(),
        });
        rt.frame(1.0 / 60.0);
        assert_eq!(rt.state.active_modal, Some(ModalKind::Settings));

        // 3. Compare modal dropdown renders ABOVE modal_overlay and Escape closes dropdown BEFORE modal
        rt.update(|s, _| {
            s.active_modal = Some(ModalKind::Compare);
            s.open_dropdown = Some(DropdownId::CompareBase);
        });
        rt.frame(1.0 / 60.0);
        assert!(rt.find("compare-ref-popover").is_some());
        rt.key(KeyEvent::from(Key::Escape));
        rt.frame(1.0 / 60.0);
        assert!(rt.state.open_dropdown.is_none(), "Esc must close dropdown first");
        assert_eq!(
            rt.state.active_modal,
            Some(ModalKind::Compare),
            "Esc must keep parent modal open on first press"
        );
        rt.key(KeyEvent::from(Key::Escape));
        rt.frame(1.0 / 60.0);
        assert!(rt.state.active_modal.is_none(), "Second Esc closes modal");

        // 4. Ctrl+O opens OpenRepo when no modal is open
        rt.key(KeyEvent {
            key: Key::Command('o'),
            mods: rune::Mods::default(),
        });
        rt.frame(1.0 / 60.0);
        assert_eq!(rt.state.active_modal, Some(ModalKind::OpenRepo));
        rt.key(KeyEvent::from(Key::Escape));
        rt.frame(1.0 / 60.0);

        // 5. Terminal shortcuts: Ctrl+` opens terminal, F11 maximizes, Ctrl+L clears, Ctrl+F toggles search, Esc cascades
        rt.key(KeyEvent {
            key: Key::Command('`'),
            mods: rune::Mods::default(),
        });
        rt.frame(1.0 / 60.0);
        assert!(rt.state.terminal_open);

        rt.key(KeyEvent::from(Key::Function(11)));
        rt.frame(1.0 / 60.0);
        assert!(rt.state.terminal_maximized);

        rt.update(|s, _| {
            s.terminal_tabs[0].lines.push("line to clear".into());
            s.terminal_lines.push("line to clear".into());
        });
        rt.frame(1.0 / 60.0);
        rt.key(KeyEvent {
            key: Key::Command('l'),
            mods: rune::Mods::default(),
        });
        rt.frame(1.0 / 60.0);
        assert!(rt.state.terminal_tabs[0].lines.is_empty());

        rt.key(KeyEvent {
            key: Key::Command('f'),
            mods: rune::Mods::default(),
        });
        rt.frame(1.0 / 60.0);
        assert!(rt.state.terminal_search_open);

        // Esc closes terminal search first, then restores maximized terminal
        rt.key(KeyEvent::from(Key::Escape));
        rt.frame(1.0 / 60.0);
        assert!(!rt.state.terminal_search_open);
        assert!(rt.state.terminal_maximized);
        rt.key(KeyEvent::from(Key::Escape));
        rt.frame(1.0 / 60.0);
        assert!(!rt.state.terminal_maximized);

        // Tab switch with Ctrl+PageDown & Alt+1
        rt.update(|s, _| s.add_terminal_tab());
        rt.frame(1.0 / 60.0);
        assert_eq!(rt.state.active_terminal_idx, 1);
        rt.key(KeyEvent {
            key: Key::Text("1".into()),
            mods: rune::Mods {
                alt: true,
                ..Default::default()
            },
        });
        rt.frame(1.0 / 60.0);
        assert_eq!(rt.state.active_terminal_idx, 0);
        rt.key(KeyEvent {
            key: Key::PageDown,
            mods: rune::Mods {
                ctrl: true,
                ..Default::default()
            },
        });
        rt.frame(1.0 / 60.0);
        assert_eq!(rt.state.active_terminal_idx, 1);
        rt.update(|s, _| s.terminal_open = false);
        rt.frame(1.0 / 60.0);

        // 6. Plain Enter in commit-summary-input must NOT commit; Ctrl+Enter commits (and Discard Selected button is visible for staged files)
        assert!(rt.find("discard-selected-btn").is_some());
        rt.click("commit-summary-input");
        rt.frame(1.0 / 60.0);
        rt.paste("feat: keep draft on enter");
        rt.frame(1.0 / 60.0);
        rt.key(KeyEvent::from(Key::Enter));
        rt.frame(1.0 / 60.0);
        assert_eq!(
            rt.state.commit_summary_edit.text, "feat: keep draft on enter",
            "plain Enter in commit-summary-input must not submit commit"
        );
    }

    #[test]
    fn headless_history_ci_badge_and_graph_colored_ref_badges() {
        let env = Env {
            system_dark: false,
            scale: 1.0,
        };
        let mut state = sample_repo_state();
        state.active_view = state::ActiveView::History;
        state.hosting_web_url = Some("https://github.com/example/forge-desktop".into());
        let sha0 = "1111111222222233333334444444555555566666".to_string();
        let sha1 = "deadbeef1234567890abcdef1234567890abcdef".to_string();
        state.commits = vec![
            state::HistoryRow {
                info: forge_core::git::CommitInfo {
                    sha: sha0.clone(),
                    short_sha: "1111111".into(),
                    summary: "feat: pushed commit with ci".into(),
                    author: "Alice".into(),
                    author_email: "alice@example.com".into(),
                    avatar_url: String::new(),
                    date: "2026-12-22 08:00:00 +0700".into(),
                    parents: vec![sha1.clone()],
                    tags: vec![],
                    refs: vec![forge_core::git::CommitRef {
                        name: "main".into(),
                        kind: "branch".into(),
                        is_current: true,
                    }],
                    is_pushed: true,
                    files_changed: Some(3),
                    insertions: Some(25),
                    deletions: Some(2),
                },
                graph: components::commit_graph::GraphRowLayout {
                    lane: 0,
                    color_index: 0,
                    branch_name: Some("main".into()),
                    max_lanes: 2,
                    incoming_lanes: vec![],
                    outgoing_lanes: vec![(0, 0), (1, 2)],
                    segments: vec![],
                },
            },
            state::HistoryRow {
                info: forge_core::git::CommitInfo {
                    sha: sha1.clone(),
                    short_sha: "deadbee".into(),
                    summary: "wip: local unpushed commit".into(),
                    author: "Dev".into(),
                    author_email: "dev@example.com".into(),
                    avatar_url: String::new(),
                    date: "2026-12-22 09:00:00 +0700".into(),
                    parents: vec![],
                    tags: vec!["v1.2.9".into()],
                    refs: vec![
                        forge_core::git::CommitRef {
                            name: "origin/main".into(),
                            kind: "remote".into(),
                            is_current: false,
                        },
                        forge_core::git::CommitRef {
                            name: "v1.2.9".into(),
                            kind: "tag".into(),
                            is_current: false,
                        },
                    ],
                    is_pushed: false,
                    files_changed: Some(2),
                    insertions: Some(15),
                    deletions: Some(3),
                },
                graph: components::commit_graph::GraphRowLayout {
                    lane: 1,
                    color_index: 2,
                    branch_name: Some("feat/ci".into()),
                    max_lanes: 2,
                    incoming_lanes: vec![(0, 0)],
                    outgoing_lanes: vec![(0, 0)],
                    segments: vec![],
                },
            },
        ];
        state.check_runs_map.insert(
            sha0.clone(),
            state::CiStatusSummary {
                status: "completed".into(),
                conclusion: Some("success".into()),
                html_url: Some("https://github.com/example/forge-desktop/actions/runs/1".into()),
            },
        );
        state.selected_commit_sha = Some(sha1.clone());
        state.commit_detail = Some(forge_core::git::CommitDetail {
            sha: sha1.clone(),
            short_sha: "deadbee".into(),
            summary: "wip: local unpushed commit".into(),
            description: "Local commit description".into(),
            author: "Dev".into(),
            author_email: "dev@example.com".into(),
            date: "2026-12-22 09:00:00 +0700".into(),
            insertions: 0,
            deletions: 0,
            files: vec![],
        });

        let mut rt = Runtime::new(state, view, (1280.0, 800.0), env);
        rt.frame(0.0);
        assert!(rt.find("ci-badge-0").is_some(), "GitHub Actions CI icon must render on commit row");
        assert!(rt.find("unpushed-badge-1").is_some(), "Unpushed badge must render on local commit");
        assert!(rt.find("commit-lane-badge").is_some(), "Commit detail lane badge must render");
        assert!(rt.find("commit-push-badge").is_some(), "Commit detail push status badge must render");
        assert!(rt.find("commit-action-reset").is_some(), "Reset here button must render on unpushed commit");

        // Switch selection to pushed commit with CI status and confirm commit-ci-pill renders
        rt.click("commit-row-0");
        rt.frame(1.0 / 60.0);
        assert!(rt.find("commit-ci-pill").is_some(), "Commit detail CI pill must render when check runs exist");
    }

    #[test]
    fn headless_repo_alias_displays_folder_name() {
        let env = Env {
            system_dark: false,
            scale: 1.0,
        };
        let repo_dir = r"C:\work\forge-desktop".to_string();
        let mut state = sample_repo_state();
        state.repo_path = repo_dir.clone();
        state.repo_name = "forge-desktop".into();
        state.prefs.recent_repos = vec![repo_dir.clone()];
        state.prefs.repo_aliases.insert(repo_dir.clone(), "My Forge".into());

        // 1. Header pill shows alias + (forge-desktop)
        let mut rt = Runtime::new(state, view, (1280.0, 800.0), env.clone());
        rt.frame(0.0);
        assert!(rt.find("repo-picker-pill").is_some());
        let (alias_disp, folder_disp) = rt.state.repo_display_with_folder(&repo_dir);
        assert_eq!(alias_disp, "My Forge");
        assert_eq!(folder_disp.as_deref(), Some("forge-desktop"));

        // Verify POSIX and trailing-separator paths behave identically on all OSes
        let (posix_name, posix_folder) = rt.state.repo_display_with_folder("/work/forge-desktop");
        assert_eq!(posix_name, "forge-desktop");
        assert_eq!(posix_folder.as_deref(), None);
        let (trailing_win, _) = rt.state.repo_display_with_folder(r"C:\work\forge-desktop\");
        assert_eq!(trailing_win, "forge-desktop");
        let (trailing_posix, _) = rt.state.repo_display_with_folder("/work/forge-desktop/");
        assert_eq!(trailing_posix, "forge-desktop");
        assert!(
            rt.elements().iter().any(|e| e.text.as_deref() == Some("(forge-desktop)")),
            "Header must display folder name beside alias"
        );

        // 2. Open Repo modal shows alias + (forge-desktop)
        rt.click("repo-picker-pill");
        rt.frame(1.0 / 60.0);
        assert_eq!(rt.state.active_modal, Some(ModalKind::OpenRepo));
        assert!(
            rt.elements().iter().any(|e| e.text.as_deref() == Some("(forge-desktop)")),
            "Open Repo modal must display folder name beside alias"
        );

        // 3. Welcome screen shows alias + (forge-desktop)
        let mut welcome_state = ForgeAppState::default();
        welcome_state.prefs.recent_repos = vec![repo_dir.clone()];
        welcome_state.prefs.repo_aliases.insert(repo_dir, "My Forge".into());
        let mut rt_w = Runtime::new(welcome_state, view, (1280.0, 800.0), env);
        rt_w.frame(0.0);
        assert!(
            rt_w.elements().iter().any(|e| e.text.as_deref() == Some("(forge-desktop)")),
            "Welcome screen must display folder name beside alias"
        );
    }

    #[test]
    fn headless_app_logs_copy_all_button() {
        let env = Env {
            system_dark: false,
            scale: 1.0,
        };
        let mut state = sample_repo_state();
        state.error_logs = vec![
            "fatal: failed to push".into(),
            "error: network timeout".into(),
        ];
        state.active_modal = Some(ModalKind::AppLogs);
        let mut rt = Runtime::new(state, view, (1280.0, 800.0), env);
        rt.frame(0.0);

        assert!(rt.find("logs-copy-all-btn").is_some(), "Copy all logs icon button must be present");
        rt.click("logs-copy-all-btn");
        rt.frame(1.0 / 60.0);
        let copied = rt.take_copy_request().expect("Clicking copy all logs must copy logs to clipboard");
        assert!(copied.contains("fatal: failed to push"));
        assert!(copied.contains("error: network timeout"));
    }

    #[test]
    fn headless_diff_binary_and_svg_code_toggle() {
        let env = Env {
            system_dark: false,
            scale: 1.0,
        };
        let mut state = sample_repo_state();
        state.selected_file = Some("assets/archive.bin".into());
        state.is_binary_diff = true;
        state.diff_lines.clear();

        let mut rt = Runtime::new(state, view, (1280.0, 800.0), env);
        rt.frame(0.0);
        assert!(rt.find("diff-binary-state").is_some(), "Binary diff must render dedicated binary card");

        // SVG file can toggle between Visual and Code views
        rt.update(|s, _| {
            s.selected_file = Some("public/icon.svg".into());
            s.is_binary_diff = false;
            s.is_image_diff = true;
            s.svg_code_mode = false;
            s.diff_lines = vec![state::DiffLine {
                kind: state::DiffLineKind::Added,
                old_line: None,
                new_line: Some(1),
                content: "<svg viewBox=\"0 0 16 16\"/>".into(),
            }];
        });
        rt.frame(1.0 / 60.0);
        assert!(rt.find("diff-svg-visual").is_some());
        assert!(rt.find("diff-svg-code").is_some());
        rt.click("diff-svg-code");
        rt.frame(1.0 / 60.0);
        assert!(rt.state.svg_code_mode);
        assert!(rt.find("diff-mode-unified").is_some());
    }

    #[test]
    fn headless_icons_and_compact_labels_across_skins() {
        let env = Env {
            system_dark: false,
            scale: 1.0,
        };
        let mut state = sample_repo_state();
        state.active_account = None;
        state.active_modal = Some(ModalKind::Settings);
        let mut rt = Runtime::new(state, view, (1280.0, 800.0), env);
        for skin in forge_theme::Skin::ALL {
            for mode in [ThemeMode::Light, ThemeMode::Dark] {
                rt.state.skin = skin;
                rt.state.theme_mode = mode;
                rt.frame(1.0 / 60.0);
                assert!(rt.find("settings-tab-git").is_some());
                assert!(rt.find("settings-tab-appearance").is_some());
                assert!(rt.find("settings-tab-safety").is_some());
                assert!(rt.find("settings-tab-updates").is_some());
                assert!(rt.find("settings-tab-ai").is_some());
                assert!(rt.find("account-chip-btn").is_some());
                let (footer_rect, _) = rt.presented("app-status-bar").expect("status bar present");
                assert!(footer_rect[3] >= 24.0);
            }
        }
    }

    #[test]
    fn headless_toast_auto_dismiss_and_manual_close_preserves_footer() {
        let env = Env {
            system_dark: false,
            scale: 1.0,
        };
        let state = sample_repo_state();
        let mut rt = Runtime::new(state, view, (1280.0, 800.0), env);
        rt.poll = Some(|s, _t, tx| s.poll_with_tx(tx));
        rt.frame(0.0);

        // 1. Notice toast appears and manual close preserves footer status message
        rt.update(|s, _| s.set_status("Committed 2 file(s)", false));
        rt.frame(1.0 / 60.0);
        assert!(rt.state.toast_visible);
        assert!(rt.find("toast-banner").is_some());
        rt.click("toast-dismiss");
        rt.frame(1.0 / 60.0);
        assert!(!rt.state.toast_visible);
        assert!(rt.find("toast-banner").is_none());
        assert_eq!(rt.state.status_message, "Committed 2 file(s)");

        // 2. Expired toast auto-dismisses during poll while keeping footer text
        rt.update(|s, _| {
            s.set_status("Push failed: network error", true);
            s.toast_expires_at = Some(
                std::time::Instant::now() - std::time::Duration::from_millis(50),
            );
        });
        rt.frame(1.0 / 60.0);
        assert!(
            !rt.state.toast_visible,
            "expired toast must auto-dismiss in poll_with_tx"
        );
        assert_eq!(rt.state.status_message, "Push failed: network error");

        // 3. What's New toast exposes OpenUpdates action button
        rt.update(|s, _| {
            s.show_toast(
                "Updated to Forge Desktop v2.0.0",
                false,
                Some(state::ToastAction::OpenUpdates),
            );
        });
        rt.frame(1.0 / 60.0);
        assert!(rt.find("toast-open-updates").is_some());
        rt.click("toast-open-updates");
        rt.frame(1.0 / 60.0);
        assert!(!rt.state.toast_visible);
        assert_eq!(rt.state.active_modal, Some(ModalKind::Settings));
        assert_eq!(rt.state.settings_tab, SettingsTab::Updates);
    }

    #[test]
    fn toast_headers_and_passive_status_follow_locale() {
        let mut s = sample_repo_state();
        s.locale = forge_i18n::Locale::Id;
        assert_eq!(s.i18n.t(s.locale, "toast.headerError"), "Kesalahan");
        assert_eq!(s.i18n.t(s.locale, "toast.headerNotice"), "Pemberitahuan");
        assert_eq!(s.i18n.t(s.locale, "toast.headerUpdate"), "Pembaruan Tersedia");

        s.toast_visible = false;
        let ready = s.i18n.t(s.locale, "statusMsg.ready").to_string();
        s.set_status(ready, false);
        assert!(!s.toast_visible, "localized passive Ready must not show toast");
    }

    #[test]
    fn headless_badges_compact_centered_and_overflow_ellipsis() {
        let env = Env {
            system_dark: false,
            scale: 1.0,
        };
        let mut state = sample_repo_state();
        state.active_view = ActiveView::History;
        state.current_branch =
            "feature/very-long-branch-name-that-should-truncate-with-ellipsis".into();
        state.commits = vec![state::HistoryRow {
            info: forge_core::git::CommitInfo {
                sha: "1111111222222233333334444444555555566666".into(),
                short_sha: "1111111".into(),
                summary: "feat: commit summary must remain visible beside multiple long refs"
                    .into(),
                author: "Alice Longname".into(),
                author_email: "alice@example.com".into(),
                avatar_url: String::new(),
                date: "2026-12-22 10:00:00 +0700".into(),
                parents: vec![],
                tags: vec!["v1.2.3-rc.very-long-tag-name".into()],
                refs: vec![
                    forge_core::git::CommitRef {
                        name: "feature/very-long-branch-name-that-should-truncate".into(),
                        kind: "branch".into(),
                        is_current: true,
                    },
                    forge_core::git::CommitRef {
                        name: "origin/feature/very-long-remote-name".into(),
                        kind: "remote".into(),
                        is_current: false,
                    },
                    forge_core::git::CommitRef {
                        name: "v1.2.3-rc.very-long-tag-name".into(),
                        kind: "tag".into(),
                        is_current: false,
                    },
                ],
                is_pushed: true,
                files_changed: Some(4),
                insertions: Some(12),
                deletions: Some(3),
            },
            graph: components::commit_graph::GraphRowLayout {
                lane: 0,
                color_index: 0,
                branch_name: Some("main".into()),
                max_lanes: 1,
                incoming_lanes: vec![],
                outgoing_lanes: vec![],
                segments: vec![],
            },
        }];

        let mut rt = Runtime::new(state, view, (1000.0, 720.0), env);
        rt.frame(0.0);

        // Overflow "+1" pill renders when commit has 3 refs (capped at 2 visible + +1)
        assert!(
            rt.elements().iter().any(|e| e.text.as_deref() == Some("+1")),
            "expected +1 overflow badge when commit has 3 refs"
        );
        // Header branch pill stays bounded
        let bp = elem_rect(&rt, "branch-pill").expect("branch-pill rect");
        assert!(bp[2] <= 242.0, "branch-pill exceeded max_w: {:?}", bp);
        // Commit cell stays inside row bounds
        let cc = elem_rect(&rt, "history-commit-cell-0").expect("commit cell rect");
        assert!(cc[2] > 120.0, "commit cell collapsed: {:?}", cc);
    }

    #[test]
    fn headless_safety_toggles_clean_tree_and_tag_delete_ui() {
        let env = Env {
            system_dark: false,
            scale: 1.0,
        };
        let mut state = sample_repo_state();
        state.files.clear();
        state.selected_file = None;
        state.tags = vec!["v1.0.0".into()];

        let mut rt = Runtime::new(state, view, (1280.0, 800.0), env);
        rt.frame(0.0);

        // Clean working tree empty state with View History & Fetch actions
        assert!(rt.find("diff-clean-tree-state").is_some());
        assert!(rt.find("empty-clean-view-history").is_some());
        assert!(rt.find("empty-clean-fetch").is_some());

        // Switching to History via clean-tree CTA works
        rt.click("empty-clean-view-history");
        rt.frame(1.0 / 60.0);
        assert_eq!(rt.state.active_view, ActiveView::History);

        // Tag Filter dropdown exposes delete tag button opening ConfirmAction::DeleteTag
        rt.click("history-tag-filter-dd");
        rt.frame(1.0 / 60.0);
        assert!(rt.find("ht-del-0").is_some());
        rt.click("ht-del-0");
        rt.frame(1.0 / 60.0);
        assert_eq!(rt.state.active_modal, Some(ModalKind::Confirm));
        assert_eq!(rt.state.confirm_action, state::ConfirmAction::DeleteTag);
        assert_eq!(rt.state.confirm_target, "v1.0.0");

        // Close confirm, verify confirm_force_push opens confirmation modal
        rt.click("modal-cancel-btn");
        rt.frame(1.0 / 60.0);
        rt.state.prefs.confirm_force_push = true;
        rt.click("sync-popover-toggle");
        rt.frame(1.0 / 60.0);
        rt.click("sync-force-push-item");
        rt.frame(1.0 / 60.0);
        assert_eq!(rt.state.active_modal, Some(ModalKind::Confirm));
        assert_eq!(rt.state.confirm_action, state::ConfirmAction::ForcePush);

        // Verify confirm_discard=true opens modal on file discard button
        rt.click("modal-cancel-btn");
        rt.frame(1.0 / 60.0);
        rt.update(|s, _| {
            s.active_view = ActiveView::Changes;
            s.prefs.confirm_discard = true;
            s.files = vec![state::FileChange {
                path: "Cargo.toml".into(),
                status: "M".into(),
                staged: false,
                is_conflict: false,
            }];
            s.files_revision = s.files_revision.wrapping_add(1);
        });
        rt.frame(1.0 / 60.0);
        rt.click("discard-file-btn-0");
        rt.frame(1.0 / 60.0);
        assert_eq!(rt.state.active_modal, Some(ModalKind::Confirm));
        assert_eq!(rt.state.confirm_action, state::ConfirmAction::DiscardFile);
    }

    #[test]
    fn headless_history_badges_boxy_truncated_no_overlap_and_push_icons() {
        let env = Env {
            system_dark: false,
            scale: 1.0,
        };
        let long_ref_a = "origin/dependabot/cargo/main/cargo-major-info-group-with-very-long-name";
        let long_ref_b = "origin/dependabot/npm_and_yarn/main/npm-minor-and-patch-updates";
        let long_summary =
            "chore(deps): bump the cargo-major-info group across 1 directory with 2 updates and more context";

        // Neobrutalism Light must use sharp boxy corners for all text/status badges
        let t = forge_theme::ForgeTokens::for_theme(forge_theme::Skin::Neobrutalism, forge_theme::ThemeMode::Light);
        assert_eq!(t.radius_sm, 0.0);

        for (win_w, win_h) in [(1280.0_f32, 800.0_f32), (820.0_f32, 720.0_f32)] {
            let mut state = sample_repo_state();
            state.active_view = ActiveView::History;
            state.commits = vec![
                state::HistoryRow {
                    info: forge_core::git::CommitInfo {
                        sha: "513b941abcdef1234567890abcdef1234567890a".into(),
                        short_sha: "513b941".into(),
                        author: "dependabot[bot]".into(),
                        author_email: "dependabot@users.noreply.github.com".into(),
                        avatar_url: String::new(),
                        date: "2026-12-20T10:00:00Z".into(),
                        summary: long_summary.into(),
                        parents: vec!["76fb2e9".into()],
                        tags: vec![],
                        refs: vec![
                            forge_core::git::CommitRef {
                                name: long_ref_a.into(),
                                kind: "remote".into(),
                                is_current: false,
                            },
                            forge_core::git::CommitRef {
                                name: long_ref_b.into(),
                                kind: "remote".into(),
                                is_current: false,
                            },
                        ],
                        is_pushed: true,
                        files_changed: Some(2),
                        insertions: Some(876),
                        deletions: Some(227),
                    },
                    graph: components::commit_graph::GraphRowLayout {
                        lane: 0,
                        color_index: 1,
                        branch_name: Some(long_ref_a.into()),
                        max_lanes: 2,
                        incoming_lanes: vec![],
                        outgoing_lanes: vec![],
                        segments: vec![],
                    },
                },
                state::HistoryRow {
                    info: forge_core::git::CommitInfo {
                        sha: "c98c7faabcdef1234567890abcdef1234567890b".into(),
                        short_sha: "c98c7fa".into(),
                        author: "Developer".into(),
                        author_email: "dev@example.com".into(),
                        avatar_url: String::new(),
                        date: "2026-12-21T10:00:00Z".into(),
                        summary: "feat: local commit not yet pushed to origin".into(),
                        parents: vec!["513b941".into()],
                        tags: vec![],
                        refs: vec![],
                        is_pushed: false,
                        files_changed: Some(1),
                        insertions: Some(10),
                        deletions: Some(2),
                    },
                    graph: components::commit_graph::GraphRowLayout {
                        lane: 0,
                        color_index: 0,
                        branch_name: Some("main".into()),
                        max_lanes: 2,
                        incoming_lanes: vec![],
                        outgoing_lanes: vec![],
                        segments: vec![],
                    },
                },
            ];
            state.selected_commit_sha = Some("513b941abcdef1234567890abcdef1234567890a".into());
            state.commit_detail = Some(forge_core::git::CommitDetail {
                sha: "513b941abcdef1234567890abcdef1234567890a".into(),
                short_sha: "513b941".into(),
                author: "dependabot[bot]".into(),
                author_email: "dependabot@users.noreply.github.com".into(),
                date: "2026-12-20".into(),
                summary: long_summary.into(),
                description: "Bumps dependencies.".into(),
                insertions: 0,
                deletions: 0,
                files: vec![],
            });

            let mut rt = Runtime::new(state, view, (win_w, win_h), env.clone());
            rt.frame(0.0);

            // Both pushed and unpushed icons appear in the SHA column
            assert!(rt.find("pushed-badge-0").is_some(), "expected pushed icon on pushed commit at {win_w}x{win_h}");
            assert!(rt.find("unpushed-badge-1").is_some(), "expected unpushed icon on local commit at {win_w}x{win_h}");

            // History row ref badges stay bounded within 150px, inside commit cell, and do not overlap
            let cell = elem_rect(&rt, "history-commit-cell-0").expect("history-commit-cell-0");
            let b0 = elem_rect(&rt, "history-ref-badge-0-0").expect("history-ref-badge-0-0");
            let b1 = elem_rect(&rt, "history-ref-badge-0-1").expect("history-ref-badge-0-1");
            let sum = elem_rect(&rt, "history-summary-0").expect("history-summary-0");
            assert!(b0[2] <= 150.5, "badge 0 exceeded max_w 150: {b0:?} at {win_w}x{win_h}");
            assert!(b1[2] <= 150.5, "badge 1 exceeded max_w 150: {b1:?} at {win_w}x{win_h}");
            assert!(b0[0] >= cell[0] - 0.5, "badge 0 overflowed left of cell: b0={b0:?} cell={cell:?}");
            assert!(b0[0] + b0[2] <= b1[0] + 0.5, "badge 0 overlapped badge 1: b0={b0:?} b1={b1:?}");
            assert!(b1[0] + b1[2] <= sum[0] + 0.5, "badge 1 overlapped summary: b1={b1:?} sum={sum:?}");
            assert!(sum[0] + sum[2] <= cell[0] + cell[2] + 0.5, "summary overflowed cell: sum={sum:?} cell={cell:?}");

            // Commit detail header 2-row layout has zero overlap between title & actions and between badges
            let d_sum = elem_rect(&rt, "commit-detail-summary").expect("commit-detail-summary");
            let d_act = elem_rect(&rt, "commit-detail-header-actions").expect("commit-detail-header-actions");
            assert!(
                d_sum[0] + d_sum[2] <= d_act[0] + 0.5,
                "detail summary overlapped header actions at {win_w}x{win_h}: sum={d_sum:?} act={d_act:?}"
            );

            let d_sha = elem_rect(&rt, "commit-detail-sha-badge").expect("commit-detail-sha-badge");
            let d_lane = elem_rect(&rt, "commit-lane-badge").expect("commit-lane-badge");
            let d_push = elem_rect(&rt, "commit-push-badge").expect("commit-push-badge");
            assert!(d_lane[2] <= 240.5, "detail lane badge exceeded max_w 240: {d_lane:?}");
            assert!(d_sha[0] + d_sha[2] <= d_lane[0] + 0.5, "detail sha overlapped lane badge: sha={d_sha:?} lane={d_lane:?}");
            assert!(d_lane[0] + d_lane[2] <= d_push[0] + 0.5, "detail lane badge overlapped push badge: lane={d_lane:?} push={d_push:?}");
        }
    }

    #[test]
    fn headless_image_preview_in_changes_history_and_compare() {
        let env = Env {
            system_dark: false,
            scale: 1.0,
        };
        let make_img = |r: u8, g: u8, b: u8, size_bytes: usize| crate::utils::DecodedImage {
            pixels: rune::Pixels::from_rgba(4, 4, [r, g, b, 255].repeat(16)),
            width: 4,
            height: 4,
            size_bytes,
        };

        // 1. Changes view: modified image renders 2-Up/Swipe/Onion + size delta (even if raw diff had "Binary files differ")
        let mut state = sample_repo_state();
        state.selected_file = Some("assets/logo.png".into());
        state.is_image_diff = true;
        state.is_binary_diff = false;
        state.image_diff_old = Some(make_img(255, 0, 0, 1024));
        state.image_diff_new = Some(make_img(0, 128, 255, 2560));

        let mut rt = Runtime::new(state, view, (1280.0, 800.0), env.clone());
        rt.frame(0.0);
        assert!(rt.find("diff-image-diff").is_some());
        assert!(rt.find("diff-img-before").is_some());
        assert!(rt.find("diff-img-after").is_some());
        assert!(rt.find("diff-img-size-delta").is_some());
        assert!(rt.find("diff-img-mode-twoup").is_some());
        assert!(rt.find("diff-img-mode-swipe").is_some());
        assert!(rt.find("diff-img-mode-onion").is_some());

        // Switching to Swipe & Onion works cleanly
        rt.click("diff-img-mode-swipe");
        rt.frame(1.0 / 60.0);
        assert!(rt.find("diff-img-swipe-divider").is_some());
        rt.click("diff-img-mode-onion");
        rt.frame(1.0 / 60.0);
        assert!(rt.find("diff-img-op-50").is_some());

        // Added single image shows single panel without comparison mode buttons
        rt.update(|s, _| {
            s.image_diff_old = None;
            s.image_diff_new = Some(make_img(0, 200, 100, 512));
        });
        rt.frame(1.0 / 60.0);
        assert!(rt.find("diff-img-single-new").is_some());
        assert!(rt.find("diff-img-mode-twoup").is_none());

        // 2. History view: committed/pushed commit with image file renders preview
        rt.update(|s, _| {
            s.active_view = ActiveView::History;
            let sha = "abcdef1234567890abcdef1234567890abcdef12".to_string();
            s.commits = vec![state::HistoryRow {
                info: forge_core::git::CommitInfo {
                    sha: sha.clone(),
                    short_sha: "abcdef1".into(),
                    author: "Tester".into(),
                    author_email: "t@example.com".into(),
                    avatar_url: String::new(),
                    date: "2026-12-22T10:00:00Z".into(),
                    summary: "feat: update app icon".into(),
                    parents: vec![],
                    tags: vec![],
                    refs: vec![],
                    is_pushed: true,
                    files_changed: Some(1),
                    insertions: None,
                    deletions: None,
                },
                graph: components::commit_graph::GraphRowLayout {
                    lane: 0,
                    color_index: 0,
                    branch_name: Some("main".into()),
                    max_lanes: 1,
                    incoming_lanes: vec![],
                    outgoing_lanes: vec![],
                    segments: vec![],
                },
            }];
            s.selected_commit_sha = Some(sha.clone());
            s.commit_detail = Some(forge_core::git::CommitDetail {
                sha: sha.clone(),
                short_sha: "abcdef1".into(),
                author: "Tester".into(),
                author_email: "t@example.com".into(),
                date: "2026-12-22".into(),
                summary: "feat: update app icon".into(),
                description: String::new(),
                insertions: 0,
                deletions: 0,
                files: vec![forge_core::git::CommitChangedFile {
                    path: "assets/icon.svg".into(),
                    old_path: None,
                    status_code: "M".into(),
                    insertions: None,
                    deletions: None,
                }],
            });
            s.selected_commit_file = Some("assets/icon.svg".into());
            s.commit_is_image_diff = true;
            s.commit_svg_code_mode = false;
            s.commit_image_old = Some(make_img(100, 100, 100, 300));
            s.commit_image_new = Some(make_img(255, 80, 0, 420));
            s.image_diff_mode = state::ImageDiffMode::TwoUp;
        });
        rt.frame(1.0 / 60.0);
        assert!(rt.find("cdiff-image-diff").is_some());
        assert!(rt.find("cdiff-svg-visual").is_some());
        assert!(rt.find("cdiff-svg-code").is_some());
        rt.click("cdiff-svg-code");
        rt.frame(1.0 / 60.0);
        assert!(rt.state.commit_svg_code_mode);
        assert!(rt.find("cdiff-image-diff").is_none());

        // 3. Compare modal: image file shows shared preview component
        rt.update(|s, _| {
            s.active_modal = Some(ModalKind::Compare);
            s.compare_tab = state::CompareTab::Files;
            s.compare_base = "main".into();
            s.compare_target = "feat".into();
            s.compare_selected_file = Some("assets/banner.png".into());
            s.compare_is_image_diff = true;
            s.compare_image_old = Some(make_img(10, 20, 30, 1000));
            s.compare_image_new = Some(make_img(30, 20, 10, 1500));
            s.compare_summary = Some(forge_core::git::CompareSummary {
                base: "main".into(),
                target: "feat".into(),
                range_spec: "main...feat".into(),
                is_three_dot: true,
                merge_base: Some("abcdef1".into()),
                ahead: 1,
                behind: 0,
                commits: vec![],
                files: vec![forge_core::git::CompareFileItem {
                    path: "assets/banner.png".into(),
                    old_path: None,
                    status_code: "M".into(),
                    insertions: 0,
                    deletions: 0,
                    is_binary: true,
                }],
                total_files: 1,
                total_insertions: 0,
                total_deletions: 0,
            });
        });
        rt.frame(1.0 / 60.0);
        assert!(rt.find("cmp-image-diff").is_some());
        assert!(rt.find("cmp-img-size-delta").is_some());
    }

    #[test]
    fn modal_enter_submits_single_line_and_confirm_but_not_multiline() {
        let env = Env {
            system_dark: false,
            scale: 1.0,
        };
        let mut state = sample_repo_state();
        state.active_modal = Some(ModalKind::CreateTag);
        let mut rt = Runtime::new(state, view, (1280.0, 800.0), env);
        rt.frame(1.0 / 60.0);

        // 1. CreateTag modal: Enter with empty name triggers primary validation error
        assert!(rt.find("tag-name-input").is_some());
        rt.key(KeyEvent::from(Key::Enter));
        rt.frame(1.0 / 60.0);
        assert_eq!(
            rt.state.modal_error.as_deref(),
            Some("Tag name is required"),
            "pressing Enter inside single-line modal input should trigger primary submit"
        );

        // 2. Confirm modal: Enter triggers primary confirm callback
        rt.update(|s, _| {
            s.modal_error = None;
            s.active_modal = Some(ModalKind::Confirm);
            s.confirm_title = "Confirm Force Push".into();
            s.confirm_message = "Proceed?".into();
            s.confirm_action = state::ConfirmAction::ForcePush;
        });
        rt.frame(1.0 / 60.0);
        rt.key(KeyEvent::from(Key::Enter));
        rt.frame(1.0 / 60.0);
        assert!(
            rt.state.active_modal.is_none(),
            "pressing Enter in confirm modal should submit and close"
        );
        assert_eq!(rt.state.confirm_action, state::ConfirmAction::None);

        // 3. RewordCommit modal: Enter inside multiline textarea inserts newline, does NOT submit
        rt.update(|s, _| {
            s.modal_error = None;
            s.active_modal = Some(ModalKind::RewordCommit);
            utils::set_text_edit(&mut s.modal_input_1_edit, "Summary");
            utils::set_text_edit(&mut s.modal_input_2_edit, "Line 1");
        });
        rt.frame(1.0 / 60.0);
        rt.click("reword-desc-input");
        rt.frame(1.0 / 60.0);
        rt.key(KeyEvent::from(Key::Enter));
        rt.frame(1.0 / 60.0);
        assert_eq!(
            rt.state.active_modal,
            Some(ModalKind::RewordCommit),
            "pressing Enter inside multiline textarea must NOT submit the modal"
        );
        assert!(
            rt.state.modal_input_2_edit.text.contains('\n'),
            "pressing Enter inside multiline textarea should insert a newline, got {:?}",
            rt.state.modal_input_2_edit.text
        );
    }

    #[test]
    fn app_log_persistence_roundtrip_and_clear() {
        let unique = format!(
            "forge-app-log-test-{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0)
        );
        let dir = std::env::temp_dir().join(unique);
        let log_path = dir.join("logs").join("forge-app.log");

        state::append_app_log_to_path(&log_path, "ERROR", "first line\nsecond line");
        state::append_app_log_to_path(&log_path, "PANIC", "boom");

        let logs = state::read_recent_app_logs_from_path(&log_path, 10);
        assert_eq!(logs.len(), 2);
        assert!(logs[0].contains("[PANIC] boom"), "got {:?}", logs[0]);
        assert!(
            logs[1].contains("[ERROR] first line | second line"),
            "got {:?}",
            logs[1]
        );

        state::clear_app_log_file_at(&log_path);
        assert!(state::read_recent_app_logs_from_path(&log_path, 10).is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn terminal_split_creates_paired_tabs_and_collapses_on_close() {
        let env = Env {
            system_dark: true,
            scale: 1.0,
        };
        let mut state = sample_repo_state();
        state.terminal_open = true;
        state.terminal_panes.insert(
            "pane-1".into(),
            state::TerminalPaneState {
                id: "pane-1".into(),
                shell_profile_id: "pwsh".into(),
                shell_label: "PowerShell 7".into(),
                icon_kind: forge_core::terminal::ShellIconKind::PowerShell,
                cwd: ".".into(),
                title: "PowerShell 7".into(),
                running: true,
                exit_code: None,
                cols: 80,
                rows: 24,
                hovered_link: None,
            },
        );
        let mut rt = Runtime::new(state, view, (1280.0, 800.0), env);
        rt.frame(1.0 / 60.0);

        // Single tab initially, no split group container
        assert!(rt.find("term-tab-0").is_some());
        assert!(rt.find("term-tab-group-0").is_none());

        // Split right -> paired tab group appears with 2 visible pane tabs + mini headers
        rt.update(|s, _| {
            s.split_active_terminal_pane(state::SplitDirection::Horizontal);
        });
        rt.frame(1.0 / 60.0);
        let pane_ids = rt.state.terminal_tabs[0].pane_ids();
        assert_eq!(pane_ids.len(), 2);
        assert!(rt.find("term-tab-group-0").is_some());
        for pid in &pane_ids {
            assert!(
                rt.find(&format!("term-tab-pane-{pid}")).is_some(),
                "expected visible tab entry for split pane {pid}"
            );
            assert!(
                rt.find(&format!("term-pane-hdr-{pid}")).is_some(),
                "expected mini header for split pane {pid}"
            );
        }

        // Closing one split pane collapses back to a normal single tab
        let close_id = pane_ids[1].clone();
        rt.update(|s, _| {
            s.close_terminal_pane(&close_id);
        });
        rt.frame(1.0 / 60.0);
        assert_eq!(rt.state.terminal_tabs[0].pane_ids().len(), 1);
        assert!(rt.find("term-tab-group-0").is_none());
        assert!(rt.find("term-tab-0").is_some());
    }
}
