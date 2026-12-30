use crate::components::context_menu::open_diff_context_menu;
use crate::components::icons::{icon, Icon};
use crate::components::image_diff::render_image_diff;
use crate::components::{
    badge_pill, control_btn, danger_btn, forge_text_input, icon_btn, input_box, primary_btn,
    secondary_btn,
};
use crate::state::{c, DiffLineKind, DiffMode, ForgeAppState, InspectTab, ModalKind};
use crate::utils::{diff_file_badge_key, set_text_edit};
use forge_core::git::rich_diff::{detect_language, SyntaxLanguage};
use forge_theme::ForgeTokens;
use pulldown_cmark::{Event, Parser, Tag, TagEnd};
use rune::tok::type_;
use rune::{col, el, row, text, Cursor, El, PointerPress, ScrollSpec, Tx};

const LARGE_DIFF_THRESHOLD: usize = 3000;

pub(crate) fn apply_code_wrap(el: El, wrap: bool) -> El {
    if wrap {
        el.w_full().min_w(0.0).shrink().wrap().wrap_anywhere()
    } else {
        el.nowrap()
    }
}

pub(crate) fn render_syntax_line(
    content: &str,
    lang: SyntaxLanguage,
    base_fg: [f32; 4],
    diff_wrap: bool,
    t: ForgeTokens,
) -> El {
    if lang == SyntaxLanguage::PlainText || content.is_empty() || content.len() > 300 {
        return apply_code_wrap(text(content.to_string()).font(type_::BODY).color(c(base_fg)), diff_wrap);
    }
    let trimmed = content.trim_start();
    if (matches!(
        lang,
        SyntaxLanguage::Rust | SyntaxLanguage::TypeScript | SyntaxLanguage::JavaScript
    ) && trimmed.starts_with("//"))
        || (lang == SyntaxLanguage::Python && trimmed.starts_with('#'))
    {
        return apply_code_wrap(
            text(content.to_string()).font(type_::BODY).color(c(t.text_muted)),
            diff_wrap,
        );
    }

    let keywords: &[&str] = match lang {
        SyntaxLanguage::Rust => &[
            "fn", "let", "mut", "pub", "use", "mod", "struct", "enum", "impl", "match", "if",
            "else", "for", "while", "loop", "return", "self", "Self", "const", "type", "where",
            "async", "await", "crate", "true", "false",
        ],
        SyntaxLanguage::TypeScript | SyntaxLanguage::JavaScript => &[
            "function", "const", "let", "var", "import", "export", "from", "return", "if", "else",
            "for", "while", "switch", "case", "class", "interface", "type", "async", "await",
            "true", "false", "null", "undefined",
        ],
        SyntaxLanguage::Python => &[
            "def", "class", "import", "from", "return", "if", "elif", "else", "for", "while", "in",
            "not", "and", "or", "with", "as", "async", "await", "True", "False", "None",
        ],
        _ => &[],
    };

    if keywords.is_empty() {
        return apply_code_wrap(text(content.to_string()).font(type_::BODY).color(c(base_fg)), diff_wrap);
    }

    let mut spans: Vec<rune::Span> = Vec::new();
    let mut token_start: Option<usize> = None;
    let mut str_start: Option<(usize, char)> = None;

    for (byte_idx, ch) in content.char_indices() {
        if let Some((s_idx, q)) = str_start {
            if ch == q {
                let end = byte_idx + ch.len_utf8();
                spans.push(rune::Span::new(s_idx, end).color(c(t.diff_add_text)));
                str_start = None;
            }
            continue;
        }
        if ch == '"' || ch == '\'' {
            if let Some(ts) = token_start.take() {
                let tok = &content[ts..byte_idx];
                if keywords.contains(&tok) {
                    spans.push(rune::Span::new(ts, byte_idx).color(c(t.text_accent)));
                } else if tok.chars().all(|c| c.is_ascii_digit()) {
                    spans.push(rune::Span::new(ts, byte_idx).color(c(t.warning)));
                }
            }
            str_start = Some((byte_idx, ch));
            continue;
        }
        if ch.is_ascii_alphanumeric() || ch == '_' {
            if token_start.is_none() {
                token_start = Some(byte_idx);
            }
        } else if let Some(ts) = token_start.take() {
            let tok = &content[ts..byte_idx];
            if keywords.contains(&tok) {
                spans.push(rune::Span::new(ts, byte_idx).color(c(t.text_accent)));
            } else if tok.chars().all(|c| c.is_ascii_digit()) {
                spans.push(rune::Span::new(ts, byte_idx).color(c(t.warning)));
            }
        }
    }

    let end = content.len();
    if let Some((s_idx, _)) = str_start {
        if s_idx < end {
            spans.push(rune::Span::new(s_idx, end).color(c(t.diff_add_text)));
        }
    } else if let Some(ts) = token_start {
        let tok = &content[ts..end];
        if ts < end {
            if keywords.contains(&tok) {
                spans.push(rune::Span::new(ts, end).color(c(t.text_accent)));
            } else if tok.chars().all(|c| c.is_ascii_digit()) {
                spans.push(rune::Span::new(ts, end).color(c(t.warning)));
            }
        }
    }

    let mut txt = text(content.to_string()).font(type_::BODY).color(c(base_fg));
    if !spans.is_empty() {
        txt = txt.spans(spans);
    }
    apply_code_wrap(txt, diff_wrap)
}

pub fn diff_view(s: &ForgeAppState, t: ForgeTokens) -> El {
    let header_title = s
        .selected_file
        .as_deref()
        .unwrap_or_else(|| s.i18n.t(s.locale, "diff.noFileSelected"));

    let is_selected_staged = s
        .selected_file
        .as_deref()
        .and_then(|p| s.files.iter().find(|f| f.path == p))
        .is_some_and(|f| f.staged);

    let mut title_left = row()
        .min_w(0.0)
        .shrink()
        .clip_soft(0.0)
        .gap(8.0)
        .items_center()
        .grow(1.0)
        .child(
            text(header_title)
                .font(type_::TITLE)
                .color(c(t.text))
                .min_w(0.0)
                .shrink()
                .truncate_middle(),
        );

    if s.selected_file.is_some() {
        title_left = title_left
            .child(text(format!("+{}", s.diff_insertions)).font(type_::BODY).color(c(t.diff_add_text)).shrink_by(0.0))
            .child(text(format!("-{}", s.diff_deletions)).font(type_::BODY).color(c(t.diff_del_text)).shrink_by(0.0));
        if let Some(badge_key) = s.selected_file.as_deref().and_then(diff_file_badge_key) {
            title_left = title_left.child(badge_pill(
                s.i18n.t(s.locale, badge_key),
                t.warn_bg,
                t.warning,
                t.warn_border,
                t,
            ));
        }
    }

    let mut title_actions = row().gap(6.0).items_center();
    if let Some(fp) = s.selected_file.clone() {
        let fp_copy = fp.clone();
        let fp_open = fp;
        let ed_status = s.external_editor_status(true);
        let mut open_btn = icon_btn(
            "diff-open-editor-btn",
            Icon::Code,
            &ed_status.tooltip,
            false,
            !ed_status.is_ready,
            t,
        );
        if ed_status.is_ready {
            open_btn = open_btn.on_press(move |s: &mut ForgeAppState| {
                let full = std::path::Path::new(&s.repo_path).join(&fp_open);
                let ed = s.prefs.external_editor.trim().to_string();
                let ed_opt = if ed.is_empty() || ed == "system" { None } else { Some(ed.as_str()) };
                if let Err(e) = forge_core::system::open_in_editor(&full.to_string_lossy(), ed_opt) {
                    s.set_status(e, true);
                }
            });
        }
        title_actions = title_actions
            .child(
                icon_btn(
                    "diff-copy-path-btn",
                    Icon::Copy,
                    s.i18n.t(s.locale, "app.tooltip.copyFilePath"),
                    false,
                    false,
                    t,
                )
                .on_press(move |s: &mut ForgeAppState, tx: &mut Tx| {
                    tx.copy(fp_copy.clone());
                    let msg = s.i18n.t_with(s.locale, "statusMsg.copiedPath", &[("path", &fp_copy)]);
                    s.set_status(msg, false);
                }),
            )
            .child(open_btn);
    }

    let title_row = row()
        .w_full()
        .justify_between()
        .items_center()
        .gap(8.0)
        .child(title_left)
        .child(title_actions);

    let is_md = s
        .selected_file
        .as_deref()
        .is_some_and(|p| p.to_ascii_lowercase().ends_with(".md"));
    let is_svg = s
        .selected_file
        .as_deref()
        .is_some_and(|p| p.to_ascii_lowercase().ends_with(".svg"));
    let show_code_toolbar = !s.is_binary_diff && (!s.is_image_diff || (is_svg && s.svg_code_mode));

    let mut toolbar_row = row()
        .w_full()
        .flex_wrap()
        .gap(6.0)
        .items_center();

    if is_svg && !s.is_binary_diff {
        toolbar_row = toolbar_row.child(
            row()
                .gap(0.0)
                .child(
                    control_btn(
                        "diff-svg-visual",
                        s.i18n.t(s.locale, "diff.svgVisualToggle"),
                        !s.svg_code_mode,
                        t,
                    )
                    .on_press(|s: &mut ForgeAppState| s.svg_code_mode = false),
                )
                .child(
                    control_btn(
                        "diff-svg-code",
                        s.i18n.t(s.locale, "diff.svgCodeToggle"),
                        s.svg_code_mode,
                        t,
                    )
                    .on_press(|s: &mut ForgeAppState| s.svg_code_mode = true),
                ),
        );
    }

    if show_code_toolbar {
        toolbar_row = toolbar_row
            .child(
                row()
                    .gap(0.0)
                    .child(
                        control_btn(
                            "diff-mode-unified",
                            s.i18n.t(s.locale, "diff.unified"),
                            s.diff_mode == DiffMode::Unified,
                            t,
                        )
                        .on_press(|s: &mut ForgeAppState| s.diff_mode = DiffMode::Unified),
                    )
                    .child(
                        control_btn(
                            "diff-mode-split",
                            s.i18n.t(s.locale, "diff.split"),
                            s.diff_mode == DiffMode::SideBySide,
                            t,
                        )
                        .on_press(|s: &mut ForgeAppState| s.diff_mode = DiffMode::SideBySide),
                    ),
            )
            .child(
                control_btn("diff-wrap-btn", s.i18n.t(s.locale, "diff.wrap"), s.diff_wrap, t)
                    .on_press(|s: &mut ForgeAppState| s.diff_wrap = !s.diff_wrap),
            )
            .child(
                control_btn(
                    "diff-ws-btn",
                    if s.ignore_whitespace {
                        s.i18n.t(s.locale, "diff.wsIgnored")
                    } else {
                        s.i18n.t(s.locale, "diff.ignoreWs")
                    },
                    s.ignore_whitespace,
                    t,
                )
                .on_press(|s: &mut ForgeAppState| {
                    s.ignore_whitespace = !s.ignore_whitespace;
                    if let Some(p) = s.selected_file.clone() {
                        s.load_file_diff(&p);
                    }
                }),
            )
            .child(
                icon_btn(
                    "diff-search-toggle",
                    Icon::Search,
                    s.i18n.t(s.locale, "uiText.findInDiffShortcut"),
                    s.diff_search_open,
                    false,
                    t,
                )
                .on_press(|s: &mut ForgeAppState, tx: &mut Tx| {
                    s.diff_search_open = !s.diff_search_open;
                    if s.diff_search_open {
                        tx.focus_when_shown("diff-search-input", true);
                    } else {
                        set_text_edit(&mut s.diff_search_edit, "");
                        s.diff_search_match_idx = 0;
                    }
                }),
            );
    }

    toolbar_row = toolbar_row
        .child(
            secondary_btn("diff-blame-btn", s.i18n.t(s.locale, "diff.blameBtn"), t)
                .on_press(|s: &mut ForgeAppState| {
                    if let Some(fp) = s.selected_file.clone() {
                        s.open_inspect_modal(&fp, InspectTab::Blame);
                    }
                }),
        )
        .child(
            secondary_btn("diff-file-history-btn", s.i18n.t(s.locale, "diff.fileHistoryBtn"), t)
                .on_press(|s: &mut ForgeAppState| {
                    if let Some(fp) = s.selected_file.clone() {
                        s.open_inspect_modal(&fp, InspectTab::FileHistory);
                    }
                }),
        )
        .child(
            secondary_btn(
                "diff-ai-explain-btn",
                format!("✦ {}", s.i18n.t(s.locale, "ai.explainDiffBtn")),
                t,
            )
            .on_press(|s: &mut ForgeAppState| {
                s.ai_task = "explain_diff".into();
                s.active_modal = Some(ModalKind::AiAssistant);
            }),
        )
        .child(
            secondary_btn("diff-gitignore-btn", "+ .gitignore", t).on_press(
                |s: &mut ForgeAppState| {
                    if let Some(fp) = s.selected_file.clone() {
                        match forge_core::git::add_to_gitignore(&s.repo_path, &fp) {
                            Ok(_) => {
                                s.refresh_repo();
                                let msg = s.i18n.t_with(
                                    s.locale,
                                    "app.status.addedGitignore",
                                    &[("path", &fp)],
                                );
                                s.set_status(msg, false);
                            }
                            Err(e) => s.set_status(e, true),
                        }
                    }
                },
            ),
        );

    if is_md {
        toolbar_row = toolbar_row.child(
            control_btn(
                "diff-markdown-btn",
                s.i18n.t(s.locale, "diff.renderedMd"),
                s.show_rendered_markdown,
                t,
            )
            .on_press(|s: &mut ForgeAppState| {
                s.show_rendered_markdown = !s.show_rendered_markdown
            }),
        );
    }

    let mut header_block = col()
        .w_full()
        .min_w(0.0)
        .px(12.0)
        .py(8.0)
        .gap(8.0)
        .fill(c(t.bg_sidebar))
        .border_sides([0.0, 0.0, t.panel_border_width, 0.0], c(t.border))
        .child(title_row)
        .child(toolbar_row);

    let find_q = if s.diff_search_open {
        s.diff_search_edit.text.trim().to_ascii_lowercase()
    } else {
        String::new()
    };
    let matching_indices: Vec<usize> = if !s.diff_search_open || find_q.is_empty() {
        Vec::new()
    } else {
        s.diff_lines
            .iter()
            .enumerate()
            .filter(|(_, l)| l.content.to_ascii_lowercase().contains(&find_q))
            .map(|(idx, _)| idx)
            .collect()
    };
    let active_match_line = matching_indices
        .get(s.diff_search_match_idx % matching_indices.len().max(1))
        .copied();

    if s.diff_search_open {
        let total_matches = matching_indices.len();
        let cur_disp = if total_matches == 0 {
            0
        } else {
            (s.diff_search_match_idx % total_matches) + 1
        };
        header_block = header_block.child(
            row()
                .w_full()
                .min_w(0.0)
                .gap(6.0)
                .items_center()
                .child(
                    input_box(
                        forge_text_input(
                            &s.diff_search_edit,
                            "diff-search-input",
                            s.i18n.t(s.locale, "diff.searchPlaceholder"),
                            12.0,
                            t,
                        )
                        .on_edit(|s: &mut ForgeAppState| {
                            s.diff_search_match_idx = 0;
                            &mut s.diff_search_edit
                        }),
                        false,
                        t,
                    )
                    .grow(1.0),
                )
                .child(text(format!("{cur_disp}/{total_matches}")).font(type_::LABEL).color(c(t.text_muted)))
                .child(
                    secondary_btn("diff-search-prev", s.i18n.t(s.locale, "uiText.prev"), t).on_press(move |s: &mut ForgeAppState| {
                        if total_matches > 0 {
                            s.diff_search_match_idx = if s.diff_search_match_idx == 0 {
                                total_matches - 1
                            } else {
                                s.diff_search_match_idx - 1
                            };
                        }
                    }),
                )
                .child(
                    secondary_btn("diff-search-next", s.i18n.t(s.locale, "uiText.next"), t).on_press(move |s: &mut ForgeAppState| {
                        if total_matches > 0 {
                            s.diff_search_match_idx = (s.diff_search_match_idx + 1) % total_matches;
                        }
                    }),
                )
                .child(
                    icon_btn("diff-search-close", Icon::Close, s.i18n.t(s.locale, "uiText.closeFind"), false, false, t).on_press(
                        |s: &mut ForgeAppState| {
                            s.diff_search_open = false;
                            set_text_edit(&mut s.diff_search_edit, "");
                            s.diff_search_match_idx = 0;
                        },
                    ),
                ),
        );
    }

    let content_area: El = if s.selected_file.is_none() {
        let has_commits = s.repo_status.as_ref().is_some_and(|st| st.has_commits);
        let has_remote = !s.remotes.is_empty();
        if s.files.is_empty() {
            if !has_commits {
                el().key("diff-empty-repo-state").w_full().grow(1.0).center().child(
                    col()
                        .gap(10.0)
                        .max_w(420.0)
                        .padding(20.0)
                        .items_center()
                        .child(
                            el().size(48.0, 48.0)
                                .radius(t.radius_pill)
                                .fill(c(t.accent_soft))
                                .center()
                                .child(icon(Icon::Branch, 22.0, t.text_accent)),
                        )
                        .child(
                            text(s.i18n.t(s.locale, "app.emptyChanges.emptyRepoTitle"))
                                .font(type_::TITLE)
                                .color(c(t.text)),
                        )
                        .child(
                            text(s.i18n.t_with(
                                s.locale,
                                "app.emptyChanges.emptyRepoDesc",
                                &[("branch", &s.current_branch)],
                            ))
                            .font(type_::BODY)
                            .color(c(t.text_muted))
                            .wrap(),
                        ),
                )
            } else {
                let mut actions = row().gap(8.0).flex_wrap().items_center().justify_center().child(
                    primary_btn(
                        "empty-clean-view-history",
                        s.i18n.t(s.locale, "app.emptyChanges.viewHistory"),
                        false,
                        t,
                    )
                    .on_press(|s: &mut ForgeAppState| {
                        s.active_view = crate::state::ActiveView::History;
                    }),
                );
                if has_remote {
                    actions = actions.child(
                        secondary_btn(
                            "empty-clean-fetch",
                            s.i18n.t(s.locale, "app.emptyChanges.fetchRemote"),
                            t,
                        )
                        .on_press(|s: &mut ForgeAppState| s.fetch_origin()),
                    );
                }
                el().key("diff-clean-tree-state").w_full().grow(1.0).center().child(
                    col()
                        .gap(10.0)
                        .max_w(440.0)
                        .padding(20.0)
                        .items_center()
                        .child(
                            el().size(48.0, 48.0)
                                .radius(t.radius_pill)
                                .fill(c(t.diff_add_bg))
                                .center()
                                .child(icon(Icon::Check, 22.0, t.diff_add_text)),
                        )
                        .child(
                            text(s.i18n.t(s.locale, "app.emptyChanges.cleanTreeTitle"))
                                .font(type_::TITLE)
                                .color(c(t.text)),
                        )
                        .child(
                            text(s.i18n.t_with(
                                s.locale,
                                "app.emptyChanges.cleanTreeDesc",
                                &[("branch", &s.current_branch)],
                            ))
                            .font(type_::BODY)
                            .color(c(t.text_muted))
                            .wrap(),
                        )
                        .child(actions),
                )
            }
        } else {
            el().w_full().grow(1.0).center().child(
                col()
                    .gap(8.0)
                    .items_center()
                    .child(
                        el().size(44.0, 44.0)
                            .radius(t.radius_pill)
                            .fill(c(t.bg_subtle))
                            .center()
                            .child(icon(Icon::File, 20.0, t.text_muted)),
                    )
                    .child(
                        text(s.i18n.t(s.locale, "app.emptyChanges.selectFileTitle"))
                            .font(type_::TITLE)
                            .color(c(t.text)),
                    )
                    .child(
                        text(s.i18n.t_with(
                            s.locale,
                            "app.emptyChanges.selectFileDesc",
                            &[("count", &s.files.len().to_string())],
                        ))
                        .font(type_::BODY)
                        .color(c(t.text_muted))
                        .w_full()
                        .min_w(0.0)
                        .wrap(),
                    ),
            )
        }
    } else if s.is_binary_diff {
        el().key("diff-binary-state")
            .w_full()
            .grow(1.0)
            .center()
            .child(
                col()
                    .gap(10.0)
                    .items_center()
                    .padding(28.0)
                    .child(
                        el().size(48.0, 48.0)
                            .radius(t.radius_pill)
                            .fill(c(t.bg_subtle))
                            .border(1.0, c(t.border_muted))
                            .center()
                            .child(icon(Icon::Cpu, 22.0, t.text_muted)),
                    )
                    .child(
                        text(s.i18n.t(s.locale, "diff.binaryDiffTitle"))
                            .font(type_::TITLE)
                            .color(c(t.text)),
                    )
                    .child(
                        text(
                            s.selected_file
                                .as_deref()
                                .unwrap_or_default()
                                .to_string(),
                        )
                        .font(type_::LABEL)
                        .color(c(t.text_muted)),
                    ),
            )
    } else if s.diff_lines.len() > LARGE_DIFF_THRESHOLD && !s.diff_full_loaded {
        let warn = s.i18n.t_with(
            s.locale,
            "diff.largeDiffWarning",
            &[("count", &s.diff_lines.len().to_string())],
        );
        el().key("diff-large-guard")
            .w_full()
            .grow(1.0)
            .center()
            .child(
                col()
                    .gap(12.0)
                    .items_center()
                    .padding(24.0)
                    .child(text(warn).font(type_::BODY).color(c(t.text)))
                    .child(
                        primary_btn(
                            "diff-load-anyway-btn",
                            s.i18n.t(s.locale, "diff.loadAnywayBtn"),
                            false,
                            t,
                        )
                        .on_press(|s: &mut ForgeAppState| s.diff_full_loaded = true),
                    ),
            )
    } else if s.is_image_diff && (!is_svg || !s.svg_code_mode) {
        render_image_diff(
            "diff",
            s,
            s.image_diff_old.as_ref(),
            s.image_diff_new.as_ref(),
            false,
            t,
        )
    } else if s.show_rendered_markdown {
        let md_src: String = s
            .diff_lines
            .iter()
            .filter(|l| l.kind != DiffLineKind::Removed && l.kind != DiffLineKind::Header)
            .map(|l| l.content.as_str())
            .collect::<Vec<_>>()
            .join("\n");
        let mut md_col = col().gap(6.0).w_full().padding(16.0);
        let parser = Parser::new(&md_src);
        let mut buf = String::new();
        let mut in_heading = false;
        let mut in_code_block = false;
        for (idx, event) in parser.enumerate() {
            match event {
                Event::Start(Tag::Heading { .. }) => {
                    in_heading = true;
                    buf.clear();
                }
                Event::End(TagEnd::Heading(..)) => {
                    if !buf.is_empty() {
                        md_col = md_col.child(
                            text(buf.clone())
                                .key(format!("md-h-{idx}"))
                                .font(type_::TITLE)
                                .color(c(t.text_accent)),
                        );
                        buf.clear();
                    }
                    in_heading = false;
                }
                Event::Start(Tag::CodeBlock(_)) => {
                    in_code_block = true;
                    buf.clear();
                }
                Event::End(TagEnd::CodeBlock) => {
                    if !buf.is_empty() {
                        md_col = md_col.child(
                            el().key(format!("md-code-{idx}"))
                                .w_full()
                                .padding(10.0)
                                .radius(t.radius_sm)
                                .fill(c(t.bg_subtle))
                                .border(1.0, c(t.border_muted))
                                .child(text(buf.clone()).font(type_::LABEL).color(c(t.text))),
                        );
                        buf.clear();
                    }
                    in_code_block = false;
                }
                Event::Text(txt) | Event::Code(txt) => {
                    if in_heading || in_code_block {
                        buf.push_str(&txt);
                    } else {
                        md_col = md_col.child(
                            text(txt.to_string())
                                .key(format!("md-t-{idx}"))
                                .font(type_::BODY)
                                .color(c(t.text)),
                        );
                    }
                }
                _ => {}
            }
        }
        md_col
    } else if s.diff_lines.is_empty() {
        el().w_full().grow(1.0).center().child(
            text(s.i18n.t(s.locale, "diff.emptyDiff"))
                .font(type_::BODY)
                .color(c(t.text_muted))
                .w_full()
                .min_w(0.0)
                .wrap(),
        )
    } else if s.diff_mode == DiffMode::SideBySide {
        let lang = s
            .selected_file
            .as_deref()
            .map(detect_language)
            .unwrap_or(SyntaxLanguage::PlainText);
        let diff_wrap = s.diff_wrap;
        let memo_key = (
            s.diff_revision,
            s.selected_file.clone(),
            is_selected_staged,
            diff_wrap,
            find_q.clone(),
            active_match_line,
            s.skin as u8,
            s.theme_mode as u8,
            s.locale as u8,
            1u8,
        );
        rune::memo("diff-sbs-body", memo_key, || {
            let mut sbs_rows = col().gap(1.0).w_full().min_w(0.0);
            let mut i = 0usize;
            while i < s.diff_lines.len() {
                let line = &s.diff_lines[i];
                match line.kind {
                    DiffLineKind::Header => {
                        let h_idx = i;
                        sbs_rows = sbs_rows.child(hunk_header_row(
                            &format!("sbs-h-{i}"),
                            &line.content,
                            h_idx,
                            is_selected_staged,
                            s,
                            t,
                        ));
                        i += 1;
                    }
                    DiffLineKind::Context => {
                        let old_no = line.old_line.map(|n| format!("{n:>4}")).unwrap_or_default();
                        let new_no = line.new_line.map(|n| format!("{n:>4}")).unwrap_or_default();
                        let bg = if active_match_line == Some(i) {
                            c(t.warn_bg)
                        } else {
                            c(t.surface)
                        };
                        let code_l = render_syntax_line(&line.content, lang, t.text, diff_wrap, t);
                        let code_r = render_syntax_line(&line.content, lang, t.text, diff_wrap, t);
                        let wrap_l = if diff_wrap {
                            el().min_w(0.0).grow(1.0).shrink().child(code_l)
                        } else {
                            code_l
                        };
                        let wrap_r = if diff_wrap {
                            el().min_w(0.0).grow(1.0).shrink().child(code_r)
                        } else {
                            code_r
                        };
                        sbs_rows = sbs_rows.child(
                            row()
                                .key(format!("sbs-ctx-{i}"))
                                .w_full()
                                .min_w(0.0)
                                .gap(2.0)
                                .child(
                                    row()
                                        .grow(1.0)
                                        .min_w(0.0)
                                        .px(6.0)
                                        .py(2.0)
                                        .gap(6.0)
                                        .fill(bg)
                                        .child(text(old_no).font(type_::LABEL).color(c(t.text_muted)))
                                        .child(wrap_l),
                                )
                                .child(
                                    row()
                                        .grow(1.0)
                                        .min_w(0.0)
                                        .px(6.0)
                                        .py(2.0)
                                        .gap(6.0)
                                        .fill(bg)
                                        .child(text(new_no).font(type_::LABEL).color(c(t.text_muted)))
                                        .child(wrap_r),
                                ),
                        );
                        i += 1;
                    }
                    DiffLineKind::Removed | DiffLineKind::Added => {
                        let mut dels = Vec::new();
                        while i < s.diff_lines.len() && s.diff_lines[i].kind == DiffLineKind::Removed {
                            dels.push((i, &s.diff_lines[i]));
                            i += 1;
                        }
                        let mut adds = Vec::new();
                        while i < s.diff_lines.len() && s.diff_lines[i].kind == DiffLineKind::Added {
                            adds.push((i, &s.diff_lines[i]));
                            i += 1;
                        }
                        let pairs = dels.len().max(adds.len());
                        for p_idx in 0..pairs {
                            let left_cell = if let Some((li, dl)) = dels.get(p_idx) {
                                let bg = if active_match_line == Some(*li) {
                                    c(t.warn_bg)
                                } else {
                                    c(t.diff_del_bg)
                                };
                                let code = render_syntax_line(&dl.content, lang, t.diff_del_text, diff_wrap, t);
                                let cw = if diff_wrap {
                                    el().min_w(0.0).grow(1.0).shrink().child(code)
                                } else {
                                    code
                                };
                                row()
                                    .grow(1.0)
                                    .min_w(0.0)
                                    .px(6.0)
                                    .py(2.0)
                                    .gap(6.0)
                                    .fill(bg)
                                    .child(text(dl.old_line.map(|n| format!("{n:>4}")).unwrap_or_default()).font(type_::LABEL).color(c(t.text_muted)))
                                    .child(text("-").font(type_::BODY).color(c(t.diff_del_text)))
                                    .child(cw)
                            } else {
                                row().grow(1.0).min_w(0.0).px(6.0).py(2.0).fill(c(t.bg_subtle)).child(text(" ").font(type_::BODY))
                            };
                            let right_cell = if let Some((ri, al)) = adds.get(p_idx) {
                                let bg = if active_match_line == Some(*ri) {
                                    c(t.warn_bg)
                                } else {
                                    c(t.diff_add_bg)
                                };
                                let code = render_syntax_line(&al.content, lang, t.diff_add_text, diff_wrap, t);
                                let cw = if diff_wrap {
                                    el().min_w(0.0).grow(1.0).shrink().child(code)
                                } else {
                                    code
                                };
                                row()
                                    .grow(1.0)
                                    .min_w(0.0)
                                    .px(6.0)
                                    .py(2.0)
                                    .gap(6.0)
                                    .fill(bg)
                                    .child(text(al.new_line.map(|n| format!("{n:>4}")).unwrap_or_default()).font(type_::LABEL).color(c(t.text_muted)))
                                    .child(text("+").font(type_::BODY).color(c(t.diff_add_text)))
                                    .child(cw)
                            } else {
                                row().grow(1.0).min_w(0.0).px(6.0).py(2.0).fill(c(t.bg_subtle)).child(text(" ").font(type_::BODY))
                            };
                            sbs_rows = sbs_rows.child(
                                row()
                                    .key(format!("sbs-pair-{i}-{p_idx}"))
                                    .w_full()
                                    .min_w(0.0)
                                    .gap(2.0)
                                    .child(left_cell)
                                    .child(right_cell),
                            );
                        }
                    }
                }
            }
            sbs_rows
        })
    } else {
        let lang = s
            .selected_file
            .as_deref()
            .map(detect_language)
            .unwrap_or(SyntaxLanguage::PlainText);
        let diff_wrap = s.diff_wrap;
        let memo_key = (
            s.diff_revision,
            s.selected_file.clone(),
            is_selected_staged,
            diff_wrap,
            find_q.clone(),
            active_match_line,
            s.skin as u8,
            s.theme_mode as u8,
            s.locale as u8,
            0u8,
        );
        rune::memo("diff-unified-body", memo_key, || {
            let mut lines_col = col().gap(1.0).w_full().min_w(0.0);
            for (idx, line) in s.diff_lines.iter().enumerate() {
                if line.kind == DiffLineKind::Header {
                    lines_col = lines_col.child(hunk_header_row(
                        &format!("diff-line-{idx}"),
                        &line.content,
                        idx,
                        is_selected_staged,
                        s,
                        t,
                    ));
                    continue;
                }
                let (base_bg, fg) = match line.kind {
                    DiffLineKind::Added => (c(t.diff_add_bg), c(t.diff_add_text)),
                    DiffLineKind::Removed => (c(t.diff_del_bg), c(t.diff_del_text)),
                    DiffLineKind::Context => (c(t.surface), c(t.text)),
                    DiffLineKind::Header => unreachable!(),
                };
                let bg = if active_match_line == Some(idx)
                    || (!find_q.is_empty() && line.content.to_ascii_lowercase().contains(&find_q))
                {
                    c(t.warn_bg)
                } else {
                    base_bg
                };
                let prefix = match line.kind {
                    DiffLineKind::Added => "+",
                    DiffLineKind::Removed => "-",
                    DiffLineKind::Context => " ",
                    DiffLineKind::Header => "@",
                };
                let old_no = line
                    .old_line
                    .map(|n| format!("{n:>4}"))
                    .unwrap_or_else(|| "    ".into());
                let new_no = line
                    .new_line
                    .map(|n| format!("{n:>4}"))
                    .unwrap_or_else(|| "    ".into());

                let code_el = render_syntax_line(
                    &line.content,
                    lang,
                    match line.kind {
                        DiffLineKind::Added => t.diff_add_text,
                        DiffLineKind::Removed => t.diff_del_text,
                        _ => t.text,
                    },
                    diff_wrap,
                    t,
                );
                let code_wrap = if diff_wrap {
                    el().min_w(0.0).grow(1.0).shrink().child(code_el)
                } else {
                    code_el
                };

                let mut line_row = row()
                    .key(format!("diff-line-{idx}"))
                    .w_full()
                    .min_w(0.0)
                    .px(8.0)
                    .py(2.0)
                    .gap(8.0)
                    .items_center()
                    .fill(bg)
                    .child(text(old_no).font(type_::LABEL).color(c(t.text_muted)))
                    .child(text(new_no).font(type_::LABEL).color(c(t.text_muted)))
                    .child(text(prefix).font(type_::BODY).color(fg))
                    .child(code_wrap);

                if line.kind == DiffLineKind::Added || line.kind == DiffLineKind::Removed {
                    let is_line_sel = s.selected_diff_lines.contains(&idx);
                    line_row = line_row
                        .child(
                            el().key(format!("diff-line-cb-{idx}"))
                                .size(15.0, 15.0)
                                .center()
                                .radius(t.radius_sm)
                                .fill(if is_line_sel { c(t.accent) } else { c(t.bg_input) })
                                .hover_fill(c(t.bg_hover))
                                .border(1.0, if is_line_sel { c(t.accent) } else { c(t.border_muted) })
                                .cursor(Cursor::Pointer)
                                .on_press(move |s: &mut ForgeAppState| {
                                    if !s.selected_diff_lines.remove(&idx) {
                                        s.selected_diff_lines.insert(idx);
                                    }
                                    s.diff_revision = s.diff_revision.wrapping_add(1);
                                })
                                .child(if is_line_sel {
                                    icon(Icon::Check, 10.0, t.on_accent)
                                } else {
                                    el().size(10.0, 10.0)
                                }),
                        )
                        .child(
                            el().key(format!("diff-line-stage-{idx}"))
                                .px(5.0)
                                .py(1.0)
                                .radius(t.radius_sm)
                                .fill(c(t.surface_elevated))
                                .hover_fill(c(t.bg_selected))
                                .border(1.0, c(t.border_muted))
                                .cursor(Cursor::Pointer)
                                .on_press(move |s: &mut ForgeAppState| s.stage_single_line(idx))
                                .child(text(if is_selected_staged { "−" } else { "+" }).font(type_::LABEL).color(c(t.text_accent))),
                        );
                }
                lines_col = lines_col.child(line_row);
            }
            lines_col
        })
    };

    let selected_fp_ctx = s.selected_file.clone();
    let use_xy_scroll = !s.diff_wrap
        && (!s.is_image_diff || (is_svg && s.svg_code_mode))
        && !s.is_binary_diff
        && !s.show_rendered_markdown
        && s.selected_file.is_some()
        && !s.diff_lines.is_empty()
        && (s.diff_lines.len() <= LARGE_DIFF_THRESHOLD || s.diff_full_loaded);

    let mut scroll_container = col()
        .key(if use_xy_scroll { "diff-scroll-xy" } else { "diff-scroll-y" })
        .w_full()
        .min_w(0.0)
        .grow(1.0)
        .min_h(0.0);
    scroll_container = if use_xy_scroll {
        scroll_container.scroll_xy()
    } else {
        scroll_container.scroll(ScrollSpec::default())
    };
    if let Some(fp_ctx) = selected_fp_ctx {
        scroll_container = scroll_container.on_secondary_press(move |s: &mut ForgeAppState, p: PointerPress, _tx| {
            open_diff_context_menu(s, &fp_ctx, p.x, p.y);
        });
    }

    let mut viewer = col().key("diff-viewer")
        .grow(1.0)
        .min_w(0.0)
        .h_full()
        .min_h(0.0)
        .fill(c(t.bg_panel))
        .border(t.panel_border_width, c(t.border))
        .child(header_block);

    if !s.selected_diff_lines.is_empty()
        && (!s.is_image_diff || (is_svg && s.svg_code_mode))
        && !s.is_binary_diff
        && !s.show_rendered_markdown
    {
        let sel_count = s.selected_diff_lines.len();
        let sel_bar = row()
            .key("diff-line-stage-bar")
            .w_full()
            .min_w(0.0)
            .flex_wrap()
            .px(10.0)
            .py(6.0)
            .gap(8.0)
            .justify_between()
            .items_center()
            .fill(c(t.accent_soft))
            .border_sides([0.0, 0.0, 1.0, 0.0], c(t.border_muted))
            .child(
                text(s.i18n.t_with(
                    s.locale,
                    "diff.selectedLinesCount",
                    &[("count", &sel_count.to_string())],
                ))
                .font(type_::LABEL)
                .color(c(t.text_accent)),
            );
        let mut sel_actions = row().flex_wrap().gap(6.0).items_center().child(
            primary_btn(
                "diff-stage-selected-lines-btn",
                s.i18n.t(
                    s.locale,
                    if is_selected_staged {
                        "diff.unstageSelectedLinesBtn"
                    } else {
                        "diff.stageSelectedLinesBtn"
                    },
                ),
                false,
                t,
            )
            .on_press(|s: &mut ForgeAppState| s.apply_selected_diff_lines(false)),
        );
        if !is_selected_staged {
            sel_actions = sel_actions.child(
                danger_btn(
                    "diff-discard-selected-lines-btn",
                    s.i18n.t(s.locale, "diff.discardSelectedLinesBtn"),
                    t,
                )
                .on_press(|s: &mut ForgeAppState| s.apply_selected_diff_lines(true)),
            );
        }
        sel_actions = sel_actions.child(
            secondary_btn(
                "diff-clear-selected-lines-btn",
                s.i18n.t(s.locale, "diff.clearSelectionBtn"),
                t,
            )
            .on_press(|s: &mut ForgeAppState| {
                s.selected_diff_lines.clear();
                s.diff_revision = s.diff_revision.wrapping_add(1);
            }),
        );
        viewer = viewer.child(sel_bar.child(sel_actions));
    }

    viewer.child(scroll_container.child(content_area))
}

fn hunk_header_row(
    key: &str,
    content: &str,
    hunk_idx: usize,
    is_staged: bool,
    s: &ForgeAppState,
    t: ForgeTokens,
) -> El {
    let mut actions = row().gap(4.0).items_center();
    if is_staged {
        actions = actions.child(
            secondary_btn(
                format!("hunk-unstage-{hunk_idx}"),
                s.i18n.t(s.locale, "diff.unstageHunkBtn"),
                t,
            )
            .on_press(move |s: &mut ForgeAppState| s.unstage_hunk_at(hunk_idx)),
        );
    } else {
        actions = actions
            .child(
                secondary_btn(
                    format!("hunk-stage-{hunk_idx}"),
                    s.i18n.t(s.locale, "diff.stageHunkBtn"),
                    t,
                )
                .on_press(move |s: &mut ForgeAppState| s.stage_hunk_at(hunk_idx)),
            )
            .child(
                danger_btn(
                    format!("hunk-discard-{hunk_idx}"),
                    s.i18n.t(s.locale, "diff.discardHunkBtn"),
                    t,
                )
                .on_press(move |s: &mut ForgeAppState| s.discard_hunk_at(hunk_idx)),
            );
    }

    row()
        .key(key.to_string())
        .w_full()
        .min_w(0.0)
        .px(8.0)
        .py(4.0)
        .gap(8.0)
        .justify_between()
        .items_center()
        .fill(c(t.diff_meta_bg))
        .border_sides([1.0, 0.0, 1.0, 0.0], c(t.border_muted))
        .child(
            text(content.to_string())
                .font(type_::LABEL)
                .color(c(t.diff_meta_text))
                .min_w(0.0)
                .grow(1.0)
                .truncate(),
        )
        .child(actions)
}
