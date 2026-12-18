use crate::components::icons::{icon, Icon};
use crate::components::{badge_pill, with_shadow};
use crate::state::{c, ActiveView, ForgeAppState, ModalKind, SettingsTab, ToolsModalTab};
use forge_theme::ForgeTokens;
use rune::tok::type_;
use rune::{col, el, row, text, text_input, Cursor, El, ScrollSpec};

struct PaletteEntry {
    id: &'static str,
    category: &'static str,
    label: String,
    shortcut: &'static str,
}

fn build_palette_entries(s: &ForgeAppState) -> Vec<PaletteEntry> {
    vec![
        PaletteEntry { id: "view_changes", category: "View", label: s.i18n.t(s.locale, "app.tabChanges").into(), shortcut: "" },
        PaletteEntry { id: "view_history", category: "View", label: s.i18n.t(s.locale, "app.tabHistory").into(), shortcut: "" },
        PaletteEntry { id: "fetch", category: "Git", label: s.i18n.t(s.locale, "app.fetch").into(), shortcut: "" },
        PaletteEntry { id: "pull", category: "Git", label: s.i18n.t(s.locale, "app.pull").into(), shortcut: "" },
        PaletteEntry { id: "push", category: "Git", label: s.i18n.t(s.locale, "app.push").into(), shortcut: "" },
        PaletteEntry { id: "stage_all", category: "Git", label: s.i18n.t(s.locale, "palette.stageAll").into(), shortcut: "" },
        PaletteEntry { id: "unstage_all", category: "Git", label: s.i18n.t(s.locale, "palette.unstageAll").into(), shortcut: "" },
        PaletteEntry { id: "branch", category: "Git", label: s.i18n.t(s.locale, "branchModal.title").into(), shortcut: "" },
        PaletteEntry { id: "compare", category: "Git", label: s.i18n.t(s.locale, "compareModal.title").into(), shortcut: "" },
        PaletteEntry { id: "stash", category: "Git", label: s.i18n.t(s.locale, "wsModal.titleStash").into(), shortcut: "" },
        PaletteEntry { id: "conflict", category: "Git", label: s.i18n.t(s.locale, "conflict.title").into(), shortcut: "" },
        PaletteEntry { id: "bisect", category: "Git", label: s.i18n.t(s.locale, "bisect.title").into(), shortcut: "" },
        PaletteEntry { id: "worktree", category: "Git", label: s.i18n.t(s.locale, "tools.worktreeTitle").into(), shortcut: "" },
        PaletteEntry { id: "tools", category: "Tools", label: s.i18n.t(s.locale, "tools.title").into(), shortcut: "" },
        PaletteEntry { id: "open_repo", category: "Repo", label: s.i18n.t(s.locale, "app.menu.openRepo").into(), shortcut: "Ctrl+O" },
        PaletteEntry { id: "ai", category: "AI", label: s.i18n.t(s.locale, "palette.askAi").into(), shortcut: "" },
        PaletteEntry { id: "settings", category: "App", label: s.i18n.t(s.locale, "app.menu.settings").into(), shortcut: "" },
        PaletteEntry { id: "skin", category: "Theme", label: format!("{}: {}", s.i18n.t(s.locale, "desktop.skin"), s.skin.label()), shortcut: "" },
        PaletteEntry { id: "theme", category: "Theme", label: s.i18n.t(s.locale, "settings.themeLabel").into(), shortcut: "" },
        PaletteEntry { id: "locale", category: "App", label: format!("{} (EN/ID)", s.i18n.t(s.locale, "settings.languageLabel")), shortcut: "" },
        PaletteEntry { id: "terminal", category: "Tools", label: s.i18n.t(s.locale, "terminal.toggleCommand").into(), shortcut: "" },
    ]
}

fn run_palette_action(s: &mut ForgeAppState, action: &str) {
    match action {
        "view_changes" => s.active_view = ActiveView::Changes,
        "view_history" => s.active_view = ActiveView::History,
        "fetch" => s.fetch_origin(),
        "pull" => s.pull_origin(),
        "push" => s.push_origin(),
        "stage_all" => s.stage_all(),
        "unstage_all" => s.unstage_all(),
        "branch" => s.active_modal = Some(ModalKind::Branch),
        "compare" => s.open_compare_modal(None, None),
        "stash" => s.active_modal = Some(ModalKind::StashPrompt),
        "conflict" => s.active_modal = Some(ModalKind::ConflictEditor),
        "bisect" => s.active_modal = Some(ModalKind::BisectWizard),
        "worktree" => s.active_modal = Some(ModalKind::Worktree),
        "tools" => s.open_tools_modal(ToolsModalTab::Reflog),
        "open_repo" => s.open_open_repo_modal(),
        "ai" => s.active_modal = Some(ModalKind::AiAssistant),
        "settings" => s.open_settings_modal(SettingsTab::Git),
        "skin" => {
            s.skin = s.skin.next();
            s.persist_prefs();
        }
        "theme" => {
            s.theme_mode = s.theme_mode.toggle();
            s.persist_prefs();
        }
        "locale" => {
            s.locale = s.locale.toggle();
            s.persist_prefs();
        }
        "terminal" => s.terminal_open = !s.terminal_open,
        _ => {}
    }
    s.command_palette_open = false;
}

pub fn command_palette_overlay(s: &ForgeAppState, t: ForgeTokens) -> El {
    let query = s.command_query_edit.text.trim().to_ascii_lowercase();
    let entries: Vec<PaletteEntry> = build_palette_entries(s)
        .into_iter()
        .filter(|e| {
            query.is_empty()
                || e.label.to_ascii_lowercase().contains(&query)
                || e.category.to_ascii_lowercase().contains(&query)
        })
        .collect();

    let count_text = if entries.len() == 1 {
        s.i18n.t(s.locale, "palette.resultsCountSingular").to_string()
    } else {
        s.i18n.t_with(s.locale, "palette.resultsCount", &[("count", &entries.len().to_string())])
    };

    let mut list = col().gap(4.0).w_full();
    if entries.is_empty() {
        list = list.child(
            el().w_full().padding(16.0).center().child(
                text(s.i18n.t(s.locale, "palette.noMatch")).font(type_::BODY).color(c(t.text_muted)),
            ),
        );
    } else {
        for (idx, item) in entries.into_iter().enumerate() {
            let action_owned = item.id.to_string();
            let highlighted = idx == s.command_palette_highlight;
            let mut r = row()
                .w_full()
                .justify_between()
                .items_center()
                .gap(8.0)
                .child(
                    row()
                        .gap(8.0)
                        .items_center()
                        .child(badge_pill(item.category, t.bg_subtle, t.text_muted, t.border_muted, t))
                        .child(text(item.label).font(type_::BODY).color(c(t.text))),
                );
            if !item.shortcut.is_empty() {
                r = r.child(badge_pill(item.shortcut, t.surface, t.text_muted, t.border, t));
            }
            list = list.child(
                el().key(format!("cmd-item-{}", item.id))
                    .w_full()
                    .px(10.0)
                    .py(8.0)
                    .radius(t.radius_sm)
                    .fill(if highlighted { c(t.bg_selected) } else { c(t.surface_elevated) })
                    .hover_fill(c(t.bg_hover))
                    .border(1.0, if highlighted { c(t.accent) } else { c(t.border_muted) })
                    .cursor(Cursor::Pointer)
                    .on_press(move |s: &mut ForgeAppState| run_palette_action(s, &action_owned))
                    .child(r),
            );
        }
    }

    let dialog = with_shadow(
        col()
            .key("command-palette")
            .w(560.0)
            .max_h(480.0)
            .padding(14.0)
            .gap(10.0)
            .radius(t.radius_lg)
            .fill(c(t.surface))
            .border(t.panel_border_width, c(t.border)),
        t,
        t.shadow_lg_offset,
    )
        .child(
            row()
                .w_full()
                .justify_between()
                .items_center()
                .child(
                    row()
                        .gap(8.0)
                        .items_center()
                        .child(icon(Icon::Search, 14.0, t.text_accent))
                        .child(text(s.i18n.t(s.locale, "palette.title")).font(type_::TITLE).color(c(t.text))),
                )
                .child(
                    el().key("close-command-palette")
                        .px(8.0)
                        .py(4.0)
                        .radius(t.radius_sm)
                        .fill(c(t.surface_elevated))
                        .hover_fill(c(t.bg_subtle))
                        .border(t.control_border_width, c(t.border))
                        .cursor(Cursor::Pointer)
                        .on_press(|s: &mut ForgeAppState| s.command_palette_open = false)
                        .child(text("Esc").font(type_::LABEL).color(c(t.text))),
                ),
        )
        .child(
            el().w_full()
                .padding(8.0)
                .radius(t.radius_sm)
                .fill(c(t.bg_input))
                .border(t.control_border_width, c(t.border))
                .child(
                    text_input(&s.command_query_edit, rune::TextStyle::new(13.0, 400.0))
                        .key("cmd-palette-search")
                        .single_line()
                        .placeholder(s.i18n.t(s.locale, "palette.placeholder"), c(t.text_muted))
                        .on_edit(|s: &mut ForgeAppState| &mut s.command_query_edit),
                ),
        )
        .child(
            col()
                .w_full()
                .max_h(310.0)
                .scroll(ScrollSpec::default())
                .child(list),
        )
        .child(
            row()
                .w_full()
                .justify_between()
                .items_center()
                .pt(6.0)
                .border_sides([1.0, 0.0, 0.0, 0.0], c(t.border_muted))
                .child(text(s.i18n.t(s.locale, "palette.footerHints")).font(type_::LABEL).color(c(t.text_muted)))
                .child(text(count_text).font(type_::LABEL).color(c(t.text_muted))),
        );

    el().key("command-palette-overlay")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .center()
        .on_escape(|s: &mut ForgeAppState, _tx| s.command_palette_open = false)
        .child(
            el().key("command-palette-backdrop")
                .absolute(0.0, 0.0)
                .w_full()
                .h_full()
                .fill(c(t.bg_overlay))
                .on_press(|s: &mut ForgeAppState| s.command_palette_open = false),
        )
        .child(dialog)
}
