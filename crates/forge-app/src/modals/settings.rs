use crate::components::icons::Icon;
use crate::components::modal::modal_frame;
use crate::components::{badge_pill, checkbox_row, control_btn, control_btn_icon, forge_multiline_input, forge_text_input, input_box, multiline_input_box, primary_btn, secondary_btn, with_shadow};
use crate::state::{c, ForgeAppState, SettingsTab};
use crate::utils::set_text_edit;
use forge_core::ai::AiProviderKind;
use forge_i18n::Locale;
use forge_theme::{ForgeTokens, Skin, ThemeMode};
use rune::tok::type_;
use rune::{col, el, row, text, Cursor, El, ScrollSpec};

pub fn settings_modal(s: &ForgeAppState, t: ForgeTokens) -> El {
    let stack = s.window_size[0] < 720.0;
    let nav = if stack {
        row()
            .w_full()
            .flex_wrap()
            .gap(4.0)
            .pb(8.0)
            .border_sides([0.0, 0.0, t.panel_border_width, 0.0], c(t.border_muted))
            .child(
                control_btn_icon("settings-tab-git", Icon::Branch, s.i18n.t(s.locale, "wsModal.settings.tabGit"), s.settings_tab == SettingsTab::Git, t)
                    .on_press(|s: &mut ForgeAppState| s.settings_tab = SettingsTab::Git),
            )
            .child(
                control_btn_icon("settings-tab-appearance", Icon::Palette, s.i18n.t(s.locale, "wsModal.settings.tabAppearance"), s.settings_tab == SettingsTab::Appearance, t)
                    .on_press(|s: &mut ForgeAppState| s.settings_tab = SettingsTab::Appearance),
            )
            .child(
                control_btn_icon("settings-tab-safety", Icon::Shield, s.i18n.t(s.locale, "wsModal.settings.tabSafety"), s.settings_tab == SettingsTab::Safety, t)
                    .on_press(|s: &mut ForgeAppState| s.settings_tab = SettingsTab::Safety),
            )
            .child(
                control_btn_icon("settings-tab-updates", Icon::Download, s.i18n.t(s.locale, "wsModal.settings.tabUpdates"), s.settings_tab == SettingsTab::Updates, t)
                    .on_press(|s: &mut ForgeAppState| s.settings_tab = SettingsTab::Updates),
            )
            .child(
                control_btn_icon("settings-tab-ai", Icon::Sparkles, s.i18n.t(s.locale, "wsModal.settings.tabAi"), s.settings_tab == SettingsTab::Ai, t)
                    .on_press(|s: &mut ForgeAppState| s.settings_tab = SettingsTab::Ai),
            )
            .child(
                control_btn_icon("settings-tab-terminal", Icon::Terminal, s.i18n.t(s.locale, "wsModal.settings.tabTerminal"), s.settings_tab == SettingsTab::Terminal, t)
                    .on_press(|s: &mut ForgeAppState| {
                        s.refresh_shell_profiles();
                        s.settings_tab = SettingsTab::Terminal;
                    }),
            )
    } else {
        col()
            .w(182.0)
            .gap(4.0)
            .pr(12.0)
            .border_sides([0.0, t.panel_border_width, 0.0, 0.0], c(t.border_muted))
            .child(
                control_btn_icon("settings-tab-git", Icon::Branch, s.i18n.t(s.locale, "wsModal.settings.tabGit"), s.settings_tab == SettingsTab::Git, t)
                    .w_full()
                    .on_press(|s: &mut ForgeAppState| s.settings_tab = SettingsTab::Git),
            )
            .child(
                control_btn_icon("settings-tab-appearance", Icon::Palette, s.i18n.t(s.locale, "wsModal.settings.tabAppearance"), s.settings_tab == SettingsTab::Appearance, t)
                    .w_full()
                    .on_press(|s: &mut ForgeAppState| s.settings_tab = SettingsTab::Appearance),
            )
            .child(
                control_btn_icon("settings-tab-safety", Icon::Shield, s.i18n.t(s.locale, "wsModal.settings.tabSafety"), s.settings_tab == SettingsTab::Safety, t)
                    .w_full()
                    .on_press(|s: &mut ForgeAppState| s.settings_tab = SettingsTab::Safety),
            )
            .child(
                control_btn_icon("settings-tab-updates", Icon::Download, s.i18n.t(s.locale, "wsModal.settings.tabUpdates"), s.settings_tab == SettingsTab::Updates, t)
                    .w_full()
                    .on_press(|s: &mut ForgeAppState| s.settings_tab = SettingsTab::Updates),
            )
            .child(
                control_btn_icon("settings-tab-ai", Icon::Sparkles, s.i18n.t(s.locale, "wsModal.settings.tabAi"), s.settings_tab == SettingsTab::Ai, t)
                    .w_full()
                    .on_press(|s: &mut ForgeAppState| s.settings_tab = SettingsTab::Ai),
            )
            .child(
                control_btn_icon("settings-tab-terminal", Icon::Terminal, s.i18n.t(s.locale, "wsModal.settings.tabTerminal"), s.settings_tab == SettingsTab::Terminal, t)
                    .w_full()
                    .on_press(|s: &mut ForgeAppState| {
                        s.refresh_shell_profiles();
                        s.settings_tab = SettingsTab::Terminal;
                    }),
            )
    };

    let mut panel = col().min_w(0.0).grow(1.0).gap(10.0).min_h(0.0).scroll(ScrollSpec::default());
    match s.settings_tab {
        SettingsTab::Git => {
            panel = panel
                .child(
                    text(s.i18n.t(s.locale, "wsModal.settings.tabGitDesc"))
                        .font(type_::LABEL)
                        .color(c(t.text_muted))
                        .w_full()
                        .min_w(0.0)
                        .wrap(),
                )
                .child(
                    row()
                        .w_full()
                        .min_w(0.0)
                        .flex_wrap()
                        .justify_between()
                        .items_center()
                        .gap(6.0)
                        .child(
                            col()
                                .grow(1.0)
                                .min_w(0.0)
                                .shrink()
                                .gap(2.0)
                                .child(text(s.i18n.t(s.locale, "wsModal.settings.localRepoSection")).font(type_::TITLE).color(c(t.text)))
                                .child(
                                    text(s.i18n.t(s.locale, "wsModal.settings.localRepoHint"))
                                        .font(type_::LABEL)
                                        .color(c(t.text_muted))
                                        .w_full()
                                        .min_w(0.0)
                                        .wrap(),
                                ),
                        )
                        .child(if s.active_account.is_some() {
                            secondary_btn("settings-sync-author", s.i18n.t(s.locale, "wsModal.auth.applyToRepoBtn"), t)
                                .on_press(|s: &mut ForgeAppState| {
                                    if let Some(acc) = &s.active_account {
                                        let name = acc.name.clone().unwrap_or_else(|| acc.login.clone());
                                        let email = acc.email.clone().unwrap_or_else(|| format!("{}@users.noreply.{}", acc.login, acc.host));
                                        set_text_edit(&mut s.settings_name_edit, &name);
                                        set_text_edit(&mut s.settings_email_edit, &email);
                                    }
                                })
                        } else {
                            el().size(1.0, 1.0)
                        }),
                )
                .child(text(s.i18n.t(s.locale, "wsModal.settings.repoNameLabel")).font(type_::LABEL).color(c(t.text_muted)))
                .child(input_box(
                    forge_text_input(
                        &s.settings_name_edit,
                        "settings-repo-name",
                        s.i18n.t(s.locale, "wsModal.settings.repoNamePlaceholder"),
                        13.0,
                        t,
                    )
                    .on_edit(|s: &mut ForgeAppState| &mut s.settings_name_edit),
                    false,
                    t,
                ))
                .child(text(s.i18n.t(s.locale, "wsModal.settings.repoEmailLabel")).font(type_::LABEL).color(c(t.text_muted)))
                .child(input_box(
                    forge_text_input(
                        &s.settings_email_edit,
                        "settings-repo-email",
                        s.i18n.t(s.locale, "wsModal.settings.repoEmailPlaceholder"),
                        13.0,
                        t,
                    )
                    .on_edit(|s: &mut ForgeAppState| &mut s.settings_email_edit),
                    false,
                    t,
                ))
                .child(if s.repo_status.is_some() {
                    let is_sha256 = s.repo_config.object_format.eq_ignore_ascii_case("sha256");
                    row()
                        .w_full()
                        .padding(8.0)
                        .justify_between()
                        .items_center()
                        .radius(t.radius_sm)
                        .fill(c(t.bg_subtle))
                        .border(1.0, c(t.border_muted))
                        .child(
                            text(s.i18n.t(s.locale, "wsModal.init.objectFormatLabel"))
                                .font(type_::LABEL)
                                .color(c(t.text_muted)),
                        )
                        .child(badge_pill(
                            if is_sha256 { "SHA-256" } else { "SHA-1" },
                            if is_sha256 { t.accent_soft } else { t.surface_elevated },
                            if is_sha256 { t.text_accent } else { t.text },
                            if is_sha256 { t.accent } else { t.border },
                            t,
                        ))
                } else {
                    el().size(1.0, 1.0)
                })
                .child(
                    col()
                        .w_full()
                        .pt(8.0)
                        .gap(2.0)
                        .border_sides([1.0, 0.0, 0.0, 0.0], c(t.border_muted))
                        .child(text(s.i18n.t(s.locale, "wsModal.settings.globalGitSection")).font(type_::TITLE).color(c(t.text)))
                        .child(
                            text(s.i18n.t(s.locale, "wsModal.settings.globalGitHint"))
                                .font(type_::LABEL)
                                .color(c(t.text_muted))
                                .w_full()
                                .min_w(0.0)
                                .wrap(),
                        ),
                )
                .child(text(s.i18n.t(s.locale, "wsModal.settings.globalNameLabel")).font(type_::LABEL).color(c(t.text_muted)))
                .child(input_box(
                    forge_text_input(
                        &s.settings_global_name_edit,
                        "settings-global-name",
                        s.i18n.t(s.locale, "wsModal.settings.globalNamePlaceholder"),
                        13.0,
                        t,
                    )
                    .on_edit(|s: &mut ForgeAppState| &mut s.settings_global_name_edit),
                    false,
                    t,
                ))
                .child(text(s.i18n.t(s.locale, "wsModal.settings.globalEmailLabel")).font(type_::LABEL).color(c(t.text_muted)))
                .child(input_box(
                    forge_text_input(
                        &s.settings_global_email_edit,
                        "settings-global-email",
                        s.i18n.t(s.locale, "wsModal.settings.globalEmailPlaceholder"),
                        13.0,
                        t,
                    )
                    .on_edit(|s: &mut ForgeAppState| &mut s.settings_global_email_edit),
                    false,
                    t,
                ))
                .child(
                    col()
                        .w_full()
                        .gap(4.0)
                        .pt(6.0)
                        .border_sides([t.panel_border_width, 0.0, 0.0, 0.0], c(t.border_muted))
                        .child(
                            checkbox_row(
                                "settings-auto-refresh-local",
                                s.i18n.t(s.locale, "wsModal.settings.autoRefreshLocal"),
                                s.prefs.auto_refresh_local,
                                t,
                                |s: &mut ForgeAppState| {
                                    s.prefs.auto_refresh_local = !s.prefs.auto_refresh_local;
                                    s.pending_auto_refresh_at = None;
                                    s.local_repo_fingerprint = crate::state::compute_local_repo_fingerprint(&s.repo_path);
                                    s.persist_prefs();
                                },
                            ),
                        )
                        .child(
                            text(s.i18n.t(s.locale, "wsModal.settings.autoRefreshLocalDesc"))
                                .font(type_::LABEL)
                                .color(c(t.text_muted))
                                .w_full()
                                .min_w(0.0)
                                .wrap(),
                        ),
                );
        }
        SettingsTab::Appearance => {
            let mut skin_grid = row().w_full().flex_wrap().gap(8.0);
            for sk in Skin::ALL {
                let active = s.skin == sk;
                let preview = ForgeTokens::for_theme(sk, s.theme_mode);
                let mut card = col()
                    .key(format!("skin-opt-{}", sk.label()))
                    .w(118.0)
                    .padding(8.0)
                    .gap(6.0)
                    .radius(preview.radius_sm)
                    .fill(c(preview.bg_panel))
                    .border(
                        if active { 2.0 } else { preview.control_border_width },
                        if active { c(t.accent) } else { c(preview.border) },
                    )
                    .cursor(Cursor::Pointer)
                    .on_press(move |s: &mut ForgeAppState| {
                        s.skin = sk;
                        s.persist_prefs();
                    })
                    .child(
                        row()
                            .w_full()
                            .gap(4.0)
                            .items_center()
                            .child(el().w(18.0).h(12.0).radius(preview.radius_sm).fill(c(preview.bg_sidebar)).border(1.0, c(preview.border)))
                            .child(el().w(18.0).h(12.0).radius(preview.radius_sm).fill(c(preview.accent)))
                            .child(el().w(18.0).h(12.0).radius(preview.radius_sm).fill(c(preview.bg_selected))),
                    )
                    .child(text(sk.label()).font(type_::LABEL).color(c(preview.text)));
                if preview.hard_shadow {
                    card = with_shadow(card, preview, preview.shadow_sm_offset);
                }
                skin_grid = skin_grid.child(card);
            }

            let mode_label = match s.theme_mode {
                ThemeMode::Dark => s.i18n.t(s.locale, "wsModal.settings.themeDark"),
                ThemeMode::Light => s.i18n.t(s.locale, "wsModal.settings.themeLight"),
            };

            let ed_cur = s.external_editor_edit.text.trim().to_string();
            let is_system_ed = ed_cur.is_empty() || ed_cur == "system";
            let matched_ed = s
                .available_editors
                .iter()
                .find(|e| e.id.eq_ignore_ascii_case(&ed_cur));
            let is_custom_ed = !is_system_ed && matched_ed.is_none();

            let mut editor_chips = row()
                .w_full()
                .flex_wrap()
                .gap(6.0)
                .child(
                    control_btn(
                        "editor-opt-system",
                        s.i18n.t(s.locale, "wsModal.settings.editorSystemShort"),
                        is_system_ed,
                        t,
                    )
                    .on_press(|s: &mut ForgeAppState| {
                        set_text_edit(&mut s.external_editor_edit, "system");
                        s.prefs.external_editor = "system".into();
                        s.persist_prefs();
                    }),
                );
            for (ei, ed) in s.available_editors.iter().enumerate() {
                let id_s = ed.id.clone();
                let active = ed.id.eq_ignore_ascii_case(&ed_cur);
                let lbl = if ed.is_installed {
                    ed.label.clone()
                } else {
                    format!("{} ({})", ed.label, s.i18n.t(s.locale, "wsModal.settings.editorStatusNotInstalled"))
                };
                editor_chips = editor_chips.child(
                    control_btn(format!("editor-chip-{ei}"), lbl, active, t).on_press(
                        move |s: &mut ForgeAppState| {
                            set_text_edit(&mut s.external_editor_edit, &id_s);
                            s.prefs.external_editor = id_s.clone();
                            s.persist_prefs();
                        },
                    ),
                );
            }
            editor_chips = editor_chips.child(
                control_btn(
                    "editor-opt-custom",
                    s.i18n.t(s.locale, "wsModal.settings.editorCustom"),
                    is_custom_ed,
                    t,
                )
                .on_press(|s: &mut ForgeAppState| {
                    if s.external_editor_edit.text.trim() == "system" {
                        set_text_edit(&mut s.external_editor_edit, "");
                    }
                }),
            );

            let mut ed_status = col()
                .w_full()
                .padding(8.0)
                .gap(4.0)
                .radius(t.radius_sm)
                .fill(c(t.bg_subtle))
                .border(1.0, c(t.border_muted));
            if is_system_ed {
                ed_status = ed_status
                    .child(
                        text(s.i18n.t(s.locale, "wsModal.settings.editorSystemDesc"))
                            .font(type_::LABEL)
                            .color(c(t.text))
                            .w_full()
                            .min_w(0.0)
                            .wrap(),
                    )
                    .child(
                        text(s.i18n.t(s.locale, "wsModal.settings.editorSystemNoteFolder"))
                            .font(type_::LABEL)
                            .color(c(t.text_muted))
                            .w_full()
                            .min_w(0.0)
                            .wrap(),
                    );
            } else if let Some(ed) = matched_ed {
                let mut badge_row = row().gap(6.0).items_center();
                badge_row = badge_row.child(badge_pill(
                    if ed.is_installed {
                        s.i18n.t(s.locale, "wsModal.settings.editorStatusInstalled")
                    } else {
                        s.i18n.t(s.locale, "wsModal.settings.editorStatusNotInstalled")
                    },
                    if ed.is_installed { t.diff_add_bg } else { t.warn_bg },
                    if ed.is_installed { t.diff_add_text } else { t.warning },
                    t.border_muted,
                    t,
                ));
                badge_row = badge_row.child(badge_pill(
                    if ed.supports_folders {
                        s.i18n.t(s.locale, "wsModal.settings.editorSupportsFolder")
                    } else {
                        s.i18n.t(s.locale, "wsModal.settings.editorFileOnly")
                    },
                    t.bg_panel,
                    t.text_muted,
                    t.border_muted,
                    t,
                ));
                if ed.is_cli {
                    badge_row = badge_row.child(badge_pill(
                        s.i18n.t(s.locale, "wsModal.settings.editorCliBadge"),
                        t.bg_panel,
                        t.text_accent,
                        t.border_muted,
                        t,
                    ));
                }
                ed_status = ed_status.child(badge_row);
                if ed.is_cli {
                    ed_status = ed_status.child(
                        text(s.i18n.t(s.locale, "wsModal.settings.editorCliNote"))
                            .font(type_::LABEL)
                            .color(c(t.text_muted))
                            .w_full()
                            .min_w(0.0)
                            .wrap(),
                    );
                }
                if let Some(p) = &ed.path {
                    ed_status = ed_status.child(
                        text(s.i18n.t_with(
                            s.locale,
                            "wsModal.settings.editorDetectedPath",
                            &[("path", p)],
                        ))
                        .font(type_::LABEL)
                        .color(c(t.text_muted))
                        .truncate(),
                    );
                } else if !ed.is_installed {
                    ed_status = ed_status.child(
                        text(s.i18n.t(s.locale, "wsModal.settings.editorNotInstalledHint"))
                            .font(type_::LABEL)
                            .color(c(t.warning))
                            .w_full()
                            .min_w(0.0)
                            .wrap(),
                    );
                }
            } else {
                let custom_is_cli = forge_core::system::is_cli_editor_target(&ed_cur);
                let mut custom_badges = row().gap(6.0).items_center().child(
                    text(s.i18n.t(s.locale, "wsModal.settings.editorStatusCustom"))
                        .font(type_::LABEL)
                        .color(c(t.text_accent)),
                );
                if custom_is_cli {
                    custom_badges = custom_badges.child(badge_pill(
                        s.i18n.t(s.locale, "wsModal.settings.editorCliBadge"),
                        t.bg_panel,
                        t.text_accent,
                        t.border_muted,
                        t,
                    ));
                }
                ed_status = ed_status.child(custom_badges).child(
                    text(if custom_is_cli {
                        s.i18n.t(s.locale, "wsModal.settings.editorCliNote")
                    } else {
                        s.i18n.t(s.locale, "wsModal.settings.editorCustomDesc")
                    })
                    .font(type_::LABEL)
                    .color(c(t.text_muted))
                    .w_full()
                    .min_w(0.0)
                    .wrap(),
                );
            }

            panel = panel
                .child(
                    text(s.i18n.t(s.locale, "wsModal.settings.tabAppearanceDesc"))
                        .font(type_::LABEL)
                        .color(c(t.text_muted))
                        .w_full()
                        .min_w(0.0)
                        .wrap(),
                )
                .child(text(s.i18n.t(s.locale, "wsModal.settings.languageLabel")).font(type_::LABEL).color(c(t.text)))
                .child(
                    row()
                        .gap(6.0)
                        .child(
                            control_btn("settings-lang-en-btn", "English", matches!(s.locale, Locale::En), t)
                                .on_press(|s: &mut ForgeAppState| {
                                    s.locale = Locale::En;
                                    s.persist_prefs();
                                }),
                        )
                        .child(
                            control_btn("settings-lang-id-btn", "Bahasa Indonesia", matches!(s.locale, Locale::Id), t)
                                .on_press(|s: &mut ForgeAppState| {
                                    s.locale = Locale::Id;
                                    s.persist_prefs();
                                }),
                        ),
                )
                .child(text(s.i18n.t(s.locale, "desktop.skinLabel")).font(type_::LABEL).color(c(t.text)))
                .child(skin_grid)
                .child(
                    row()
                        .w_full()
                        .flex_wrap()
                        .justify_between()
                        .items_center()
                        .pt(6.0)
                        .child(text(s.i18n.t(s.locale, "desktop.themeMode")).font(type_::BODY).color(c(t.text)))
                        .child(
                            row()
                                .gap(6.0)
                                .child(
                                    secondary_btn("settings-skin-btn", s.skin.label(), t)
                                        .on_press(|s: &mut ForgeAppState| {
                                            s.skin = s.skin.next();
                                            s.persist_prefs();
                                        }),
                                )
                                .child(
                                    secondary_btn("settings-theme-mode-btn", mode_label, t)
                                        .on_press(|s: &mut ForgeAppState| {
                                            s.theme_mode = s.theme_mode.toggle();
                                            s.persist_prefs();
                                        }),
                                ),
                        ),
                )
                .child(
                    el().w_full().pt(8.0).border_sides([1.0, 0.0, 0.0, 0.0], c(t.border_muted)).child(
                        text(s.i18n.t(s.locale, "wsModal.settings.externalEditorSection"))
                            .font(type_::TITLE)
                            .color(c(t.text)),
                    ),
                )
                .child(editor_chips)
                .child(ed_status)
                .child(
                    row()
                        .w_full()
                        .gap(6.0)
                        .items_center()
                        .child(
                            input_box(
                                forge_text_input(
                                    &s.external_editor_edit,
                                    "settings-external-editor",
                                    s.i18n.t(s.locale, "wsModal.settings.customEditorPlaceholder"),
                                    12.0,
                                    t,
                                )
                                .on_edit(|s: &mut ForgeAppState| &mut s.external_editor_edit),
                                false,
                                t,
                            )
                            .grow(1.0),
                        )
                        .child(
                            secondary_btn(
                                "settings-editor-rescan",
                                s.i18n.t(s.locale, "common.refresh"),
                                t,
                            )
                            .on_press(|s: &mut ForgeAppState| s.detect_editors_async()),
                        ),
                );
        }
        SettingsTab::Safety => {
            panel = panel
                .child(
                    text(s.i18n.t(s.locale, "wsModal.settings.tabSafetyDesc"))
                        .font(type_::LABEL)
                        .color(c(t.text_muted))
                        .w_full()
                        .min_w(0.0)
                        .wrap(),
                )
                .child(text(s.i18n.t(s.locale, "wsModal.settings.safetySection")).font(type_::TITLE).color(c(t.text)))
                .child(checkbox_row(
                    "safety-confirm-discard",
                    s.i18n.t(s.locale, "wsModal.settings.confirmDiscardLabel"),
                    s.prefs.confirm_discard,
                    t,
                    |s| {
                        s.prefs.confirm_discard = !s.prefs.confirm_discard;
                        s.persist_prefs();
                    },
                ))
                .child(
                    text(s.i18n.t(s.locale, "wsModal.settings.confirmDiscardHint"))
                        .font(type_::LABEL)
                        .color(c(t.text_muted))
                        .w_full()
                        .min_w(0.0)
                        .wrap(),
                )
                .child(checkbox_row(
                    "safety-confirm-force",
                    s.i18n.t(s.locale, "wsModal.settings.confirmForcePushLabel"),
                    s.prefs.confirm_force_push,
                    t,
                    |s| {
                        s.prefs.confirm_force_push = !s.prefs.confirm_force_push;
                        s.persist_prefs();
                    },
                ))
                .child(
                    text(s.i18n.t(s.locale, "wsModal.settings.confirmForcePushHint"))
                        .font(type_::LABEL)
                        .color(c(t.text_muted))
                        .w_full()
                        .min_w(0.0)
                        .wrap(),
                )
                .child(checkbox_row(
                    "safety-desktop-notif",
                    s.i18n.t(s.locale, "wsModal.settings.desktopNotifLabel"),
                    s.prefs.desktop_notifications,
                    t,
                    |s| {
                        s.prefs.desktop_notifications = !s.prefs.desktop_notifications;
                        s.persist_prefs();
                    },
                ))
                .child(
                    text(s.i18n.t(s.locale, "wsModal.settings.desktopNotifHint"))
                        .font(type_::LABEL)
                        .color(c(t.text_muted))
                        .w_full()
                        .min_w(0.0)
                        .wrap(),
                )
                .child(
                    col()
                        .w_full()
                        .pt(8.0)
                        .gap(2.0)
                        .border_sides([1.0, 0.0, 0.0, 0.0], c(t.border_muted))
                        .child(text(s.i18n.t(s.locale, "wsModal.settings.autofetchSection")).font(type_::TITLE).color(c(t.text)))
                        .child(
                            text(s.i18n.t(s.locale, "wsModal.settings.autofetchHint"))
                                .font(type_::LABEL)
                                .color(c(t.text_muted))
                                .w_full()
                                .min_w(0.0)
                                .wrap(),
                        ),
                )
                .child(
                    row()
                        .w_full()
                        .flex_wrap()
                        .gap(6.0)
                        .items_center()
                        .child(
                            input_box(
                                forge_text_input(
                                    &s.autofetch_edit,
                                    "settings-autofetch-input",
                                    s.i18n.t(s.locale, "wsModal.settings.autofetchPlaceholder"),
                                    12.0,
                                    t,
                                )
                                .on_edit(|s: &mut ForgeAppState| &mut s.autofetch_edit),
                                false,
                                t,
                            )
                            .w(90.0),
                        )
                        .child(text(s.i18n.t(s.locale, "wsModal.settings.autofetchUnitSeconds")).font(type_::LABEL).color(c(t.text_muted)))
                        .child(control_btn("af-0", s.i18n.t(s.locale, "wsModal.settings.autofetchOff"), s.prefs.autofetch_seconds == 0, t).on_press(|s: &mut ForgeAppState| {
                            s.prefs.autofetch_seconds = 0;
                            set_text_edit(&mut s.autofetch_edit, "0");
                            s.persist_prefs();
                        }))
                        .child(control_btn("af-30", s.i18n.t(s.locale, "wsModal.settings.autofetch30s"), s.prefs.autofetch_seconds == 30, t).on_press(|s: &mut ForgeAppState| {
                            s.prefs.autofetch_seconds = 30;
                            set_text_edit(&mut s.autofetch_edit, "30");
                            s.persist_prefs();
                        }))
                        .child(control_btn("af-60", s.i18n.t(s.locale, "wsModal.settings.autofetch60s"), s.prefs.autofetch_seconds == 60, t).on_press(|s: &mut ForgeAppState| {
                            s.prefs.autofetch_seconds = 60;
                            set_text_edit(&mut s.autofetch_edit, "60");
                            s.persist_prefs();
                        }))
                        .child(control_btn("af-300", s.i18n.t(s.locale, "wsModal.settings.autofetch300s"), s.prefs.autofetch_seconds == 300, t).on_press(|s: &mut ForgeAppState| {
                            s.prefs.autofetch_seconds = 300;
                            set_text_edit(&mut s.autofetch_edit, "300");
                            s.persist_prefs();
                        }))
                        .child(control_btn("af-600", s.i18n.t(s.locale, "wsModal.settings.autofetch600s"), s.prefs.autofetch_seconds == 600, t).on_press(|s: &mut ForgeAppState| {
                            s.prefs.autofetch_seconds = 600;
                            set_text_edit(&mut s.autofetch_edit, "600");
                            s.persist_prefs();
                        })),
                );
        }
        SettingsTab::Updates => {
            use forge_core::updater::TargetPackageMode;
            let runtime_badge = s.runtime_info.as_ref().map(|rt| {
                format!("{} · {} · {}", rt.os, rt.arch, rt.install_mode)
            });
            panel = panel
                .child(
                    text(s.i18n.t(s.locale, "wsModal.settings.tabUpdatesDesc"))
                        .font(type_::LABEL)
                        .color(c(t.text_muted))
                        .w_full()
                        .min_w(0.0)
                        .wrap(),
                )
                .child(text(s.i18n.t(s.locale, "wsModal.settings.updatesSection")).font(type_::TITLE).color(c(t.text)))
                .child(
                    row()
                        .w_full()
                        .flex_wrap()
                        .justify_between()
                        .items_center()
                        .gap(8.0)
                        .child(
                            text(format!(
                                "{}: v{}",
                                s.i18n.t(s.locale, "wsModal.settings.currentVersion"),
                                env!("CARGO_PKG_VERSION")
                            ))
                            .font(type_::BODY)
                            .color(c(t.text)),
                        )
                        .child(if let Some(rb) = runtime_badge {
                            badge_pill(rb, t.bg_subtle, t.text_muted, t.border_muted, t)
                        } else {
                            el().size(1.0, 1.0)
                        }),
                )
                .child(text(s.i18n.t(s.locale, "wsModal.settings.updateChannelLabel")).font(type_::LABEL).color(c(t.text_muted)))
                .child(
                    row()
                        .w_full()
                        .flex_wrap()
                        .gap(6.0)
                        .child(
                            control_btn("upd-ch-auto", s.i18n.t(s.locale, "wsModal.settings.channelAuto"), s.update_channel == "auto", t)
                                .on_press(|s: &mut ForgeAppState| {
                                    s.update_channel = "auto".into();
                                    s.persist_prefs();
                                }),
                        )
                        .child(
                            control_btn("upd-ch-stable", s.i18n.t(s.locale, "wsModal.settings.channelStable"), s.update_channel == "stable", t)
                                .on_press(|s: &mut ForgeAppState| {
                                    s.update_channel = "stable".into();
                                    s.persist_prefs();
                                }),
                        )
                        .child(
                            control_btn("upd-ch-beta", s.i18n.t(s.locale, "wsModal.settings.channelBeta"), s.update_channel == "beta", t)
                                .on_press(|s: &mut ForgeAppState| {
                                    s.update_channel = "beta".into();
                                    s.persist_prefs();
                                }),
                        ),
                )
                .child(text(s.i18n.t(s.locale, "wsModal.settings.targetPackageModeLabel")).font(type_::LABEL).color(c(t.text_muted)))
                .child(
                    row()
                        .w_full()
                        .flex_wrap()
                        .gap(6.0)
                        .child(
                            control_btn(
                                "upd-mode-auto",
                                s.i18n.t(s.locale, "wsModal.settings.targetModeAuto"),
                                s.target_package_mode == TargetPackageMode::Auto,
                                t,
                            )
                            .on_press(|s: &mut ForgeAppState| {
                                s.target_package_mode = TargetPackageMode::Auto;
                                s.persist_prefs();
                            }),
                        )
                        .child(
                            control_btn(
                                "upd-mode-portable",
                                s.i18n.t(s.locale, "wsModal.settings.targetModePortable"),
                                s.target_package_mode == TargetPackageMode::Portable,
                                t,
                            )
                            .on_press(|s: &mut ForgeAppState| {
                                s.target_package_mode = TargetPackageMode::Portable;
                                s.persist_prefs();
                            }),
                        )
                        .child(
                            control_btn(
                                "upd-mode-installer",
                                s.i18n.t(s.locale, "wsModal.settings.targetModeInstaller"),
                                s.target_package_mode == TargetPackageMode::Installer,
                                t,
                            )
                            .on_press(|s: &mut ForgeAppState| {
                                s.target_package_mode = TargetPackageMode::Installer;
                                s.persist_prefs();
                            }),
                        ),
                )
                .child(
                    row()
                        .w_full()
                        .flex_wrap()
                        .gap(8.0)
                        .child(
                            secondary_btn(
                                "settings-check-updates",
                                if s.update_checking {
                                    s.i18n.t(s.locale, "wsModal.settings.checkingUpdatesBtn")
                                } else {
                                    s.i18n.t(s.locale, "wsModal.settings.checkUpdatesBtn")
                                },
                                t,
                            )
                            .on_press(|s: &mut ForgeAppState| s.check_updates_async()),
                        )
                        .child(
                            secondary_btn(
                                "settings-open-releases",
                                s.i18n.t(s.locale, "wsModal.settings.openReleasesBtn"),
                                t,
                            )
                            .on_press(|_: &mut ForgeAppState| {
                                let _ = crate::platform::open_external(
                                    "https://github.com/machfudn/forge-desktop/releases",
                                );
                            }),
                        ),
                );

            if let Some(info) = &s.update_info {
                let tier = if info.is_prerelease { s.i18n.t(s.locale, "uiText.tierBeta") } else { s.i18n.t(s.locale, "uiText.tierStable") };
                if info.has_update {
                    let mut upd_card = col()
                        .w_full()
                        .padding(10.0)
                        .gap(6.0)
                        .radius(t.radius_sm)
                        .fill(c(t.accent_soft))
                        .border(1.0, c(t.accent))
                        .child(
                            text(format!(
                                "{}v{} {}",
                                s.i18n.t(s.locale, "wsModal.settings.newVersionAvailablePrefix"),
                                info.latest_version,
                                s.i18n.t_with(
                                    s.locale,
                                    "wsModal.settings.newVersionAvailableSuffix",
                                    &[("tier", tier)],
                                ),
                            ))
                            .font(type_::BODY)
                            .color(c(t.text)),
                        );
                    let mut act_row = row().w_full().flex_wrap().gap(6.0);
                    if info.can_self_update {
                        act_row = act_row.child(
                            primary_btn(
                                "settings-install-update",
                                if s.update_installing {
                                    s.i18n.t(s.locale, "wsModal.settings.installingUpdateBtn")
                                } else {
                                    s.i18n.t(s.locale, "wsModal.settings.installUpdateBtn")
                                },
                                s.update_installing,
                                t,
                            )
                            .on_press(|s: &mut ForgeAppState| s.install_update_async(None)),
                        );
                    }
                    if let Some(notes) = &info.release_notes {
                        if !notes.trim().is_empty() {
                            act_row = act_row.child(
                                secondary_btn(
                                    "settings-toggle-notes",
                                    s.i18n.t_with(
                                        s.locale,
                                        "wsModal.settings.releaseNotesHeader",
                                        &[("tier", tier)],
                                    ),
                                    t,
                                )
                                .on_press(|s: &mut ForgeAppState| {
                                    s.update_show_notes = !s.update_show_notes;
                                }),
                            );
                        }
                    }
                    upd_card = upd_card.child(act_row);
                    if s.update_show_notes {
                        if let Some(notes) = &info.release_notes {
                            upd_card = upd_card.child(
                                el().w_full()
                                    .max_h(120.0)
                                    .padding(8.0)
                                    .radius(t.radius_sm)
                                    .fill(c(t.surface))
                                    .scroll(ScrollSpec::default())
                                    .child(text(notes.clone()).font(type_::LABEL).color(c(t.text_secondary))),
                            );
                        }
                    }
                    panel = panel.child(upd_card);
                } else {
                    panel = panel.child(
                        text(s.i18n.t_with(
                            s.locale,
                            "wsModal.settings.alreadyLatest",
                            &[("version", &info.current_version), ("channel", &info.channel)],
                        ))
                        .font(type_::LABEL)
                        .color(c(t.diff_add_text)),
                    );
                }
            }
            if let Some(res) = &s.update_apply_result {
                panel = panel.child(
                    el().w_full()
                        .padding(8.0)
                        .radius(t.radius_sm)
                        .fill(c(t.diff_add_bg))
                        .border(1.0, c(t.border_muted))
                        .child(text(res.message.clone()).font(type_::LABEL).color(c(t.diff_add_text))),
                );
            }
        }
        SettingsTab::Ai => {
            let key_badge = if let Some(cfg) = &s.ai_config {
                if cfg.has_api_key {
                    Some(if cfg.memory_only {
                        s.i18n.t(s.locale, "ai.keyStoredMemory")
                    } else {
                        s.i18n.t(s.locale, "ai.keyStoredKeyring")
                    })
                } else {
                    None
                }
            } else {
                None
            };
            panel = panel
                .child(
                    text(s.i18n.t(s.locale, "wsModal.settings.tabAiDesc"))
                        .font(type_::LABEL)
                        .color(c(t.text_muted))
                        .w_full()
                        .min_w(0.0)
                        .wrap(),
                )
                .child(text(s.i18n.t(s.locale, "ai.providerKindLabel")).font(type_::LABEL).color(c(t.text)))
                .child(
                    row()
                        .gap(6.0)
                        .child(
                            control_btn("ai-prov-openai", "OpenAI-Compatible", s.ai_provider_kind == AiProviderKind::OpenaiCompatible, t)
                                .on_press(|s: &mut ForgeAppState| s.ai_provider_kind = AiProviderKind::OpenaiCompatible),
                        )
                        .child(
                            control_btn("ai-prov-anthropic", "Anthropic", s.ai_provider_kind == AiProviderKind::Anthropic, t)
                                .on_press(|s: &mut ForgeAppState| s.ai_provider_kind = AiProviderKind::Anthropic),
                        ),
                )
                .child(text(s.i18n.t(s.locale, "ai.endpointLabel")).font(type_::LABEL).color(c(t.text_muted)))
                .child(input_box(
                    forge_text_input(
                        &s.ai_endpoint_edit,
                        "ai-endpoint-input",
                        s.i18n.t(s.locale, "ai.endpointPlaceholder"),
                        12.0,
                        t,
                    )
                    .on_edit(|s: &mut ForgeAppState| &mut s.ai_endpoint_edit),
                    false,
                    t,
                ))
                .child(
                    text(s.i18n.t(s.locale, "ai.endpointHint"))
                        .font(type_::LABEL)
                        .color(c(t.text_muted))
                        .w_full()
                        .min_w(0.0)
                        .wrap(),
                )
                .child(text(s.i18n.t(s.locale, "ai.modelLabel")).font(type_::LABEL).color(c(t.text_muted)))
                .child(input_box(
                    forge_text_input(
                        &s.ai_model_edit,
                        "ai-model-input",
                        s.i18n.t(s.locale, "ai.modelPlaceholder"),
                        12.0,
                        t,
                    )
                    .on_edit(|s: &mut ForgeAppState| &mut s.ai_model_edit),
                    false,
                    t,
                ))
                .child(
                    row()
                        .w_full()
                        .justify_between()
                        .items_center()
                        .child(text(s.i18n.t(s.locale, "ai.apiKeyLabel")).font(type_::LABEL).color(c(t.text_muted)))
                        .child(if let Some(kb) = key_badge {
                            badge_pill(kb, t.diff_add_bg, t.diff_add_text, t.border_muted, t)
                        } else {
                            el().size(1.0, 1.0)
                        }),
                )
                .child(
                    row()
                        .w_full()
                        .gap(6.0)
                        .items_center()
                        .child(
                            input_box(
                                forge_text_input(
                                    &s.ai_apikey_edit,
                                    "ai-apikey-input",
                                    s.i18n.t(s.locale, "ai.apiKeyKeepExisting"),
                                    12.0,
                                    t,
                                )
                                .on_edit(|s: &mut ForgeAppState| &mut s.ai_apikey_edit),
                                false,
                                t,
                            )
                            .grow(1.0),
                        )
                        .child(
                            secondary_btn(
                                "ai-key-show-btn",
                                if s.ai_show_key {
                                    s.i18n.t(s.locale, "wsModal.auth.hidePat")
                                } else {
                                    s.i18n.t(s.locale, "wsModal.auth.showPat")
                                },
                                t,
                            )
                            .on_press(|s: &mut ForgeAppState| {
                                s.ai_show_key = !s.ai_show_key;
                                s.ai_apikey_edit.set_revealed(s.ai_show_key);
                            }),
                        ),
                )
                .child(text(s.i18n.t(s.locale, "ai.systemPromptLabel")).font(type_::LABEL).color(c(t.text_muted)))
                .child(multiline_input_box(
                    forge_multiline_input(
                        &s.ai_system_prompt_edit,
                        "ai-system-prompt-input",
                        s.i18n.t(s.locale, "ai.systemPromptPlaceholder"),
                        12.0,
                        56.0,
                        t,
                    )
                    .on_edit(|s: &mut ForgeAppState| &mut s.ai_system_prompt_edit),
                    56.0,
                    140.0,
                    false,
                    t,
                ))
                .child(
                    row()
                        .w_full()
                        .flex_wrap()
                        .gap(8.0)
                        .items_center()
                        .child(
                            secondary_btn(
                                "ai-test-conn-btn",
                                if s.ai_testing {
                                    s.i18n.t(s.locale, "ai.testingBtn")
                                } else {
                                    s.i18n.t(s.locale, "ai.testConnectionBtn")
                                },
                                t,
                            )
                            .on_press(|s: &mut ForgeAppState| s.test_ai_connection_async()),
                        )
                        .child(if let Some((ok, msg)) = &s.ai_test_status {
                            text(msg.clone())
                                .font(type_::LABEL)
                                .color(if *ok { c(t.diff_add_text) } else { c(t.deleted) })
                        } else {
                            el().size(1.0, 1.0)
                        }),
                );
        }
        SettingsTab::Terminal => {
            let profiles = s.terminal_cached_profiles.clone();
            let mut profile_list = col().w_full().gap(6.0);
            for p in &profiles {
                let pid = p.id.clone();
                let pid_del = p.id.clone();
                let is_def = p.is_default;
                let mut item = row()
                    .w_full()
                    .items_center()
                    .justify_between()
                    .gap(8.0)
                    .px(10.0)
                    .py(7.0)
                    .radius(t.radius_sm)
                    .fill(if is_def { c(t.bg_selected) } else { c(t.surface_elevated) })
                    .border(1.0, if is_def { c(t.accent) } else { c(t.border_muted) })
                    .child(
                        col()
                            .min_w(0.0)
                            .grow(1.0)
                            .gap(2.0)
                            .child(
                                row()
                                    .gap(6.0)
                                    .items_center()
                                    .child(text(p.label.clone()).font(type_::BODY).color(c(t.text))),
                            )
                            .child(
                                text(p.path.clone())
                                    .font(type_::LABEL)
                                    .color(c(t.text_muted))
                                    .truncate_middle(),
                            ),
                    );
                let mut btns = row().gap(6.0).items_center();
                if !is_def {
                    btns = btns.child(
                        secondary_btn(format!("term-def-{}", p.id), "Set Default", t)
                            .on_press(move |s: &mut ForgeAppState| s.set_default_shell_profile(pid.clone())),
                    );
                } else {
                    btns = btns.child(text("Default").font(type_::LABEL).color(c(t.text_accent)));
                }
                if p.is_custom {
                    btns = btns.child(
                        secondary_btn(format!("term-del-{}", p.id), "Remove", t)
                            .on_press(move |s: &mut ForgeAppState| s.remove_custom_shell_profile(&pid_del)),
                    );
                }
                item = item.child(btns);
                profile_list = profile_list.child(item);
            }

            let cur_style = s.terminal_settings.cursor_style;
            let cursor_row = row()
                .gap(6.0)
                .items_center()
                .child(
                    control_btn("term-cursor-block", "Block", cur_style == forge_core::terminal::TerminalCursorStyle::Block, t)
                        .on_press(|s: &mut ForgeAppState| {
                            s.terminal_settings.cursor_style = forge_core::terminal::TerminalCursorStyle::Block;
                            s.persist_prefs();
                        }),
                )
                .child(
                    control_btn("term-cursor-bar", "Bar", cur_style == forge_core::terminal::TerminalCursorStyle::Bar, t)
                        .on_press(|s: &mut ForgeAppState| {
                            s.terminal_settings.cursor_style = forge_core::terminal::TerminalCursorStyle::Bar;
                            s.persist_prefs();
                        }),
                )
                .child(
                    control_btn("term-cursor-underline", "Underline", cur_style == forge_core::terminal::TerminalCursorStyle::Underline, t)
                        .on_press(|s: &mut ForgeAppState| {
                            s.terminal_settings.cursor_style = forge_core::terminal::TerminalCursorStyle::Underline;
                            s.persist_prefs();
                        }),
                );

            let (effective_font, is_auto_font) = s.active_terminal_effective_font();
            let font_badge_label = if is_auto_font {
                format!("Auto: {effective_font}")
            } else {
                format!("Override: {effective_font}")
            };
            let font_family_row = col()
                .w_full()
                .gap(6.0)
                .child(
                    row()
                        .gap(6.0)
                        .items_center()
                        .child(
                            text(font_badge_label)
                                .font(type_::LABEL)
                                .color(c(if is_auto_font { t.text_muted } else { t.text_accent })),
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
                                    &s.terminal_font_family_edit,
                                    "term-font-family-input",
                                    s.i18n.t(s.locale, "uiText.fontOverridePlaceholder"),
                                    12.0,
                                    t,
                                )
                                .on_edit(|s: &mut ForgeAppState| &mut s.terminal_font_family_edit)
                                .on_submit(|s: &mut ForgeAppState, _tx| {
                                    let val = s.terminal_font_family_edit.text.clone();
                                    s.apply_terminal_font_family_override(&val);
                                }),
                                false,
                                t,
                            )
                            .grow(1.0),
                        )
                        .child(
                            secondary_btn("term-font-apply", "Apply", t).on_press(
                                |s: &mut ForgeAppState| {
                                    let val = s.terminal_font_family_edit.text.clone();
                                    s.apply_terminal_font_family_override(&val);
                                },
                            ),
                        )
                        .child(
                            secondary_btn("term-font-auto", "Auto", t).on_press(
                                |s: &mut ForgeAppState| {
                                    s.apply_terminal_font_family_override("");
                                },
                            ),
                        ),
                );

            let font_size_row = row()
                .gap(8.0)
                .items_center()
                .child(
                    secondary_btn("term-fs-dec", "−", t).on_press(|s: &mut ForgeAppState| {
                        s.terminal_settings.font_size = (s.terminal_settings.font_size - 1.0).clamp(10.0, 22.0);
                        s.persist_prefs();
                    }),
                )
                .child(
                    text(format!("{:.0} px", s.terminal_settings.font_size))
                        .font(type_::BODY)
                        .color(c(t.text)),
                )
                .child(
                    secondary_btn("term-fs-inc", "+", t).on_press(|s: &mut ForgeAppState| {
                        s.terminal_settings.font_size = (s.terminal_settings.font_size + 1.0).clamp(10.0, 22.0);
                        s.persist_prefs();
                    }),
                );

            let scrollback_row = row()
                .gap(6.0)
                .flex_wrap()
                .items_center()
                .child(
                    control_btn("term-sb-1k", "1,000", s.terminal_settings.scrollback_lines == 1000, t)
                        .on_press(|s: &mut ForgeAppState| {
                            s.terminal_settings.scrollback_lines = 1000;
                            s.persist_prefs();
                        }),
                )
                .child(
                    control_btn("term-sb-5k", "5,000", s.terminal_settings.scrollback_lines == 5000, t)
                        .on_press(|s: &mut ForgeAppState| {
                            s.terminal_settings.scrollback_lines = 5000;
                            s.persist_prefs();
                        }),
                )
                .child(
                    control_btn("term-sb-10k", "10,000", s.terminal_settings.scrollback_lines == 10_000, t)
                        .on_press(|s: &mut ForgeAppState| {
                            s.terminal_settings.scrollback_lines = 10_000;
                            s.persist_prefs();
                        }),
                )
                .child(
                    control_btn("term-sb-50k", "50,000", s.terminal_settings.scrollback_lines == 50_000, t)
                        .on_press(|s: &mut ForgeAppState| {
                            s.terminal_settings.scrollback_lines = 50_000;
                            s.persist_prefs();
                        }),
                );

            panel = panel
                .child(
                    text(s.i18n.t(s.locale, "wsModal.settings.tabTerminalDesc"))
                        .font(type_::LABEL)
                        .color(c(t.text_muted)),
                )
                .child(text(s.i18n.t(s.locale, "uiText.shellProfiles")).font(type_::TITLE).color(c(t.text)))
                .child(profile_list)
                .child(text(s.i18n.t(s.locale, "uiText.addCustomProfile")).font(type_::TITLE).color(c(t.text)))
                .child(
                    row()
                        .w_full()
                        .gap(6.0)
                        .items_center()
                        .child(
                            input_box(
                                forge_text_input(&s.terminal_custom_label_edit, "term-custom-label", s.i18n.t(s.locale, "uiText.profileLabelPlaceholder"), 12.0, t)
                                    .on_edit(|s: &mut ForgeAppState| &mut s.terminal_custom_label_edit),
                                false,
                                t,
                            )
                            .grow(1.0),
                        )
                        .child(
                            input_box(
                                forge_text_input(&s.terminal_custom_path_edit, "term-custom-path", s.i18n.t(s.locale, "uiText.executablePathPlaceholder"), 12.0, t)
                                    .on_edit(|s: &mut ForgeAppState| &mut s.terminal_custom_path_edit),
                                false,
                                t,
                            )
                            .grow(1.5),
                        )
                        .child(
                            input_box(
                                forge_text_input(&s.terminal_custom_args_edit, "term-custom-args", s.i18n.t(s.locale, "uiText.argsPlaceholder"), 12.0, t)
                                    .on_edit(|s: &mut ForgeAppState| &mut s.terminal_custom_args_edit),
                                false,
                                t,
                            )
                            .grow(1.0),
                        )
                        .child(
                            secondary_btn("term-custom-add", "Add", t)
                                .on_press(|s: &mut ForgeAppState| s.add_custom_shell_profile()),
                        ),
                )
                .child(text(s.i18n.t(s.locale, "uiText.cursorStyle")).font(type_::TITLE).color(c(t.text)))
                .child(cursor_row)
                .child(text(s.i18n.t(s.locale, "uiText.fontFamily")).font(type_::TITLE).color(c(t.text)))
                .child(font_family_row)
                .child(text(s.i18n.t(s.locale, "uiText.fontSize")).font(type_::TITLE).color(c(t.text)))
                .child(font_size_row)
                .child(text(s.i18n.t(s.locale, "uiText.scrollbackLines")).font(type_::TITLE).color(c(t.text)))
                .child(scrollback_row);
        }
    }

    let body = if stack {
        col().w_full().min_w(0.0).h(410.0).gap(10.0).child(nav).child(panel)
    } else {
        row().w_full().min_w(0.0).h(410.0).gap(14.0).child(nav).child(panel)
    };
    modal_frame(
        "settings",
        s.i18n.t(s.locale, "wsModal.titleSettings"),
        None,
        760.0,
        610.0,
        body,
        s.modal_error.as_deref(),
        Some(s.i18n.t(s.locale, "wsModal.settings.saveAllBtn")),
        Some(Box::new(|s: &mut ForgeAppState| {
            match s.settings_tab {
                SettingsTab::Git => {
                    let name = s.settings_name_edit.text.trim().to_string();
                    let email = s.settings_email_edit.text.trim().to_string();
                    if let Err(e) = forge_core::git::set_repo_config(&s.repo_path, &name, &email) {
                        s.modal_error = Some(e);
                        return;
                    }
                    let gname = s.settings_global_name_edit.text.trim().to_string();
                    let gemail = s.settings_global_email_edit.text.trim().to_string();
                    if !gname.is_empty() || !gemail.is_empty() {
                        if let Err(e) = forge_core::git::set_global_config(&gname, &gemail) {
                            s.modal_error = Some(e);
                            return;
                        }
                    }
                }
                SettingsTab::Safety => {
                    let raw_af = s.autofetch_edit.text.trim();
                    match raw_af.parse::<u64>() {
                        Ok(secs) if secs <= 86400 => s.prefs.autofetch_seconds = secs,
                        _ => {
                            s.modal_error = Some(s.i18n.t(s.locale, "wsModal.settings.autofetchInvalid").into());
                            return;
                        }
                    }
                }
                SettingsTab::Ai => {
                    if let Err(e) = s.save_ai_settings() {
                        s.modal_error = Some(e);
                        return;
                    }
                }
                _ => {}
            }
            s.persist_prefs();
            s.active_modal = None;
            let msg = s.i18n.t(s.locale, "app.status.settingsSaved").to_string();
            s.set_status(msg, false);
        })),
        Some(s.i18n.t(s.locale, "common.close")),
        t,
    )
}
