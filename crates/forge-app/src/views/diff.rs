use crate::components::icons::Icon;
use crate::components::{
    badge_pill, control_btn, danger_btn, icon_btn, primary_btn, secondary_btn,
};
use crate::state::{c, DiffLineKind, DiffMode, ForgeAppState, InspectTab, ModalKind};
use crate::utils::diff_file_badge_key;
use forge_theme::ForgeTokens;
use pulldown_cmark::{Event, Parser, Tag, TagEnd};
use rune::tok::type_;
use rune::{col, el, row, text, Cursor, El, ScrollSpec};

const LARGE_DIFF_THRESHOLD: usize = 3000;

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
        .gap(8.0)
        .items_center()
        .grow(1.0)
        .child(text(header_title).font(type_::TITLE).color(c(t.text)));

    if s.selected_file.is_some() {
        title_left = title_left
            .child(text(format!("+{}", s.diff_insertions)).font(type_::BODY).color(c(t.diff_add_text)))
            .child(text(format!("-{}", s.diff_deletions)).font(type_::BODY).color(c(t.diff_del_text)));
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
        title_actions = title_actions
            .child(
                icon_btn("diff-copy-path-btn", Icon::Copy, "Copy file path", false, false, t).on_press(
                    move |s: &mut ForgeAppState| {
                        s.set_status(format!("Copied path: {fp_copy}"), false);
                    },
                ),
            )
            .child(
                icon_btn("diff-open-editor-btn", Icon::Code, "Open in editor", false, false, t).on_press(
                    move |s: &mut ForgeAppState| {
                        let full = std::path::Path::new(&s.repo_path).join(&fp_open);
                        let _ = crate::platform::open_external(&full.to_string_lossy());
                    },
                ),
            );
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

    let mut toolbar_row = row()
        .w_full()
        .flex_wrap()
        .gap(6.0)
        .items_center()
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

    let header_block = col()
        .w_full()
        .px(12.0)
        .py(8.0)
        .gap(8.0)
        .fill(c(t.bg_sidebar))
        .border_sides([0.0, 0.0, t.panel_border_width, 0.0], c(t.border))
        .child(title_row)
        .child(toolbar_row);

    let content_area: El = if s.selected_file.is_none() {
        el().w_full().grow(1.0).center().child(
            col()
                .gap(6.0)
                .items_center()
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
    } else if s.is_image_diff {
        let img_info = s
            .selected_file
            .as_deref()
            .and_then(|p| forge_core::git::get_image_diff(&s.repo_path, p).ok());
        let mut img_col = col().gap(8.0).w_full().padding(14.0);
        img_col = img_col.child(
            text(s.i18n.t(s.locale, "diff.imagePreview"))
                .font(type_::TITLE)
                .color(c(t.text_accent)),
        );
        if let Some(info) = img_info {
            let old_len = info.old_image_url.as_ref().map(|b| b.len()).unwrap_or(0);
            let new_len = info.new_image_url.as_ref().map(|b| b.len()).unwrap_or(0);
            img_col = img_col.child(
                row()
                    .gap(16.0)
                    .child(
                        col()
                            .padding(12.0)
                            .radius(t.radius_sm)
                            .fill(c(t.diff_del_bg))
                            .border(1.0, c(t.border))
                            .child(text(s.i18n.t(s.locale, "diff.imageBefore")).font(type_::LABEL).color(c(t.diff_del_text)))
                            .child(text(format!("{old_len} bytes ({})", info.extension)).font(type_::BODY).color(c(t.text))),
                    )
                    .child(
                        col()
                            .padding(12.0)
                            .radius(t.radius_sm)
                            .fill(c(t.diff_add_bg))
                            .border(1.0, c(t.border))
                            .child(text(s.i18n.t(s.locale, "diff.imageAfter")).font(type_::LABEL).color(c(t.diff_add_text)))
                            .child(text(format!("{new_len} bytes ({})", info.extension)).font(type_::BODY).color(c(t.text))),
                    ),
            );
        } else {
            img_col = img_col.child(
                text(s.i18n.t(s.locale, "diff.noImageData"))
                    .font(type_::BODY)
                    .color(c(t.text_muted)),
            );
        }
        img_col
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
                .color(c(t.text_muted)),
        )
    } else if s.diff_mode == DiffMode::SideBySide {
        let mut sbs_rows = col().gap(1.0).w_full();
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
                    sbs_rows = sbs_rows.child(
                        row()
                            .key(format!("sbs-ctx-{i}"))
                            .w_full()
                            .gap(2.0)
                            .child(
                                row()
                                    .grow(1.0)
                                    .px(6.0)
                                    .py(2.0)
                                    .gap(6.0)
                                    .fill(c(t.surface))
                                    .child(text(old_no).font(type_::LABEL).color(c(t.text_muted)))
                                    .child(text(line.content.clone()).font(type_::BODY).color(c(t.text))),
                            )
                            .child(
                                row()
                                    .grow(1.0)
                                    .px(6.0)
                                    .py(2.0)
                                    .gap(6.0)
                                    .fill(c(t.surface))
                                    .child(text(new_no).font(type_::LABEL).color(c(t.text_muted)))
                                    .child(text(line.content.clone()).font(type_::BODY).color(c(t.text))),
                            ),
                    );
                    i += 1;
                }
                DiffLineKind::Removed | DiffLineKind::Added => {
                    // Pair consecutive Removed + Added runs side-by-side
                    let mut dels = Vec::new();
                    while i < s.diff_lines.len() && s.diff_lines[i].kind == DiffLineKind::Removed {
                        dels.push(&s.diff_lines[i]);
                        i += 1;
                    }
                    let mut adds = Vec::new();
                    while i < s.diff_lines.len() && s.diff_lines[i].kind == DiffLineKind::Added {
                        adds.push(&s.diff_lines[i]);
                        i += 1;
                    }
                    let pairs = dels.len().max(adds.len());
                    for p_idx in 0..pairs {
                        let left_cell = if let Some(dl) = dels.get(p_idx) {
                            row()
                                .grow(1.0)
                                .px(6.0)
                                .py(2.0)
                                .gap(6.0)
                                .fill(c(t.diff_del_bg))
                                .child(text(dl.old_line.map(|n| format!("{n:>4}")).unwrap_or_default()).font(type_::LABEL).color(c(t.text_muted)))
                                .child(text(format!("- {}", dl.content)).font(type_::BODY).color(c(t.diff_del_text)))
                        } else {
                            row().grow(1.0).px(6.0).py(2.0).fill(c(t.bg_subtle)).child(text(" ").font(type_::BODY))
                        };
                        let right_cell = if let Some(al) = adds.get(p_idx) {
                            row()
                                .grow(1.0)
                                .px(6.0)
                                .py(2.0)
                                .gap(6.0)
                                .fill(c(t.diff_add_bg))
                                .child(text(al.new_line.map(|n| format!("{n:>4}")).unwrap_or_default()).font(type_::LABEL).color(c(t.text_muted)))
                                .child(text(format!("+ {}", al.content)).font(type_::BODY).color(c(t.diff_add_text)))
                        } else {
                            row().grow(1.0).px(6.0).py(2.0).fill(c(t.bg_subtle)).child(text(" ").font(type_::BODY))
                        };
                        sbs_rows = sbs_rows.child(
                            row()
                                .key(format!("sbs-pair-{i}-{p_idx}"))
                                .w_full()
                                .gap(2.0)
                                .child(left_cell)
                                .child(right_cell),
                        );
                    }
                }
            }
        }
        sbs_rows
    } else {
        let mut lines_col = col().gap(1.0).w_full();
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
            let (bg, fg) = match line.kind {
                DiffLineKind::Added => (c(t.diff_add_bg), c(t.diff_add_text)),
                DiffLineKind::Removed => (c(t.diff_del_bg), c(t.diff_del_text)),
                DiffLineKind::Context => (c(t.surface), c(t.text)),
                DiffLineKind::Header => unreachable!(),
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

            let mut line_row = row()
                .key(format!("diff-line-{idx}"))
                .w_full()
                .px(8.0)
                .py(2.0)
                .gap(8.0)
                .items_center()
                .fill(bg)
                .child(text(old_no).font(type_::LABEL).color(c(t.text_muted)))
                .child(text(new_no).font(type_::LABEL).color(c(t.text_muted)))
                .child(text(prefix).font(type_::BODY).color(fg))
                .child(text(line.content.clone()).font(type_::BODY).color(fg).grow(1.0));

            if line.kind == DiffLineKind::Added || line.kind == DiffLineKind::Removed {
                line_row = line_row.child(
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
    };

    col().key("diff-viewer")
        .grow(1.0)
        .h_full()
        .min_h(0.0)
        .fill(c(t.bg_panel))
        .border(t.panel_border_width, c(t.border))
        .child(header_block)
        .child(
            col()
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .scroll(ScrollSpec::default())
                .child(content_area),
        )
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
        .px(8.0)
        .py(4.0)
        .gap(8.0)
        .justify_between()
        .items_center()
        .fill(c(t.diff_meta_bg))
        .border_sides([1.0, 0.0, 1.0, 0.0], c(t.border_muted))
        .child(text(content.to_string()).font(type_::LABEL).color(c(t.diff_meta_text)))
        .child(actions)
}
