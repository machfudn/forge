use crate::components::icons::Icon;
use crate::components::modal::modal_frame;
use crate::components::{
    badge_pill, checkbox_row, forge_multiline_input, forge_text_input, icon_btn, input_box,
    multiline_input_box, secondary_btn,
};
use crate::state::{c, ForgeAppState};
use crate::utils::set_text_edit;
use forge_theme::ForgeTokens;
use rune::tok::type_;
use rune::{col, row, text, El, Key, KeyEvent, ScrollSpec};

pub fn create_tag_modal(s: &ForgeAppState, t: ForgeTokens) -> El {
    let body = col()
        .w_full()
        .gap(10.0)
        .child(text(s.i18n.t(s.locale, "hgModal.tagNameLabel")).font(type_::LABEL).color(c(t.text)))
        .child(input_box(
            forge_text_input(
                &s.modal_input_1_edit,
                "tag-name-input",
                s.i18n.t(s.locale, "hgModal.tagNamePlaceholder"),
                13.0,
                t,
            )
            .autofocus()
            .on_edit(|s: &mut ForgeAppState| &mut s.modal_input_1_edit),
            false,
            t,
        ))
        .child(text(s.i18n.t(s.locale, "hgModal.targetCommit")).font(type_::LABEL).color(c(t.text_muted)))
        .child(input_box(
            forge_text_input(&s.modal_input_2_edit, "tag-target-input", "HEAD", 13.0, t)
                .on_edit(|s: &mut ForgeAppState| &mut s.modal_input_2_edit),
            false,
            t,
        ));

    modal_frame(
        "create-tag",
        s.i18n.t(s.locale, "hgModal.titleTag"),
        None,
        460.0,
        360.0,
        body,
        s.modal_error.as_deref(),
        Some(s.i18n.t(s.locale, "hgModal.createTagBtn")),
        Some(Box::new(|s: &mut ForgeAppState| {
            let name = s.modal_input_1_edit.text.trim().to_string();
            let target = s.modal_input_2_edit.text.trim().to_string();
            if name.is_empty() {
                s.modal_error = Some(s.i18n.t(s.locale, "uiText.tagNameRequired").to_string());
                return;
            }
            let tgt = if target.is_empty() { None } else { Some(target.as_str()) };
            match forge_core::git::create_tag(&s.repo_path, &name, tgt) {
                Ok(_) => {
                    s.mark_local_tag_pending(&name);
                    set_text_edit(&mut s.modal_input_1_edit, "");
                    s.active_modal = None;
                    s.refresh_repo();
                    let msg = s.i18n.t_with(s.locale, "hgModal.tagCreatedStatus", &[("name", &name)]);
                    s.set_status(msg, false);
                }
                Err(e) => s.modal_error = Some(e),
            }
        })),
        Some(s.i18n.t(s.locale, "common.cancel")),
        t,
    )
}

pub fn rename_tag_modal(s: &ForgeAppState, t: ForgeTokens) -> El {
    let old_tag = s.rename_tag_target.clone();
    let body = col()
        .w_full()
        .gap(10.0)
        .child(
            row()
                .gap(6.0)
                .items_center()
                .child(text(s.i18n.t(s.locale, "hgModal.currentTagLabel")).font(type_::LABEL).color(c(t.text_muted)))
                .child(badge_pill(old_tag.clone(), t.bg_subtle, t.text_accent, t.border_muted, t)),
        )
        .child(text(s.i18n.t(s.locale, "hgModal.newTagNameLabel")).font(type_::LABEL).color(c(t.text)))
        .child(input_box(
            forge_text_input(
                &s.modal_input_1_edit,
                "rename-tag-input",
                s.i18n.t(s.locale, "hgModal.newTagNamePlaceholder"),
                13.0,
                t,
            )
            .autofocus()
            .on_edit(|s: &mut ForgeAppState| &mut s.modal_input_1_edit),
            false,
            t,
        ));

    modal_frame(
        "rename-tag",
        s.i18n.t(s.locale, "hgModal.titleRenameTag"),
        None,
        440.0,
        320.0,
        body,
        s.modal_error.as_deref(),
        Some(s.i18n.t(s.locale, "hgModal.renameTagBtn")),
        Some(Box::new(move |s: &mut ForgeAppState| {
            let new_name = s.modal_input_1_edit.text.trim().to_string();
            if new_name.is_empty() {
                s.modal_error = Some(s.i18n.t(s.locale, "uiText.tagNameRequired").to_string());
                return;
            }
            match forge_core::git::rename_tag(&s.repo_path, &old_tag, &new_name) {
                Ok(_) => {
                    s.unmark_local_tag_pending(&old_tag);
                    s.mark_local_tag_pending(&new_name);
                    s.active_modal = None;
                    s.refresh_repo();
                    let msg = s.i18n.t_with(
                        s.locale,
                        "hgModal.tagRenamedStatus",
                        &[("old", &old_tag), ("new", &new_name)],
                    );
                    s.set_status(msg, false);
                }
                Err(e) => s.modal_error = Some(e),
            }
        })),
        Some(s.i18n.t(s.locale, "common.cancel")),
        t,
    )
}

pub fn push_tags_modal(s: &ForgeAppState, t: ForgeTokens) -> El {
    let mut list_items: Vec<forge_core::git::UnpushedTagInfo> = s.unpushed_tags.clone();
    for pending in &s.pending_local_tags {
        if !list_items.iter().any(|item| &item.name == pending) {
            list_items.push(forge_core::git::UnpushedTagInfo {
                name: pending.clone(),
                is_annotated: true,
                is_reachable: true,
            });
        }
    }
    list_items.sort_by(|a, b| a.name.cmp(&b.name));

    let mut rows_col = col().w_full().gap(6.0);
    if list_items.is_empty() {
        rows_col = rows_col.child(
            text(s.i18n.t(s.locale, "hgModal.pushTagsEmpty"))
                .font(type_::BODY)
                .color(c(t.text_muted)),
        );
    } else {
        for (idx, tag_info) in list_items.iter().enumerate() {
            let tag_name = tag_info.name.clone();
            let toggle_name = tag_name.clone();
            let checked = s.push_tags_selected.contains(&tag_name);
            let kind_badge = if tag_info.is_annotated {
                badge_pill(
                    s.i18n.t(s.locale, "hgModal.tagTypeAnnotated"),
                    t.bg_subtle,
                    t.text_muted,
                    t.border_muted,
                    t,
                )
            } else {
                badge_pill(
                    s.i18n.t(s.locale, "hgModal.tagTypeLightweight"),
                    t.warn_bg,
                    t.warning,
                    t.border_muted,
                    t,
                )
            };
            let reach_badge = if tag_info.is_reachable {
                badge_pill(
                    s.i18n.t(s.locale, "hgModal.tagOnCurrentBranch"),
                    t.diff_add_bg,
                    t.diff_add_text,
                    t.border_muted,
                    t,
                )
            } else {
                badge_pill(
                    s.i18n.t(s.locale, "hgModal.tagOtherBranch"),
                    t.bg_subtle,
                    t.text_muted,
                    t.border_muted,
                    t,
                )
            };
            rows_col = rows_col.child(
                row()
                    .w_full()
                    .items_center()
                    .justify_between()
                    .gap(8.0)
                    .px(6.0)
                    .py(4.0)
                    .radius(t.radius_sm)
                    .fill(c(t.surface))
                    .border(1.0, c(t.border_muted))
                    .child(checkbox_row(
                        format!("push-tag-check-{idx}"),
                        &tag_name,
                        checked,
                        t,
                        move |s: &mut ForgeAppState| s.toggle_push_tag_selection(&toggle_name),
                    ))
                    .child(row().gap(4.0).items_center().shrink_by(0.0).child(kind_badge).child(reach_badge)),
            );
        }
    }

    let selected_count = list_items
        .iter()
        .filter(|item| s.push_tags_selected.contains(&item.name))
        .count();
    let confirm_label = s.i18n.t_with(
        s.locale,
        "hgModal.pushTagsConfirmBtn",
        &[("count", &selected_count.to_string())],
    );

    let body = col()
        .w_full()
        .gap(10.0)
        .child(
            text(s.i18n.t(s.locale, "hgModal.pushTagsDesc"))
                .font(type_::BODY)
                .color(c(t.text_muted)),
        )
        .child(
            col()
                .w_full()
                .max_h(260.0)
                .scroll(ScrollSpec::default())
                .child(rows_col),
        );

    modal_frame(
        "push-tags",
        s.i18n.t(s.locale, "hgModal.titlePushTags"),
        None,
        520.0,
        420.0,
        body,
        s.modal_error.as_deref(),
        if list_items.is_empty() {
            None
        } else {
            Some(&confirm_label)
        },
        if list_items.is_empty() {
            None
        } else {
            Some(Box::new(|s: &mut ForgeAppState| {
                s.push_selected_tags();
            }))
        },
        Some(s.i18n.t(s.locale, "common.cancel")),
        t,
    )
}

pub fn squash_commits_modal(s: &ForgeAppState, t: ForgeTokens) -> El {
    let body = col()
        .w_full()
        .gap(10.0)
        .child(
            {
    let count_s = s.squash_count.to_string();
    text(s.i18n.t_with(s.locale, "uiText.squashingLatest", &[("count", &count_s)]))
}
                .font(type_::BODY)
                .color(c(t.text_muted)),
        )
        .child(text(s.i18n.t(s.locale, "changes.summaryFieldLabel")).font(type_::LABEL).color(c(t.text)))
        .child(input_box(
            forge_text_input(&s.modal_input_1_edit, "squash-summary-input", "", 13.0, t)
                .autofocus()
                .on_edit(|s: &mut ForgeAppState| &mut s.modal_input_1_edit),
            false,
            t,
        ))
        .child(text(s.i18n.t(s.locale, "changes.descLabel")).font(type_::LABEL).color(c(t.text)))
        .child(
            multiline_input_box(
                forge_multiline_input(&s.modal_input_2_edit, "squash-desc-input", "", 12.0, 84.0, t)
                    .on_edit(|s: &mut ForgeAppState| &mut s.modal_input_2_edit),
                84.0,
                180.0,
                false,
                t,
            ),
        );

    let body = body.on_key_preview(|s: &mut ForgeAppState, e: &KeyEvent, _tx| {
        if (e.mods.ctrl || e.mods.cmd) && e.key == Key::Enter {
            let sum = s.modal_input_1_edit.text.trim().to_string();
            let desc = s.modal_input_2_edit.text.trim().to_string();
            let desc_opt = if desc.is_empty() { None } else { Some(desc.as_str()) };
            match forge_core::git::squash_commits(&s.repo_path, s.squash_count, &sum, desc_opt) {
                Ok(m) => {
                    s.active_modal = None;
                    s.refresh_repo();
                    s.set_status(m, false);
                }
                Err(err) => s.modal_error = Some(err),
            }
            return true;
        }
        false
    });

    modal_frame(
        "squash-commits",
        s.i18n.t(s.locale, "hgModal.titleSquash"),
        None,
        520.0,
        440.0,
        body,
        s.modal_error.as_deref(),
        Some(s.i18n.t(s.locale, "hgModal.titleSquash")),
        Some(Box::new(|s: &mut ForgeAppState| {
            let sum = s.modal_input_1_edit.text.trim().to_string();
            let desc = s.modal_input_2_edit.text.trim().to_string();
            let desc_opt = if desc.is_empty() { None } else { Some(desc.as_str()) };
            match forge_core::git::squash_commits(&s.repo_path, s.squash_count, &sum, desc_opt) {
                Ok(m) => {
                    s.active_modal = None;
                    s.refresh_repo();
                    s.set_status(m, false);
                }
                Err(e) => s.modal_error = Some(e),
            }
        })),
        Some(s.i18n.t(s.locale, "common.cancel")),
        t,
    )
}

pub fn reword_commit_modal(s: &ForgeAppState, t: ForgeTokens) -> El {
    let sha = s.reword_target_sha.clone();
    let body = col()
        .w_full()
        .gap(10.0)
        .child(text(format!("Commit: {}", sha.chars().take(7).collect::<String>())).font(type_::LABEL).color(c(t.text_accent)))
        .child(text(s.i18n.t(s.locale, "changes.summaryFieldLabel")).font(type_::LABEL).color(c(t.text)))
        .child(input_box(
            forge_text_input(&s.modal_input_1_edit, "reword-summary-input", "", 13.0, t)
                .autofocus()
                .on_edit(|s: &mut ForgeAppState| &mut s.modal_input_1_edit),
            false,
            t,
        ))
        .child(text(s.i18n.t(s.locale, "changes.descLabel")).font(type_::LABEL).color(c(t.text)))
        .child(
            multiline_input_box(
                forge_multiline_input(&s.modal_input_2_edit, "reword-desc-input", "", 12.0, 96.0, t)
                    .on_edit(|s: &mut ForgeAppState| &mut s.modal_input_2_edit),
                96.0,
                200.0,
                false,
                t,
            ),
        );

    let sha_key = sha.clone();
    let body = body.on_key_preview(move |s: &mut ForgeAppState, e: &KeyEvent, _tx| {
        if (e.mods.ctrl || e.mods.cmd) && e.key == Key::Enter {
            let sum = s.modal_input_1_edit.text.trim().to_string();
            let desc = s.modal_input_2_edit.text.trim().to_string();
            let full = if desc.is_empty() { sum } else { format!("{sum}\n\n{desc}") };
            match forge_core::git::reword_commit(&s.repo_path, &sha_key, &full) {
                Ok(m) => {
                    s.active_modal = None;
                    s.refresh_repo();
                    s.set_status(m, false);
                }
                Err(err) => s.modal_error = Some(err),
            }
            return true;
        }
        false
    });

    modal_frame(
        "reword-commit",
        s.i18n.t(s.locale, "rewordModal.title"),
        None,
        520.0,
        420.0,
        body,
        s.modal_error.as_deref(),
        Some(s.i18n.t(s.locale, "common.save")),
        Some(Box::new(move |s: &mut ForgeAppState| {
            let sum = s.modal_input_1_edit.text.trim().to_string();
            let desc = s.modal_input_2_edit.text.trim().to_string();
            let full = if desc.is_empty() { sum } else { format!("{sum}\n\n{desc}") };
            match forge_core::git::reword_commit(&s.repo_path, &sha, &full) {
                Ok(m) => {
                    s.active_modal = None;
                    s.refresh_repo();
                    s.set_status(m, false);
                }
                Err(e) => s.modal_error = Some(e),
            }
        })),
        Some(s.i18n.t(s.locale, "common.cancel")),
        t,
    )
}

pub fn interactive_rebase_modal(s: &ForgeAppState, t: ForgeTokens) -> El {
    let mut list = col().w_full().gap(4.0).max_h(320.0).scroll(ScrollSpec::default());
    if let Some(plan) = &s.rebase_plan {
        for (i, entry) in plan.entries.iter().enumerate() {
            let act = entry.action.as_str();
            list = list.child(
                row()
                    .key(format!("rebase-row-{i}"))
                    .w_full()
                    .padding(8.0)
                    .justify_between()
                    .items_center()
                    .radius(t.radius_sm)
                    .fill(c(t.surface_elevated))
                    .border(1.0, c(t.border_muted))
                    .child(
                        row()
                            .min_w(0.0)
                            .grow(1.0)
                            .gap(8.0)
                            .items_center()
                            .child(text(entry.sha.chars().take(7).collect::<String>()).font(type_::LABEL).color(c(t.text_accent)).shrink_by(0.0))
                            .child(text(entry.message.clone()).font(type_::BODY).color(c(t.text)).min_w(0.0).grow(1.0).truncate()),
                    )
                    .child(
                        row()
                            .gap(4.0)
                            .child(
                                secondary_btn(format!("rb-act-{i}"), act, t)
                                    .on_press(move |s: &mut ForgeAppState| {
                                        if let Some(p) = &mut s.rebase_plan {
                                            if let Some(e) = p.entries.get(i) {
                                                let next = match e.action {
                                                    forge_core::git::RebaseAction::Pick => forge_core::git::RebaseAction::Reword,
                                                    forge_core::git::RebaseAction::Reword => forge_core::git::RebaseAction::Squash,
                                                    forge_core::git::RebaseAction::Squash => forge_core::git::RebaseAction::Fixup,
                                                    forge_core::git::RebaseAction::Fixup => forge_core::git::RebaseAction::Drop,
                                                    _ => forge_core::git::RebaseAction::Pick,
                                                };
                                                p.set_action(i, next);
                                            }
                                        }
                                    }),
                            )
                            .child(
                                icon_btn(format!("rb-up-{i}"), Icon::ChevronUp, s.i18n.t(s.locale, "uiText.moveUp"), false, false, t)
                                    .on_press(move |s: &mut ForgeAppState| {
                                        if let Some(p) = &mut s.rebase_plan {
                                            p.move_up(i);
                                        }
                                    }),
                            )
                            .child(
                                icon_btn(format!("rb-dn-{i}"), Icon::ChevronDown, s.i18n.t(s.locale, "uiText.moveDown"), false, false, t)
                                    .on_press(move |s: &mut ForgeAppState| {
                                        if let Some(p) = &mut s.rebase_plan {
                                            p.move_down(i);
                                        }
                                    }),
                            ),
                    ),
            );
        }
    } else {
        list = list.child(text(s.i18n.t(s.locale, "interactiveRebase.noCommits")).font(type_::BODY).color(c(t.text_muted)));
    }

    modal_frame(
        "interactive-rebase",
        s.i18n.t(s.locale, "interactiveRebase.title"),
        None,
        700.0,
        540.0,
        list,
        s.modal_error.as_deref(),
        Some(s.i18n.t(s.locale, "interactiveRebase.startBtn")),
        Some(Box::new(|s: &mut ForgeAppState| {
            if let Some(plan) = &s.rebase_plan {
                let steps: Vec<forge_core::git::RebaseStep> = plan
                    .entries
                    .iter()
                    .map(|e| forge_core::git::RebaseStep {
                        sha: e.sha.clone(),
                        action: e.action.as_str().to_string(),
                        message: None,
                    })
                    .collect();
                match forge_core::git::interactive_rebase(&s.repo_path, &plan.onto_ref, steps) {
                    Ok(_) => {
                        s.active_modal = None;
                        s.refresh_repo();
                        let msg = s.i18n.t(s.locale, "interactiveRebase.success").to_string();
                        s.set_status(msg, false);
                    }
                    Err(e) => s.modal_error = Some(e),
                }
            }
        })),
        Some(s.i18n.t(s.locale, "common.cancel")),
        t,
    )
}

