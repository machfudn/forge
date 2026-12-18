use crate::components::with_shadow;
use crate::state::{c, AnchorRect, DropdownId, ForgeAppState, ModalKind, SettingsTab, ToolsModalTab, WorkspaceModalTab};
use crate::utils::set_text_edit;
use forge_theme::ForgeTokens;
use rune::tok::type_;
use rune::{col, el, row, text, text_input, El, ScrollSpec};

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
    let arrow = if is_open { "▲" } else { "▼" };
    let mut trigger = el()
        .key(key.into())
        .px(10.0)
        .py(6.0)
        .radius(t.radius_sm)
        .fill(if is_open { c(t.bg_selected) } else { c(t.surface_elevated) })
        .border(t.control_border_width, if is_open { c(t.accent) } else { c(t.border) })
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

    if t.hard_shadow && is_open {
        trigger = with_shadow(trigger, t, t.shadow_sm_offset);
    }

    trigger.child(
        row()
            .gap(8.0)
            .items_center()
            .justify_between()
            .child(text(label.to_string()).font(type_::BODY).color(c(t.text)))
            .child(text(arrow).font(type_::LABEL).color(c(t.text_muted))),
    )
}

fn clamp_menu_pos(anchor: AnchorRect, menu_w: f32, menu_h: f32, win: [f32; 2]) -> (f32, f32) {
    let mut x = anchor.x;
    let mut y = anchor.y + anchor.h + 4.0;
    if x + menu_w > win[0] - 8.0 {
        x = (win[0] - menu_w - 8.0).max(8.0);
    }
    if y + menu_h > win[1] - 8.0 {
        y = (anchor.y - menu_h - 4.0).max(8.0);
    }
    (x.max(8.0), y.max(8.0))
}

fn popover_item(
    key: impl Into<String>,
    label: &str,
    hint: Option<&str>,
    danger: bool,
    t: ForgeTokens,
    on_press: impl Fn(&mut ForgeAppState) + 'static,
) -> El {
    let mut r = row()
        .w_full()
        .justify_between()
        .items_center()
        .gap(12.0)
        .child(
            text(label.to_string())
                .font(type_::BODY)
                .color(if danger { c(t.deleted) } else { c(t.text) }),
        );
    if let Some(h) = hint {
        r = r.child(text(h.to_string()).font(type_::LABEL).color(c(t.text_muted)));
    }
    el().key(key.into())
        .w_full()
        .px(8.0)
        .py(6.0)
        .radius(t.radius_sm)
        .fill(c(t.surface_elevated))
        .on_press(on_press)
        .child(r)
}

/// Top-layer floating overlay rendering the currently open anchored dropdown or popover.
pub fn floating_dropdown_overlay(s: &ForgeAppState, t: ForgeTokens) -> Option<El> {
    let id = s.open_dropdown?;
    let anchor = s.dropdown_anchors.get(&id).copied().unwrap_or(AnchorRect {
        x: 24.0,
        y: 80.0,
        w: 180.0,
        h: 32.0,
    });

    let (menu_w, menu_h, panel) = match id {
        DropdownId::SyncMenu => {
            let p = with_shadow(
                col()
                    .key("sync-popover-menu")
                    .w(260.0)
                    .padding(6.0)
                    .gap(4.0)
                    .radius(t.radius_md)
                    .fill(c(t.surface_elevated))
                    .border(t.panel_border_width, c(t.border)),
                t,
                t.shadow_md_offset,
            )
                .on_press(|_s: &mut ForgeAppState| {})
                .child(popover_item(
                    "sync-manage-remotes",
                    s.i18n.t(s.locale, "app.manageRemotesMenu"),
                    Some(&format!("{} remote(s)", s.remotes.len())),
                    false,
                    t,
                    |s: &mut ForgeAppState| {
                        s.open_dropdown = None;
                        s.sync_popover_open = false;
                        s.workspace_tab = WorkspaceModalTab::Remotes;
                        s.active_modal = Some(ModalKind::Workspace);
                    },
                ))
                .child(popover_item(
                    "sync-fetch-item",
                    "Fetch origin",
                    Some("git fetch"),
                    false,
                    t,
                    |s: &mut ForgeAppState| {
                        s.open_dropdown = None;
                        s.sync_popover_open = false;
                        s.fetch_origin();
                    },
                ))
                .child(popover_item(
                    "sync-pull-rebase-item",
                    s.i18n.t(s.locale, "app.pullRebaseMenu"),
                    Some("fetch + rebase"),
                    false,
                    t,
                    |s: &mut ForgeAppState| {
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
                    t,
                    |s: &mut ForgeAppState| {
                        s.open_dropdown = None;
                        s.sync_popover_open = false;
                        s.force_push_lease();
                    },
                ));
            (260.0, 180.0, p)
        }
        DropdownId::ToolsMenu => {
            let p = with_shadow(
                col()
                    .key("tools-popover-menu")
                    .w(260.0)
                    .padding(6.0)
                    .gap(4.0)
                    .radius(t.radius_md)
                    .fill(c(t.surface_elevated))
                    .border(t.panel_border_width, c(t.border)),
                t,
                t.shadow_md_offset,
            )
                .on_press(|_s: &mut ForgeAppState| {})
                .child(popover_item(
                    "menu-open-repo",
                    s.i18n.t(s.locale, "app.menu.openRepo"),
                    Some("Ctrl+O"),
                    false,
                    t,
                    |s| {
                        s.open_dropdown = None;
                        s.workspace_tab = WorkspaceModalTab::Open;
                        s.active_modal = Some(ModalKind::Workspace);
                    },
                ))
                .child(popover_item(
                    "menu-clone-repo",
                    s.i18n.t(s.locale, "app.menu.cloneUrl"),
                    None,
                    false,
                    t,
                    |s| {
                        s.open_dropdown = None;
                        s.workspace_tab = WorkspaceModalTab::Clone;
                        s.active_modal = Some(ModalKind::Workspace);
                    },
                ))
                .child(popover_item(
                    "menu-init-repo",
                    s.i18n.t(s.locale, "app.menu.initRepo"),
                    None,
                    false,
                    t,
                    |s| {
                        s.open_dropdown = None;
                        s.workspace_tab = WorkspaceModalTab::Init;
                        s.active_modal = Some(ModalKind::Workspace);
                    },
                ))
                .child(popover_item(
                    "menu-ws-tools",
                    s.i18n.t(s.locale, "wsTools.menuLabel"),
                    None,
                    false,
                    t,
                    |s| {
                        s.open_tools_modal(ToolsModalTab::Reflog);
                    },
                ))
                .child(popover_item(
                    "menu-bisect",
                    s.i18n.t(s.locale, "bisect.toolsMenu"),
                    None,
                    false,
                    t,
                    |s| {
                        s.open_dropdown = None;
                        s.active_modal = Some(ModalKind::BisectWizard);
                    },
                ))
                .child(popover_item(
                    "menu-diagnostics",
                    s.i18n.t(s.locale, "app.menu.diagnostics"),
                    None,
                    false,
                    t,
                    |s: &mut ForgeAppState| {
                        s.open_dropdown = None;
                        s.diagnostics = Some(forge_core::diagnostics::generate_report(Some(&s.repo_path)));
                        s.workspace_tab = WorkspaceModalTab::Diagnostics;
                        s.active_modal = Some(ModalKind::Workspace);
                    },
                ))
                .child(popover_item(
                    "menu-logs",
                    s.i18n.t(s.locale, "app.menu.appLogs"),
                    Some(&format!("{}", s.error_logs.len())),
                    false,
                    t,
                    |s| {
                        s.open_dropdown = None;
                        s.workspace_tab = WorkspaceModalTab::Logs;
                        s.active_modal = Some(ModalKind::Workspace);
                    },
                ))
                .child(popover_item(
                    "menu-settings",
                    s.i18n.t(s.locale, "app.menu.settings"),
                    None,
                    false,
                    t,
                    |s| {
                        s.open_settings_modal(SettingsTab::Git);
                    },
                ));
            (260.0, 310.0, p)
        }
        DropdownId::WorkspaceSettings => {
            let p = with_shadow(
                col()
                    .key("workspace-settings-popover")
                    .w(280.0)
                    .padding(10.0)
                    .gap(8.0)
                    .radius(t.radius_md)
                    .fill(c(t.surface_elevated))
                    .border(t.panel_border_width, c(t.border)),
                t,
                t.shadow_md_offset,
            )
                .on_press(|_s: &mut ForgeAppState| {})
                .child(text(s.i18n.t(s.locale, "workspaceSettings.title")).font(type_::TITLE).color(c(t.text)))
                .child(popover_item(
                    "ws-swap-lr",
                    if s.panel_order_reversed {
                        s.i18n.t(s.locale, "workspaceSettings.layoutGroupLeft")
                    } else {
                        s.i18n.t(s.locale, "workspaceSettings.layoutGroupRight")
                    },
                    None,
                    false,
                    t,
                    |s| {
                        s.panel_order_reversed = !s.panel_order_reversed;
                        s.persist_prefs();
                    },
                ))
                .child(popover_item(
                    "ws-swap-tb",
                    if s.workspace_commit_above_files {
                        s.i18n.t(s.locale, "workspaceSettings.fileAboveCommit")
                    } else {
                        s.i18n.t(s.locale, "workspaceSettings.commitAboveFile")
                    },
                    None,
                    false,
                    t,
                    |s| {
                        s.workspace_commit_above_files = !s.workspace_commit_above_files;
                        s.persist_prefs();
                    },
                ))
                .child(popover_item(
                    "ws-reset",
                    s.i18n.t(s.locale, "workspaceSettings.reset"),
                    None,
                    false,
                    t,
                    |s| {
                        s.panel_order_reversed = false;
                        s.workspace_commit_above_files = false;
                        s.show_file_panel = true;
                        s.show_commit_panel = true;
                        s.show_diff_panel = true;
                        s.persist_prefs();
                        s.open_dropdown = None;
                    },
                ));
            (280.0, 200.0, p)
        }
        DropdownId::HistoryBranchFilter => {
            let query = s.dropdown_search_edit.text.trim().to_ascii_lowercase();
            let mut list = col().gap(3.0).w_full();
            list = list.child(popover_item(
                "hb-all",
                s.i18n.t(s.locale, "history.branchFilterAll"),
                if s.history_all_branches { Some("✓") } else { None },
                false,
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
                list = list.child(popover_item(
                    format!("hb-item-{idx}"),
                    &b.name,
                    Some(if selected { "✓" } else { hint }),
                    false,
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
            let p = with_shadow(
                col()
                    .key("history-branch-filter-popover")
                    .w(280.0)
                    .max_h(320.0)
                    .padding(8.0)
                    .gap(6.0)
                    .radius(t.radius_md)
                    .fill(c(t.surface_elevated))
                    .border(t.panel_border_width, c(t.border)),
                t,
                t.shadow_md_offset,
            )
                .on_press(|_s: &mut ForgeAppState| {})
                .child(
                    text_input(&s.dropdown_search_edit, rune::TextStyle::new(12.0, 400.0))
                        .key("hb-search-input")
                        .single_line()
                        .placeholder(s.i18n.t(s.locale, "history.branchFilterSearch"), c(t.text_muted))
                        .on_edit(|s: &mut ForgeAppState| &mut s.dropdown_search_edit),
                )
                .child(col().w_full().max_h(240.0).scroll(ScrollSpec::default()).child(list));
            (280.0, 320.0, p)
        }
        DropdownId::HistoryTagFilter => {
            let query = s.dropdown_search_edit.text.trim().to_ascii_lowercase();
            let mut list = col().gap(3.0).w_full();
            if s.history_selected_tag.is_some() {
                list = list.child(popover_item(
                    "ht-clear",
                    s.i18n.t(s.locale, "history.clearTagFilter"),
                    None,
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
                list = list.child(popover_item(
                    format!("ht-item-{idx}"),
                    tag,
                    if active { Some("✓") } else { None },
                    false,
                    t,
                    move |s: &mut ForgeAppState| {
                        s.history_selected_tag = Some(tag_name.clone());
                        s.open_dropdown = None;
                    },
                ));
            }
            let p = with_shadow(
                col()
                    .key("history-tag-filter-popover")
                    .w(240.0)
                    .max_h(280.0)
                    .padding(8.0)
                    .gap(6.0)
                    .radius(t.radius_md)
                    .fill(c(t.surface_elevated))
                    .border(t.panel_border_width, c(t.border)),
                t,
                t.shadow_md_offset,
            )
                .on_press(|_s: &mut ForgeAppState| {})
                .child(
                    text_input(&s.dropdown_search_edit, rune::TextStyle::new(12.0, 400.0))
                        .key("ht-search-input")
                        .single_line()
                        .placeholder(s.i18n.t(s.locale, "history.tagSearchPlaceholder"), c(t.text_muted))
                        .on_edit(|s: &mut ForgeAppState| &mut s.dropdown_search_edit),
                )
                .child(col().w_full().max_h(200.0).scroll(ScrollSpec::default()).child(list));
            (240.0, 280.0, p)
        }
        DropdownId::HistoryColSettings => {
            let p = with_shadow(
                col()
                    .key("history-col-settings-popover")
                    .w(240.0)
                    .padding(8.0)
                    .gap(4.0)
                    .radius(t.radius_md)
                    .fill(c(t.surface_elevated))
                    .border(t.panel_border_width, c(t.border)),
                t,
                t.shadow_md_offset,
            )
                .on_press(|_s: &mut ForgeAppState| {})
                .child(text(s.i18n.t(s.locale, "history.columnVisibility")).font(type_::LABEL).color(c(t.text_muted)))
                .child(popover_item("hc-changes", s.i18n.t(s.locale, "history.colChanges"), Some(if s.history_show_changes { "✓" } else { " " }), false, t, |s| s.history_show_changes = !s.history_show_changes))
                .child(popover_item("hc-author", s.i18n.t(s.locale, "history.colAuthor"), Some(if s.history_show_author { "✓" } else { " " }), false, t, |s| s.history_show_author = !s.history_show_author))
                .child(popover_item("hc-sha", s.i18n.t(s.locale, "history.colSha"), Some(if s.history_show_sha { "✓" } else { " " }), false, t, |s| s.history_show_sha = !s.history_show_sha))
                .child(popover_item("hc-date", s.i18n.t(s.locale, "history.colDateTime"), Some(if s.history_show_date { "✓" } else { " " }), false, t, |s| s.history_show_date = !s.history_show_date))
                .child(popover_item("hc-density", s.i18n.t(s.locale, "history.rowDensity"), Some(s.row_density.label()), false, t, |s| s.row_density = s.row_density.next()))
                .child(popover_item("hc-datefmt", s.i18n.t(s.locale, "history.dateFormat"), Some(if s.history_date_relative { s.i18n.t(s.locale, "history.dateRelative") } else { s.i18n.t(s.locale, "history.dateAbsolute") }), false, t, |s| s.history_date_relative = !s.history_date_relative));
            (240.0, 260.0, p)
        }
        DropdownId::CompareBase | DropdownId::CompareTarget => {
            let is_base = id == DropdownId::CompareBase;
            let query = s.dropdown_search_edit.text.trim().to_ascii_lowercase();
            let mut list = col().gap(3.0).w_full();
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
                list = list.child(popover_item(
                    format!("cmp-ref-{idx}"),
                    &ref_name,
                    Some(if active { "✓" } else { kind }),
                    false,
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
            let p = with_shadow(
                col()
                    .key("compare-ref-popover")
                    .w(260.0)
                    .max_h(280.0)
                    .padding(8.0)
                    .gap(6.0)
                    .radius(t.radius_md)
                    .fill(c(t.surface_elevated))
                    .border(t.panel_border_width, c(t.border)),
                t,
                t.shadow_md_offset,
            )
                .on_press(|_s: &mut ForgeAppState| {})
                .child(
                    text_input(&s.dropdown_search_edit, rune::TextStyle::new(12.0, 400.0))
                        .key("cmp-ref-search")
                        .single_line()
                        .placeholder(s.i18n.t(s.locale, "compareModal.searchRefPlaceholder"), c(t.text_muted))
                        .on_edit(|s: &mut ForgeAppState| &mut s.dropdown_search_edit),
                )
                .child(col().w_full().max_h(200.0).scroll(ScrollSpec::default()).child(list));
            (260.0, 280.0, p)
        }
        DropdownId::PullMessageBranch => {
            let mut list = col().gap(3.0).w_full();
            for (idx, b) in s.branches.iter().enumerate() {
                let b_owned = b.clone();
                let active = s.modal_input_1 == b_owned;
                list = list.child(popover_item(
                    format!("pm-branch-{idx}"),
                    b,
                    if active { Some("✓") } else { None },
                    false,
                    t,
                    move |s: &mut ForgeAppState| {
                        s.modal_input_1 = b_owned.clone();
                        set_text_edit(&mut s.modal_input_1_edit, &b_owned);
                        s.open_dropdown = None;
                    },
                ));
            }
            let p = with_shadow(
                col()
                    .key("pull-msg-branch-popover")
                    .w(240.0)
                    .max_h(240.0)
                    .padding(8.0)
                    .radius(t.radius_md)
                    .fill(c(t.surface_elevated))
                    .border(t.panel_border_width, c(t.border)),
                t,
                t.shadow_md_offset,
            )
                .scroll(ScrollSpec::default())
                .on_press(|_s: &mut ForgeAppState| {})
                .child(list);
            (240.0, 240.0, p)
        }
        DropdownId::ConventionalType => {
            let mut list = col().gap(3.0).w_full();
            for ty in ["feat", "fix", "docs", "style", "refactor", "perf", "test", "build", "ci", "chore"] {
                let ty_s = ty.to_string();
                let active = s.conventional_type == ty_s;
                list = list.child(popover_item(
                    format!("conv-ty-{ty}"),
                    ty,
                    if active { Some("✓") } else { None },
                    false,
                    t,
                    move |s| {
                        s.conventional_type = ty_s.clone();
                        s.open_dropdown = None;
                    },
                ));
            }
            let p = with_shadow(
                col()
                    .key("conv-type-popover")
                    .w(180.0)
                    .padding(6.0)
                    .radius(t.radius_md)
                    .fill(c(t.surface_elevated))
                    .border(t.panel_border_width, c(t.border)),
                t,
                t.shadow_md_offset,
            )
                .on_press(|_s: &mut ForgeAppState| {})
                .child(list);
            (180.0, 280.0, p)
        }
        DropdownId::EmojiPicker => {
            let emojis = [
                ("✨", "sparkles — New feature"),
                ("🐛", "bug — Bug fix"),
                ("📝", "memo — Documentation"),
                ("🎨", "art — Formatting / UI"),
                ("♻️", "recycle — Refactor"),
                ("⚡", "zap — Performance"),
                ("🔧", "wrench — Tooling"),
                ("🚀", "rocket — Release / deploy"),
            ];
            let mut list = col().gap(3.0).w_full();
            for (i, (em, desc)) in emojis.iter().enumerate() {
                let em_s = em.to_string();
                list = list.child(popover_item(
                    format!("emoji-opt-{i}"),
                    &format!("{em}  {desc}"),
                    None,
                    false,
                    t,
                    move |s| {
                        let cur = s.commit_summary_edit.text.clone();
                        let updated = format!("{em_s} {cur}");
                        set_text_edit(&mut s.commit_summary_edit, &updated);
                        s.open_dropdown = None;
                    },
                ));
            }
            let p = with_shadow(
                col()
                    .key("emoji-picker-popover")
                    .w(260.0)
                    .padding(6.0)
                    .radius(t.radius_md)
                    .fill(c(t.surface_elevated))
                    .border(t.panel_border_width, c(t.border)),
                t,
                t.shadow_md_offset,
            )
                .on_press(|_s: &mut ForgeAppState| {})
                .child(list);
            (260.0, 260.0, p)
        }
        DropdownId::RepoPicker => {
            let mut list = col().gap(3.0).w_full();
            for (idx, rp) in s.prefs.recent_repos.iter().enumerate() {
                let path = rp.clone();
                let active = path == s.repo_path;
                let name = std::path::Path::new(&path)
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or(&path)
                    .to_string();
                list = list.child(popover_item(
                    format!("repo-pick-{idx}"),
                    &name,
                    if active { Some("✓") } else { None },
                    false,
                    t,
                    move |s| {
                        s.open_dropdown = None;
                        s.try_open_startup_repo(&path);
                    },
                ));
            }
            list = list.child(popover_item(
                "repo-pick-open-modal",
                s.i18n.t(s.locale, "app.menu.openRepo"),
                Some("..."),
                false,
                t,
                |s| {
                    s.open_dropdown = None;
                    s.workspace_tab = WorkspaceModalTab::Open;
                    s.active_modal = Some(ModalKind::Workspace);
                },
            ));
            let p = with_shadow(
                col()
                    .key("repo-picker-popover")
                    .w(260.0)
                    .padding(6.0)
                    .radius(t.radius_md)
                    .fill(c(t.surface_elevated))
                    .border(t.panel_border_width, c(t.border)),
                t,
                t.shadow_md_offset,
            )
                .on_press(|_s: &mut ForgeAppState| {})
                .child(list);
            (260.0, 240.0, p)
        }
        DropdownId::TerminalShell => {
            let mut list = col().gap(3.0).w_full();
            for sh in ["powershell", "bash", "cmd", "zsh"] {
                let sh_s = sh.to_string();
                let active = s.terminal_shell == sh;
                list = list.child(popover_item(
                    format!("term-sh-{sh}"),
                    sh,
                    if active { Some("✓") } else { None },
                    false,
                    t,
                    move |s| {
                        s.terminal_shell = sh_s.clone();
                        s.open_dropdown = None;
                    },
                ));
            }
            let p = with_shadow(
                col()
                    .key("terminal-shell-popover")
                    .w(180.0)
                    .padding(6.0)
                    .radius(t.radius_md)
                    .fill(c(t.surface_elevated))
                    .border(t.panel_border_width, c(t.border)),
                t,
                t.shadow_md_offset,
            )
                .on_press(|_s: &mut ForgeAppState| {})
                .child(list);
            (180.0, 150.0, p)
        }
    };

    let (x, y) = clamp_menu_pos(anchor, menu_w, menu_h, s.window_size);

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
