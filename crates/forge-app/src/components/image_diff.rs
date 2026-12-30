use crate::components::{badge_pill, control_btn};
use crate::state::{c, ForgeAppState, ImageDiffMode};
use crate::utils::{format_bytes, format_bytes_delta, DecodedImage};
use forge_theme::ForgeTokens;
use rune::tok::type_;
use rune::{col, el, row, text, Cursor, Drag, El, Phase, SurfaceFit, Tx};

fn image_panel_meta(img: &DecodedImage) -> String {
    format!("{}×{} px · {}", img.width, img.height, format_bytes(img.size_bytes))
}

fn image_stage(
    key: String,
    label: &str,
    header_bg: [f32; 4],
    label_fg: [f32; 4],
    img: &DecodedImage,
    height: f32,
    t: ForgeTokens,
) -> El {
    col()
        .key(key)
        .grow(1.0)
        .min_w(0.0)
        .gap(0.0)
        .radius(t.radius_sm)
        .border(1.0, c(t.border))
        .fill(c(t.bg_panel))
        .clip_soft(0.0)
        .child(
            row()
                .w_full()
                .min_w(0.0)
                .px(8.0)
                .py(5.0)
                .gap(8.0)
                .items_center()
                .justify_between()
                .fill(c(header_bg))
                .border_sides([0.0, 0.0, 1.0, 0.0], c(t.border_muted))
                .child(
                    text(label.to_string())
                        .font(type_::LABEL)
                        .color(c(label_fg))
                        .min_w(0.0)
                        .shrink()
                        .truncate(),
                )
                .child(badge_pill(
                    image_panel_meta(img),
                    t.bg_panel,
                    t.text_secondary,
                    t.border_muted,
                    t,
                )),
        )
        .child(
            // Neutral surface so transparent PNGs / dark icons remain readable across light & dark themes.
            el().w_full()
                .h(height)
                .padding(10.0)
                .center()
                .fill(c(t.bg_subtle))
                .child(
                    el().w_full()
                        .h_full()
                        .pixels_fit(&img.pixels, SurfaceFit::Fit),
                ),
        )
}

/// Shared image diff/preview component used by Changes, History, and Compare views.
/// Displays a single spacious panel for added/deleted images, and 2-Up / Swipe / Onion for modified images.
pub fn render_image_diff(
    prefix: &str,
    s: &ForgeAppState,
    old_img: Option<&DecodedImage>,
    new_img: Option<&DecodedImage>,
    compact: bool,
    t: ForgeTokens,
) -> El {
    let preview_h = if compact { 210.0 } else { 260.0 };
    let stack_h = if compact { 230.0 } else { 300.0 };
    let mut img_col = col()
        .key(format!("{prefix}-image-diff"))
        .gap(10.0)
        .w_full()
        .min_w(0.0)
        .padding(if compact { 10.0 } else { 14.0 });

    let mut header_left = row()
        .min_w(0.0)
        .shrink()
        .gap(8.0)
        .items_center()
        .flex_wrap()
        .child(
            text(s.i18n.t(s.locale, "diff.imagePreview"))
                .font(type_::TITLE)
                .color(c(t.text_accent)),
        );

    let both_exist = old_img.is_some() && new_img.is_some();
    if let (Some(o), Some(n)) = (old_img, new_img) {
        let delta = n.size_bytes as isize - o.size_bytes as isize;
        let (dbg, dfg, dbd) = if delta > 0 {
            (t.diff_add_bg, t.diff_add_text, t.border_muted)
        } else if delta < 0 {
            (t.diff_del_bg, t.diff_del_text, t.border_muted)
        } else {
            (t.bg_subtle, t.text_muted, t.border_muted)
        };
        header_left = header_left.child(
            badge_pill(format_bytes_delta(o.size_bytes, n.size_bytes), dbg, dfg, dbd, t)
                .key(format!("{prefix}-img-size-delta")),
        );
    }

    let mut header = row()
        .w_full()
        .min_w(0.0)
        .flex_wrap()
        .justify_between()
        .items_center()
        .gap(8.0)
        .child(header_left);

    if both_exist {
        header = header.child(
            row()
                .shrink_by(0.0)
                .gap(4.0)
                .child(
                    control_btn(
                        format!("{prefix}-img-mode-twoup"),
                        s.i18n.t(s.locale, "diff.image2Up"),
                        s.image_diff_mode == ImageDiffMode::TwoUp,
                        t,
                    )
                    .on_press(|s: &mut ForgeAppState| s.image_diff_mode = ImageDiffMode::TwoUp),
                )
                .child(
                    control_btn(
                        format!("{prefix}-img-mode-swipe"),
                        s.i18n.t(s.locale, "diff.imageSwipe"),
                        s.image_diff_mode == ImageDiffMode::Swipe,
                        t,
                    )
                    .on_press(|s: &mut ForgeAppState| s.image_diff_mode = ImageDiffMode::Swipe),
                )
                .child(
                    control_btn(
                        format!("{prefix}-img-mode-onion"),
                        s.i18n.t(s.locale, "diff.imageOnion"),
                        s.image_diff_mode == ImageDiffMode::Onion,
                        t,
                    )
                    .on_press(|s: &mut ForgeAppState| s.image_diff_mode = ImageDiffMode::Onion),
                ),
        );
    }

    img_col = img_col.child(header);

    match (old_img, new_img) {
        (None, None) => {
            img_col = img_col.child(
                el().key(format!("{prefix}-img-empty"))
                    .w_full()
                    .h(140.0)
                    .center()
                    .radius(t.radius_sm)
                    .fill(c(t.bg_subtle))
                    .border(1.0, c(t.border_muted))
                    .child(
                        text(s.i18n.t(s.locale, "diff.noImageData"))
                            .font(type_::BODY)
                            .color(c(t.text_muted)),
                    ),
            );
        }
        (None, Some(new_i)) => {
            img_col = img_col.child(image_stage(
                format!("{prefix}-img-single-new"),
                s.i18n.t(s.locale, "diff.imageAfter"),
                t.diff_add_bg,
                t.diff_add_text,
                new_i,
                stack_h,
                t,
            ));
        }
        (Some(old_i), None) => {
            img_col = img_col.child(image_stage(
                format!("{prefix}-img-single-old"),
                s.i18n.t(s.locale, "diff.imageBefore"),
                t.diff_del_bg,
                t.diff_del_text,
                old_i,
                stack_h,
                t,
            ));
        }
        (Some(old_i), Some(new_i)) => match s.image_diff_mode {
            ImageDiffMode::TwoUp => {
                let before_box = image_stage(
                    format!("{prefix}-img-before"),
                    s.i18n.t(s.locale, "diff.imageBefore"),
                    t.diff_del_bg,
                    t.diff_del_text,
                    old_i,
                    preview_h,
                    t,
                );
                let after_box = image_stage(
                    format!("{prefix}-img-after"),
                    s.i18n.t(s.locale, "diff.imageAfter"),
                    t.diff_add_bg,
                    t.diff_add_text,
                    new_i,
                    preview_h,
                    t,
                );
                if s.window_size[0] < 720.0 {
                    img_col = img_col.child(col().w_full().gap(10.0).child(before_box).child(after_box));
                } else {
                    img_col = img_col.child(row().w_full().gap(12.0).child(before_box).child(after_box));
                }
            }
            ImageDiffMode::Swipe => {
                let left_ratio = s.image_diff_swipe.clamp(0.1, 0.9);
                let right_ratio = 1.0 - left_ratio;
                let pct = (left_ratio * 100.0).round() as i32;
                img_col = img_col
                    .child(
                        row()
                            .w_full()
                            .flex_wrap()
                            .gap(6.0)
                            .items_center()
                            .child(
                                text(s.i18n.t_with(
                                    s.locale,
                                    "diff.swipeLabel",
                                    &[("percent", &pct.to_string())],
                                ))
                                .font(type_::LABEL)
                                .color(c(t.text_muted)),
                            )
                            .child(
                                control_btn(format!("{prefix}-img-swipe-25"), "25%", (left_ratio - 0.25).abs() < 0.05, t)
                                    .on_press(|s: &mut ForgeAppState| s.image_diff_swipe = 0.25),
                            )
                            .child(
                                control_btn(format!("{prefix}-img-swipe-50"), "50%", (left_ratio - 0.50).abs() < 0.05, t)
                                    .on_press(|s: &mut ForgeAppState| s.image_diff_swipe = 0.50),
                            )
                            .child(
                                control_btn(format!("{prefix}-img-swipe-75"), "75%", (left_ratio - 0.75).abs() < 0.05, t)
                                    .on_press(|s: &mut ForgeAppState| s.image_diff_swipe = 0.75),
                            ),
                    )
                    .child(
                        row()
                            .w_full()
                            .h(stack_h)
                            .border(1.0, c(t.border))
                            .radius(t.radius_sm)
                            .clip_soft(0.0)
                            .child(
                                el().grow(left_ratio)
                                    .min_w(0.0)
                                    .h_full()
                                    .padding(8.0)
                                    .fill(c(t.bg_subtle))
                                    .child(el().w_full().h_full().pixels_fit(&old_i.pixels, SurfaceFit::Fit)),
                            )
                            .child(
                                el().key(format!("{prefix}-img-swipe-divider"))
                                    .w(6.0)
                                    .h_full()
                                    .shrink_by(0.0)
                                    .fill(c(t.accent))
                                    .cursor(Cursor::ResizeColumn)
                                    .on_drag(|s: &mut ForgeAppState, drag: &mut Drag, _tx: &mut Tx| {
                                        match drag.phase {
                                            Phase::Down => drag.data = s.image_diff_swipe,
                                            Phase::Move => {
                                                let w = (s.window_size[0] * 0.5).max(240.0);
                                                s.image_diff_swipe = (drag.data + drag.dx / w).clamp(0.1, 0.9);
                                            }
                                            Phase::Up => {}
                                        }
                                    }),
                            )
                            .child(
                                el().grow(right_ratio)
                                    .min_w(0.0)
                                    .h_full()
                                    .padding(8.0)
                                    .fill(c(t.bg_subtle))
                                    .child(el().w_full().h_full().pixels_fit(&new_i.pixels, SurfaceFit::Fit)),
                            ),
                    );
            }
            ImageDiffMode::Onion => {
                let op = s.image_diff_opacity.clamp(0.0, 1.0);
                let pct = (op * 100.0).round() as i32;
                let stack = el()
                    .w_full()
                    .h(stack_h)
                    .padding(10.0)
                    .radius(t.radius_sm)
                    .border(1.0, c(t.border))
                    .fill(c(t.bg_subtle))
                    .child(
                        el().w_full()
                            .h_full()
                            .child(el().w_full().h_full().pixels_fit(&old_i.pixels, SurfaceFit::Fit))
                            .child(
                                el().absolute(0.0, 0.0)
                                    .w_full()
                                    .h_full()
                                    .opacity(op)
                                    .pixels_fit(&new_i.pixels, SurfaceFit::Fit),
                            ),
                    );
                img_col = img_col
                    .child(
                        row()
                            .w_full()
                            .flex_wrap()
                            .gap(6.0)
                            .items_center()
                            .child(
                                text(s.i18n.t_with(
                                    s.locale,
                                    "diff.onionLabel",
                                    &[("percent", &pct.to_string())],
                                ))
                                .font(type_::LABEL)
                                .color(c(t.text_muted)),
                            )
                            .child(
                                control_btn(format!("{prefix}-img-op-25"), "25%", (op - 0.25).abs() < 0.05, t)
                                    .on_press(|s: &mut ForgeAppState| s.image_diff_opacity = 0.25),
                            )
                            .child(
                                control_btn(format!("{prefix}-img-op-50"), "50%", (op - 0.50).abs() < 0.05, t)
                                    .on_press(|s: &mut ForgeAppState| s.image_diff_opacity = 0.50),
                            )
                            .child(
                                control_btn(format!("{prefix}-img-op-75"), "75%", (op - 0.75).abs() < 0.05, t)
                                    .on_press(|s: &mut ForgeAppState| s.image_diff_opacity = 0.75),
                            ),
                    )
                    .child(stack);
            }
        },
    }

    img_col
}
