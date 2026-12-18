mod components;
mod modals;
mod platform;
mod state;
mod utils;
mod views;

use components::dropdown::{dropdown_trigger, floating_dropdown_overlay};
use components::{
    badge_pill, command_palette_overlay, context_menu_overlay, provider_icon, secondary_btn,
    with_shadow,
};
use modals::modal_overlay;
use rune::tok::type_;
use rune::{col, el, row, text, AppSpec, Cx, El, Key, KeyEvent};
use state::{
    c, ActiveView, DropdownId, ForgeAppState, ModalKind, SettingsTab, WorkspaceModalTab,
};
use views::{changes_view, diff_view, history_view};

pub fn view(s: &ForgeAppState, _cx: &mut Cx<ForgeAppState>) -> El {
    let t = s.tokens();

    let branch_sync_badge = if !s.ahead_behind.has_remote {
        (
            s.i18n.t(s.locale, "app.branchMeta.local").to_string(),
            t.bg_subtle,
            t.text_muted,
            t.border_muted,
        )
    } else if s.behind > 0 || s.ahead > 0 {
        let mut parts = Vec::new();
        if s.behind > 0 {
            parts.push(format!("↓{}", s.behind));
        }
        if s.ahead > 0 {
            parts.push(format!("↑{}", s.ahead));
        }
        (parts.join(" "), t.warn_bg, t.warning, t.warn_border)
    } else {
        (
            s.i18n.t(s.locale, "app.branchMeta.synced").to_string(),
            t.diff_add_bg,
            t.diff_add_text,
            t.border_muted,
        )
    };

    let pull_label = if s.behind > 0 {
        format!("{} ↓{}", s.i18n.t(s.locale, "app.pull"), s.behind)
    } else {
        s.i18n.t(s.locale, "app.pull").to_string()
    };
    let push_label = if s.ahead > 0 {
        format!("{} ↑{}", s.i18n.t(s.locale, "app.push"), s.ahead)
    } else {
        s.i18n.t(s.locale, "app.push").to_string()
    };

    // Row 1: Top Header (Repo Pill + Branch Pill on left; Changes/History tabs on right)
    let top_header = row()
        .key("app-header")
        .w_full()
        .px(12.0)
        .py(8.0)
        .gap(10.0)
        .items_center()
        .justify_between()
        .fill(c(t.bg_panel))
        .border_sides([0.0, 0.0, 1.0, 0.0], c(t.border_muted))
        .child(
            row()
                .key("header-left")
                .gap(8.0)
                .items_center()
                .child(
                    with_shadow(
                        el().key("repo-picker-pill")
                            .px(10.0)
                            .py(5.0)
                            .radius(t.radius_sm)
                            .fill(c(t.surface_elevated))
                            .border(t.control_border_width, c(t.border)),
                        t,
                        t.shadow_sm_offset,
                    )
                        .on_drawn_layout(|s: &mut ForgeAppState, r| {
                            s.dropdown_anchors.insert(
                                DropdownId::RepoPicker,
                                state::AnchorRect { x: r[0], y: r[1], w: r[2], h: r[3] },
                            );
                        })
                        .on_press(|s: &mut ForgeAppState| s.toggle_dropdown(DropdownId::RepoPicker))
                        .child(
                            row()
                                .gap(6.0)
                                .items_center()
                                .child(provider_icon(&s.provider, t))
                                .child(text(s.repo_name.clone()).font(type_::TITLE).color(c(t.text)))
                                .child(text("▾").font(type_::LABEL).color(c(t.text_muted))),
                        ),
                )
                .child(
                    with_shadow(
                        el().key("branch-pill")
                            .px(10.0)
                            .py(5.0)
                            .radius(t.radius_sm)
                            .fill(c(t.surface_elevated))
                            .border(t.control_border_width, c(t.border)),
                        t,
                        t.shadow_sm_offset,
                    )
                        .on_press(|s: &mut ForgeAppState| s.active_modal = Some(ModalKind::Branch))
                        .child(
                            row()
                                .gap(6.0)
                                .items_center()
                                .child(text("⎇").font(type_::BODY).color(c(t.text_accent)))
                                .child(text(s.current_branch.clone()).font(type_::BODY).color(c(t.text)))
                                .child(badge_pill(
                                    branch_sync_badge.0,
                                    branch_sync_badge.1,
                                    branch_sync_badge.2,
                                    branch_sync_badge.3,
                                    t,
                                )),
                        ),
                ),
        )
        .child(
            with_shadow(
                row()
                    .key("header-tabs")
                    .gap(0.0)
                    .items_center()
                    .border(t.control_border_width, c(t.border)),
                t,
                t.shadow_sm_offset,
            )
                .child(nav_tab(
                    "nav-tab-changes",
                    s.i18n.t(s.locale, "app.tabChanges"),
                    Some(s.files.len()),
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
        );

    // Row 2: Svelte Action Toolbar
    let account_label = if let Some(acc) = &s.active_account {
        format!("@{}", acc.login)
    } else {
        s.i18n.t(s.locale, "app.signInGithub").to_string()
    };

    let sync_group = with_shadow(
        row()
            .key("sync-btn-group")
            .gap(0.0)
            .items_center()
            .border(t.control_border_width, c(t.border)),
        t,
        t.shadow_sm_offset,
    )
        .child(
            el().key("fetch-btn")
                .px(10.0)
                .py(5.0)
                .fill(c(t.surface_elevated))
                .border_sides([0.0, 1.0, 0.0, 0.0], c(t.border))
                .on_press(|s: &mut ForgeAppState| {
                    s.open_dropdown = None;
                    s.fetch_origin();
                })
                .child(text(s.i18n.t(s.locale, "app.fetch")).font(type_::BODY).color(c(t.text))),
        )
        .child(
            el().key("pull-btn")
                .px(10.0)
                .py(5.0)
                .fill(if s.behind > 0 { c(t.bg_selected) } else { c(t.surface_elevated) })
                .border_sides([0.0, 1.0, 0.0, 0.0], c(t.border))
                .on_press(|s: &mut ForgeAppState| {
                    s.open_dropdown = None;
                    s.pull_origin();
                })
                .child(text(pull_label).font(type_::BODY).color(if s.behind > 0 { c(t.text_accent) } else { c(t.text) })),
        )
        .child(
            el().key("push-btn")
                .px(10.0)
                .py(5.0)
                .fill(if s.ahead > 0 { c(t.bg_selected) } else { c(t.surface_elevated) })
                .border_sides([0.0, 1.0, 0.0, 0.0], c(t.border))
                .on_press(|s: &mut ForgeAppState| {
                    s.open_dropdown = None;
                    s.push_origin();
                })
                .child(text(push_label).font(type_::BODY).color(if s.ahead > 0 { c(t.text_accent) } else { c(t.text) })),
        )
        .child(
            el().key("sync-popover-toggle")
                .px(8.0)
                .py(5.0)
                .fill(if s.open_dropdown == Some(DropdownId::SyncMenu) { c(t.bg_selected) } else { c(t.surface_elevated) })
                .on_drawn_layout(|s: &mut ForgeAppState, r| {
                    s.dropdown_anchors.insert(
                        DropdownId::SyncMenu,
                        state::AnchorRect { x: r[0], y: r[1], w: r[2], h: r[3] },
                    );
                })
                .on_press(|s: &mut ForgeAppState| s.toggle_dropdown(DropdownId::SyncMenu))
                .child(text("▾").font(type_::LABEL).color(c(t.text))),
        );

    let toolbar = row()
        .key("app-toolbar")
        .w_full()
        .flex_wrap()
        .px(12.0)
        .py(6.0)
        .gap(8.0)
        .items_center()
        .justify_between()
        .fill(c(t.bg_panel))
        .border_sides([0.0, 0.0, t.panel_border_width, 0.0], c(t.border))
        .child(
            row()
                .gap(6.0)
                .items_center()
                .child(sync_group)
                .child(
                    secondary_btn("pr-btn", s.i18n.t(s.locale, "app.prIssuesBtn"), t)
                        .on_press(|s: &mut ForgeAppState| {
                            s.history_github_tab = state::HistoryGithubTab::PullRequests;
                            s.active_modal = Some(ModalKind::HistoryGithub);
                        }),
                )
                .child(
                    secondary_btn("ai-toolbar-btn", "✦ AI", t)
                        .on_press(|s: &mut ForgeAppState| {
                            s.ai_task = "custom_ask".into();
                            s.active_modal = Some(ModalKind::AiAssistant);
                        }),
                )
                .child(
                    secondary_btn("terminal-toggle-btn", ">_", t)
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
                .child(el().w(1.0).h(20.0).mx(4.0).fill(c(t.border_muted)))
                .child(
                    secondary_btn("quick-editor-btn", "<>", t)
                        .on_press(|s: &mut ForgeAppState| {
                            let _ = platform::open_external(&s.repo_path);
                        }),
                )
                .child(
                    secondary_btn("quick-folder-btn", "📁", t)
                        .on_press(|s: &mut ForgeAppState| {
                            let _ = platform::open_external(&s.repo_path);
                        }),
                )
                .child(
                    secondary_btn("quick-stash-btn", "◫", t)
                        .on_press(|s: &mut ForgeAppState| s.active_modal = Some(ModalKind::StashPrompt)),
                )
                .child(dropdown_trigger(
                    "workspace-layout-dd",
                    DropdownId::WorkspaceSettings,
                    "◧",
                    s.open_dropdown == Some(DropdownId::WorkspaceSettings),
                    t,
                    |s| s.toggle_dropdown(DropdownId::WorkspaceSettings),
                ))
                .child(
                    secondary_btn("refresh-repo-btn", "↻", t)
                        .on_press(|s: &mut ForgeAppState| {
                            s.refresh_repo();
                            s.set_status("Refreshed repository", false);
                        }),
                ),
        )
        .child(
            row()
                .gap(6.0)
                .items_center()
                .child(
                    secondary_btn("account-chip-btn", account_label, t)
                        .on_press(|s: &mut ForgeAppState| {
                            s.workspace_tab = WorkspaceModalTab::Accounts;
                            s.active_modal = Some(ModalKind::Workspace);
                        }),
                )
                .child(
                    secondary_btn("settings-btn", "⚙", t)
                        .on_press(|s: &mut ForgeAppState| s.open_settings_modal(SettingsTab::Git)),
                )
                .child(dropdown_trigger(
                    "tools-menu-dd",
                    DropdownId::ToolsMenu,
                    "···",
                    s.open_dropdown == Some(DropdownId::ToolsMenu),
                    t,
                    |s| s.toggle_dropdown(DropdownId::ToolsMenu),
                )),
        );

    let view_body = match s.active_view {
        ActiveView::Changes => changes_view(s, t),
        ActiveView::History => history_view(s, t),
        ActiveView::Diff => diff_view(s, t),
    };

    let status_dot_color = if s.status_is_error {
        c(t.deleted)
    } else {
        c(t.added)
    };

    let status_bar = row()
        .key("app-status-bar")
        .w_full()
        .px(12.0)
        .py(5.0)
        .gap(12.0)
        .items_center()
        .justify_between()
        .fill(c(t.bg_panel))
        .border_sides([t.panel_border_width, 0.0, 0.0, 0.0], c(t.border))
        .child(
            row()
                .gap(8.0)
                .items_center()
                .child(text("■").font(type_::LABEL).color(status_dot_color))
                .child(text(s.status_message.clone()).font(type_::LABEL).color(c(t.text))),
        )
        .child(
            row()
                .gap(12.0)
                .items_center()
                .child(text(s.repo_path.clone()).font(type_::LABEL).color(c(t.text_muted)))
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
                ),
        );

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
                    s.workspace_tab = WorkspaceModalTab::Open;
                    s.active_modal = Some(ModalKind::Workspace);
                    return true;
                }
            }
            false
        })
        .child(top_header)
        .child(toolbar)
        .child(workspace_col)
        .child(status_bar);

    // Floating overlays in strict z-order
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

fn nav_tab(
    key: &str,
    label: &str,
    count: Option<usize>,
    target: ActiveView,
    active: ActiveView,
    t: forge_theme::ForgeTokens,
) -> El {
    let is_active = target == active;
    let mut inner = row()
        .gap(6.0)
        .items_center()
        .child(
            text(label.to_string())
                .font(type_::BODY)
                .color(if is_active { c(t.text) } else { c(t.text_muted) }),
        );
    if let Some(cnt) = count {
        inner = inner.child(badge_pill(
            cnt.to_string(),
            if is_active { t.bg_selected } else { t.bg_subtle },
            if is_active { t.text_accent } else { t.text_muted },
            t.border_muted,
            t,
        ));
    }

    el().key(key.to_string())
        .px(12.0)
        .py(5.0)
        .fill(if is_active { c(t.bg_selected) } else { c(t.surface_elevated) })
        .on_press(move |s: &mut ForgeAppState| {
            if s.active_view != target {
                s.transitions.last_view = s.active_view;
                s.transitions.view_progress = 1.0;
                s.active_view = target;
            }
        })
        .child(inner)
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

    #[test]
    fn headless_navigation_staging_and_theme_switching() {
        let env = Env {
            system_dark: false,
            scale: 1.0,
        };
        let mut state = ForgeAppState::default();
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
        let mut rt = Runtime::new(state, view, (1280.0, 800.0), env);
        rt.frame(0.0);

        // 1. Default theme is Neobrutalism Light and no permanent left sidebar
        assert_eq!(rt.state.skin, Skin::Neobrutalism);
        assert_eq!(rt.state.theme_mode, ThemeMode::Light);
        assert!(rt.find("app-sidebar").is_none());
        assert_eq!(rt.state.active_view, ActiveView::Changes);
        assert!(rt.find("diff-viewer").is_some());
        assert!(rt.find("changes-commit-panel").is_some());

        // 2. Switch to History tab
        let (hx, hy) = rt.find("nav-tab-history").expect("nav-tab-history");
        rt.pointer_down(hx, hy);
        rt.pointer_up(hx, hy);
        rt.frame(1.0 / 60.0);
        assert_eq!(rt.state.active_view, ActiveView::History);
        assert!(rt.find("history-view").is_some());

        // 3. Open Settings modal and switch skin, theme mode, & language
        let (stx, sty) = rt.find("settings-btn").expect("settings-btn");
        rt.pointer_down(stx, sty);
        rt.pointer_up(stx, sty);
        rt.frame(1.0 / 60.0);
        assert_eq!(rt.state.active_modal, Some(state::ModalKind::Settings));

        let (apx, apy) = rt.find("settings-tab-appearance").expect("settings-tab-appearance");
        rt.pointer_down(apx, apy);
        rt.pointer_up(apx, apy);
        rt.frame(1.0 / 60.0);
        assert_eq!(
            rt.state.settings_tab,
            state::SettingsTab::Appearance,
            "clicking settings-tab-appearance did not switch tab; active_modal={:?}",
            rt.state.active_modal
        );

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
    fn headless_all_22_modals_render_and_close() {
        let env = Env {
            system_dark: false,
            scale: 1.0,
        };
        for kind in state::ModalKind::ALL {
            let mut state = ForgeAppState::default();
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
    fn headless_floating_dropdowns_context_menu_and_large_diff_guard() {
        let env = Env {
            system_dark: false,
            scale: 1.0,
        };
        let mut state = ForgeAppState::default();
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

        // Sync popover opens anchored and closes on backdrop click
        let (sx, sy) = rt.find("sync-popover-toggle").expect("sync-popover-toggle");
        rt.pointer_down(sx, sy);
        rt.pointer_up(sx, sy);
        rt.frame(1.0 / 60.0);
        assert_eq!(rt.state.open_dropdown, Some(DropdownId::SyncMenu));
        assert!(rt.find("sync-popover-menu").is_some());

        let (bx, by) = rt.find("floating-dropdown-backdrop").expect("floating-dropdown-backdrop");
        let _ = (bx, by);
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
}
