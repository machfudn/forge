use rune::shape::{LineCap, Path, Shape};
use rune::{el, Color, El};

#[allow(dead_code)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Icon {
    Branch,
    ChevronDown,
    ChevronUp,
    ChevronRight,
    Code,
    Terminal,
    Folder,
    Archive,
    Sliders,
    Refresh,
    DotsHorizontal,
    Settings,
    Sparkles,
    Search,
    Close,
    Check,
    Plus,
    Minus,
    Trash,
    Copy,
    ExternalLink,
    Eye,
    EyeOff,
    Pin,
    Tag,
    AlertTriangle,
    Info,
    Undo,
    Swap,
    User,
    Actions,
    Cloud,
    CloudCheck,
    Upload,
    Download,
    ArrowUp,
    ArrowDown,
    File,
    Pencil,
    Shield,
    Lock,
    Key,
    Cpu,
    Palette,
    GitCompare,
    History,
    SplitRight,
    SplitDown,
    MoreVertical,
    GitHub,
    GitLab,
    Bitbucket,
    Azure,
    LocalRepo,
}

fn to_color(v: [f32; 4]) -> Color {
    Color::srgba_u8(
        (v[0].clamp(0.0, 1.0) * 255.0) as u8,
        (v[1].clamp(0.0, 1.0) * 255.0) as u8,
        (v[2].clamp(0.0, 1.0) * 255.0) as u8,
        (v[3].clamp(0.0, 1.0) * 255.0) as u8,
    )
}

fn circle(cx: f32, cy: f32, r: f32) -> Path {
    let k = r * 0.5522848;
    Path::new()
        .move_to([cx + r, cy])
        .cubic_to([cx + r, cy + k], [cx + k, cy + r], [cx, cy + r])
        .cubic_to([cx - k, cy + r], [cx - r, cy + k], [cx - r, cy])
        .cubic_to([cx - r, cy - k], [cx - k, cy - r], [cx, cy - r])
        .cubic_to([cx + k, cy - r], [cx + r, cy - k], [cx + r, cy])
        .close()
}

pub fn icon(kind: Icon, size: f32, color_rgba: [f32; 4]) -> El {
    let s = size / 16.0;
    let sw = (1.5 * s).max(1.1);
    let col = to_color(color_rgba);
    let mut shape = Shape::new();

    let p = |x: f32, y: f32| -> [f32; 2] { [x * s, y * s] };

    match kind {
        Icon::Branch => {
            shape = shape
                .stroke_path(&circle(4.5 * s, 3.5 * s, 1.8 * s), sw, LineCap::Round, col)
                .stroke_path(&circle(11.5 * s, 4.5 * s, 1.8 * s), sw, LineCap::Round, col)
                .stroke_path(&circle(4.5 * s, 12.5 * s, 1.8 * s), sw, LineCap::Round, col)
                .stroke_path(
                    &Path::new().move_to(p(4.5, 5.3)).line_to(p(4.5, 10.7)),
                    sw,
                    LineCap::Round,
                    col,
                )
                .stroke_path(
                    &Path::new()
                        .move_to(p(11.5, 6.3))
                        .cubic_to(p(11.5, 9.2), p(4.5, 7.6), p(4.5, 10.7)),
                    sw,
                    LineCap::Round,
                    col,
                );
        }
        Icon::ChevronDown => {
            shape = shape.stroke_path(
                &Path::new()
                    .move_to(p(4.0, 6.0))
                    .line_to(p(8.0, 10.0))
                    .line_to(p(12.0, 6.0)),
                sw,
                LineCap::Round,
                col,
            );
        }
        Icon::ChevronUp => {
            shape = shape.stroke_path(
                &Path::new()
                    .move_to(p(4.0, 10.0))
                    .line_to(p(8.0, 6.0))
                    .line_to(p(12.0, 10.0)),
                sw,
                LineCap::Round,
                col,
            );
        }
        Icon::ChevronRight => {
            shape = shape.stroke_path(
                &Path::new()
                    .move_to(p(6.0, 4.0))
                    .line_to(p(10.0, 8.0))
                    .line_to(p(6.0, 12.0)),
                sw,
                LineCap::Round,
                col,
            );
        }
        Icon::Code => {
            shape = shape
                .stroke_path(
                    &Path::new()
                        .move_to(p(5.2, 4.2))
                        .line_to(p(1.8, 8.0))
                        .line_to(p(5.2, 11.8)),
                    sw,
                    LineCap::Round,
                    col,
                )
                .stroke_path(
                    &Path::new()
                        .move_to(p(10.8, 4.2))
                        .line_to(p(14.2, 8.0))
                        .line_to(p(10.8, 11.8)),
                    sw,
                    LineCap::Round,
                    col,
                )
                .stroke_path(
                    &Path::new().move_to(p(9.2, 3.2)).line_to(p(6.8, 12.8)),
                    sw,
                    LineCap::Round,
                    col,
                );
        }
        Icon::Terminal => {
            shape = shape
                .stroke_path(
                    &Path::new()
                        .move_to(p(2.0, 3.0))
                        .line_to(p(14.0, 3.0))
                        .line_to(p(14.0, 13.0))
                        .line_to(p(2.0, 13.0))
                        .close(),
                    sw,
                    LineCap::Round,
                    col,
                )
                .stroke_path(
                    &Path::new()
                        .move_to(p(4.2, 6.2))
                        .line_to(p(6.8, 8.2))
                        .line_to(p(4.2, 10.2)),
                    sw,
                    LineCap::Round,
                    col,
                )
                .stroke_path(
                    &Path::new().move_to(p(8.2, 10.2)).line_to(p(11.6, 10.2)),
                    sw,
                    LineCap::Round,
                    col,
                );
        }
        Icon::Folder => {
            shape = shape.stroke_path(
                &Path::new()
                    .move_to(p(2.0, 3.5))
                    .line_to(p(6.2, 3.5))
                    .line_to(p(7.8, 5.2))
                    .line_to(p(14.0, 5.2))
                    .line_to(p(14.0, 12.8))
                    .line_to(p(2.0, 12.8))
                    .close(),
                sw,
                LineCap::Round,
                col,
            );
        }
        Icon::Archive => {
            shape = shape
                .stroke_path(
                    &Path::new()
                        .move_to(p(2.0, 3.0))
                        .line_to(p(14.0, 3.0))
                        .line_to(p(14.0, 6.2))
                        .line_to(p(2.0, 6.2))
                        .close(),
                    sw,
                    LineCap::Round,
                    col,
                )
                .stroke_path(
                    &Path::new()
                        .move_to(p(3.0, 6.2))
                        .line_to(p(3.0, 13.0))
                        .line_to(p(13.0, 13.0))
                        .line_to(p(13.0, 6.2)),
                    sw,
                    LineCap::Round,
                    col,
                )
                .stroke_path(
                    &Path::new().move_to(p(6.2, 9.2)).line_to(p(9.8, 9.2)),
                    sw,
                    LineCap::Round,
                    col,
                );
        }
        Icon::Sliders => {
            shape = shape
                .stroke_path(&Path::new().move_to(p(2.0, 4.5)).line_to(p(14.0, 4.5)), sw, LineCap::Round, col)
                .stroke_path(&Path::new().move_to(p(2.0, 8.0)).line_to(p(14.0, 8.0)), sw, LineCap::Round, col)
                .stroke_path(&Path::new().move_to(p(2.0, 11.5)).line_to(p(14.0, 11.5)), sw, LineCap::Round, col)
                .fill_path(&circle(5.5 * s, 4.5 * s, 1.8 * s), col)
                .fill_path(&circle(10.5 * s, 8.0 * s, 1.8 * s), col)
                .fill_path(&circle(6.5 * s, 11.5 * s, 1.8 * s), col);
        }
        Icon::Refresh => {
            shape = shape
                .stroke_path(
                    &Path::new()
                        .move_to(p(13.0, 6.5))
                        .cubic_to(p(12.2, 3.6), p(9.2, 2.2), p(6.2, 3.0))
                        .cubic_to(p(3.5, 3.8), p(2.4, 6.8), p(3.2, 9.4)),
                    sw,
                    LineCap::Round,
                    col,
                )
                .stroke_path(
                    &Path::new()
                        .move_to(p(10.8, 6.5))
                        .line_to(p(13.3, 6.5))
                        .line_to(p(13.3, 4.0)),
                    sw,
                    LineCap::Round,
                    col,
                )
                .stroke_path(
                    &Path::new()
                        .move_to(p(3.0, 9.5))
                        .cubic_to(p(3.8, 12.4), p(6.8, 13.8), p(9.8, 13.0))
                        .cubic_to(p(12.2, 12.3), p(13.4, 10.2), p(13.1, 8.2)),
                    sw,
                    LineCap::Round,
                    col,
                )
                .stroke_path(
                    &Path::new()
                        .move_to(p(5.2, 9.5))
                        .line_to(p(2.7, 9.5))
                        .line_to(p(2.7, 12.0)),
                    sw,
                    LineCap::Round,
                    col,
                );
        }
        Icon::DotsHorizontal => {
            shape = shape
                .fill_path(&circle(3.2 * s, 8.0 * s, 1.4 * s), col)
                .fill_path(&circle(8.0 * s, 8.0 * s, 1.4 * s), col)
                .fill_path(&circle(12.8 * s, 8.0 * s, 1.4 * s), col);
        }
        Icon::Settings => {
            shape = shape
                .stroke_path(&circle(8.0 * s, 8.0 * s, 2.5 * s), sw, LineCap::Round, col)
                .stroke_path(&circle(8.0 * s, 8.0 * s, 5.4 * s), sw, LineCap::Round, col)
                .stroke_path(&Path::new().move_to(p(8.0, 1.5)).line_to(p(8.0, 2.8)), sw, LineCap::Round, col)
                .stroke_path(&Path::new().move_to(p(8.0, 13.2)).line_to(p(8.0, 14.5)), sw, LineCap::Round, col)
                .stroke_path(&Path::new().move_to(p(1.5, 8.0)).line_to(p(2.8, 8.0)), sw, LineCap::Round, col)
                .stroke_path(&Path::new().move_to(p(13.2, 8.0)).line_to(p(14.5, 8.0)), sw, LineCap::Round, col);
        }
        Icon::Sparkles => {
            shape = shape
                .fill_path(
                    &Path::new()
                        .move_to(p(8.0, 1.8))
                        .line_to(p(9.6, 6.4))
                        .line_to(p(14.2, 8.0))
                        .line_to(p(9.6, 9.6))
                        .line_to(p(8.0, 14.2))
                        .line_to(p(6.4, 9.6))
                        .line_to(p(1.8, 8.0))
                        .line_to(p(6.4, 6.4))
                        .close(),
                    col,
                );
        }
        Icon::Search => {
            shape = shape
                .stroke_path(&circle(6.8 * s, 6.8 * s, 4.2 * s), sw, LineCap::Round, col)
                .stroke_path(&Path::new().move_to(p(10.0, 10.0)).line_to(p(13.8, 13.8)), sw, LineCap::Round, col);
        }
        Icon::Close => {
            shape = shape
                .stroke_path(&Path::new().move_to(p(4.0, 4.0)).line_to(p(12.0, 12.0)), sw, LineCap::Round, col)
                .stroke_path(&Path::new().move_to(p(12.0, 4.0)).line_to(p(4.0, 12.0)), sw, LineCap::Round, col);
        }
        Icon::Check => {
            shape = shape.stroke_path(
                &Path::new()
                    .move_to(p(3.2, 8.4))
                    .line_to(p(6.6, 11.8))
                    .line_to(p(13.0, 4.5)),
                sw * 1.15,
                LineCap::Round,
                col,
            );
        }
        Icon::Plus => {
            shape = shape
                .stroke_path(&Path::new().move_to(p(8.0, 3.0)).line_to(p(8.0, 13.0)), sw, LineCap::Round, col)
                .stroke_path(&Path::new().move_to(p(3.0, 8.0)).line_to(p(13.0, 8.0)), sw, LineCap::Round, col);
        }
        Icon::Minus => {
            shape = shape.stroke_path(&Path::new().move_to(p(3.0, 8.0)).line_to(p(13.0, 8.0)), sw, LineCap::Round, col);
        }
        Icon::Trash => {
            shape = shape
                .stroke_path(&Path::new().move_to(p(2.5, 4.2)).line_to(p(13.5, 4.2)), sw, LineCap::Round, col)
                .stroke_path(&Path::new().move_to(p(6.0, 2.5)).line_to(p(10.0, 2.5)), sw, LineCap::Round, col)
                .stroke_path(
                    &Path::new()
                        .move_to(p(4.0, 4.2))
                        .line_to(p(4.6, 13.4))
                        .line_to(p(11.4, 13.4))
                        .line_to(p(12.0, 4.2)),
                    sw,
                    LineCap::Round,
                    col,
                )
                .stroke_path(&Path::new().move_to(p(6.8, 6.8)).line_to(p(6.8, 11.0)), sw, LineCap::Round, col)
                .stroke_path(&Path::new().move_to(p(9.2, 6.8)).line_to(p(9.2, 11.0)), sw, LineCap::Round, col);
        }
        Icon::Copy => {
            shape = shape
                .stroke_path(
                    &Path::new()
                        .move_to(p(5.5, 5.5))
                        .line_to(p(13.2, 5.5))
                        .line_to(p(13.2, 13.5))
                        .line_to(p(5.5, 13.5))
                        .close(),
                    sw,
                    LineCap::Round,
                    col,
                )
                .stroke_path(
                    &Path::new()
                        .move_to(p(3.0, 10.5))
                        .line_to(p(3.0, 2.8))
                        .line_to(p(10.5, 2.8)),
                    sw,
                    LineCap::Round,
                    col,
                );
        }
        Icon::ExternalLink => {
            shape = shape
                .stroke_path(
                    &Path::new()
                        .move_to(p(9.0, 3.0))
                        .line_to(p(13.0, 3.0))
                        .line_to(p(13.0, 7.0)),
                    sw,
                    LineCap::Round,
                    col,
                )
                .stroke_path(&Path::new().move_to(p(7.5, 8.5)).line_to(p(13.0, 3.0)), sw, LineCap::Round, col)
                .stroke_path(
                    &Path::new()
                        .move_to(p(12.5, 9.5))
                        .line_to(p(12.5, 13.2))
                        .line_to(p(2.8, 13.2))
                        .line_to(p(2.8, 3.5))
                        .line_to(p(6.5, 3.5)),
                    sw,
                    LineCap::Round,
                    col,
                );
        }
        Icon::Eye => {
            shape = shape
                .stroke_path(
                    &Path::new()
                        .move_to(p(1.8, 8.0))
                        .cubic_to(p(4.2, 4.0), p(11.8, 4.0), p(14.2, 8.0))
                        .cubic_to(p(11.8, 12.0), p(4.2, 12.0), p(1.8, 8.0))
                        .close(),
                    sw,
                    LineCap::Round,
                    col,
                )
                .fill_path(&circle(8.0 * s, 8.0 * s, 1.9 * s), col);
        }
        Icon::EyeOff => {
            shape = shape
                .stroke_path(
                    &Path::new()
                        .move_to(p(1.8, 8.0))
                        .cubic_to(p(4.2, 4.0), p(11.8, 4.0), p(14.2, 8.0))
                        .cubic_to(p(11.8, 12.0), p(4.2, 12.0), p(1.8, 8.0))
                        .close(),
                    sw,
                    LineCap::Round,
                    col,
                )
                .stroke_path(&Path::new().move_to(p(2.4, 2.4)).line_to(p(13.6, 13.6)), sw * 1.1, LineCap::Round, col);
        }
        Icon::Pin => {
            shape = shape
                .stroke_path(
                    &Path::new()
                        .move_to(p(5.0, 2.5))
                        .line_to(p(11.0, 2.5))
                        .line_to(p(10.0, 7.2))
                        .line_to(p(12.2, 9.5))
                        .line_to(p(3.8, 9.5))
                        .line_to(p(6.0, 7.2))
                        .close(),
                    sw,
                    LineCap::Round,
                    col,
                )
                .stroke_path(&Path::new().move_to(p(8.0, 9.5)).line_to(p(8.0, 14.0)), sw, LineCap::Round, col);
        }
        Icon::Tag => {
            shape = shape
                .stroke_path(
                    &Path::new()
                        .move_to(p(2.5, 2.5))
                        .line_to(p(8.2, 2.5))
                        .line_to(p(13.8, 8.1))
                        .line_to(p(8.1, 13.8))
                        .line_to(p(2.5, 8.2))
                        .close(),
                    sw,
                    LineCap::Round,
                    col,
                )
                .fill_path(&circle(5.5 * s, 5.5 * s, 1.1 * s), col);
        }
        Icon::AlertTriangle => {
            shape = shape
                .stroke_path(
                    &Path::new()
                        .move_to(p(8.0, 2.2))
                        .line_to(p(14.2, 13.2))
                        .line_to(p(1.8, 13.2))
                        .close(),
                    sw,
                    LineCap::Round,
                    col,
                )
                .stroke_path(&Path::new().move_to(p(8.0, 6.2)).line_to(p(8.0, 9.6)), sw, LineCap::Round, col)
                .fill_path(&circle(8.0 * s, 11.4 * s, 0.9 * s), col);
        }
        Icon::Info => {
            shape = shape
                .stroke_path(&circle(8.0 * s, 8.0 * s, 6.0 * s), sw, LineCap::Round, col)
                .stroke_path(&Path::new().move_to(p(8.0, 7.2)).line_to(p(8.0, 11.5)), sw, LineCap::Round, col)
                .fill_path(&circle(8.0 * s, 4.9 * s, 0.9 * s), col);
        }
        Icon::Undo => {
            shape = shape
                .stroke_path(
                    &Path::new()
                        .move_to(p(5.0, 3.5))
                        .line_to(p(2.2, 6.2))
                        .line_to(p(5.0, 8.9)),
                    sw,
                    LineCap::Round,
                    col,
                )
                .stroke_path(
                    &Path::new()
                        .move_to(p(2.5, 6.2))
                        .line_to(p(9.8, 6.2))
                        .cubic_to(p(12.8, 6.2), p(13.8, 8.0), p(13.8, 9.8))
                        .cubic_to(p(13.8, 11.6), p(12.5, 13.0), p(9.8, 13.0))
                        .line_to(p(5.5, 13.0)),
                    sw,
                    LineCap::Round,
                    col,
                );
        }
        Icon::Swap => {
            shape = shape
                .stroke_path(&Path::new().move_to(p(3.0, 5.5)).line_to(p(13.0, 5.5)), sw, LineCap::Round, col)
                .stroke_path(&Path::new().move_to(p(10.5, 3.2)).line_to(p(13.0, 5.5)).line_to(p(10.5, 7.8)), sw, LineCap::Round, col)
                .stroke_path(&Path::new().move_to(p(13.0, 10.5)).line_to(p(3.0, 10.5)), sw, LineCap::Round, col)
                .stroke_path(&Path::new().move_to(p(5.5, 8.2)).line_to(p(3.0, 10.5)).line_to(p(5.5, 12.8)), sw, LineCap::Round, col);
        }
        Icon::User => {
            shape = shape
                .stroke_path(&circle(8.0 * s, 5.2 * s, 2.8 * s), sw, LineCap::Round, col)
                .stroke_path(
                    &Path::new()
                        .move_to(p(2.8, 13.8))
                        .cubic_to(p(3.2, 10.2), p(12.8, 10.2), p(13.2, 13.8)),
                    sw,
                    LineCap::Round,
                    col,
                );
        }
        Icon::GitHub => {
            shape = shape
                .stroke_path(&circle(8.0 * s, 8.0 * s, 6.0 * s), sw, LineCap::Round, col)
                .fill_path(&circle(6.2 * s, 7.6 * s, 1.1 * s), col)
                .fill_path(&circle(9.8 * s, 7.6 * s, 1.1 * s), col)
                .stroke_path(
                    &Path::new()
                        .move_to(p(5.0, 4.8))
                        .line_to(p(6.4, 5.6))
                        .move_to(p(11.0, 4.8))
                        .line_to(p(9.6, 5.6)),
                    sw,
                    LineCap::Round,
                    col,
                );
        }
        Icon::GitLab => {
            shape = shape.stroke_path(
                &Path::new()
                    .move_to(p(8.0, 13.8))
                    .line_to(p(2.2, 8.2))
                    .line_to(p(4.0, 2.8))
                    .line_to(p(6.0, 7.0))
                    .line_to(p(10.0, 7.0))
                    .line_to(p(12.0, 2.8))
                    .line_to(p(13.8, 8.2))
                    .close(),
                sw,
                LineCap::Round,
                col,
            );
        }
        Icon::Bitbucket => {
            shape = shape
                .stroke_path(
                    &Path::new()
                        .move_to(p(2.5, 3.2))
                        .line_to(p(13.5, 3.2))
                        .line_to(p(12.0, 13.0))
                        .line_to(p(4.0, 13.0))
                        .close(),
                    sw,
                    LineCap::Round,
                    col,
                )
                .stroke_path(&circle(8.0 * s, 8.0 * s, 2.0 * s), sw, LineCap::Round, col);
        }
        Icon::Azure => {
            shape = shape.stroke_path(
                &Path::new()
                    .move_to(p(2.5, 6.0))
                    .line_to(p(9.8, 2.5))
                    .line_to(p(13.5, 5.0))
                    .line_to(p(13.5, 11.2))
                    .line_to(p(10.2, 13.5))
                    .line_to(p(2.5, 10.5))
                    .close(),
                sw,
                LineCap::Round,
                col,
            );
        }
        Icon::LocalRepo => {
            shape = shape.stroke_path(
                &Path::new()
                    .move_to(p(2.0, 3.5))
                    .line_to(p(6.2, 3.5))
                    .line_to(p(7.8, 5.2))
                    .line_to(p(14.0, 5.2))
                    .line_to(p(14.0, 12.8))
                    .line_to(p(2.0, 12.8))
                    .close(),
                sw,
                LineCap::Round,
                col,
            );
        }
        Icon::Actions => {
            shape = shape
                .stroke_path(&circle(8.0 * s, 8.0 * s, 6.0 * s), sw, LineCap::Round, col)
                .fill_path(
                    &Path::new()
                        .move_to(p(6.4, 5.1))
                        .line_to(p(11.4, 8.0))
                        .line_to(p(6.4, 10.9))
                        .close(),
                    col,
                );
        }
        Icon::Cloud => {
            shape = shape.stroke_path(
                &Path::new()
                    .move_to(p(4.4, 12.5))
                    .line_to(p(11.6, 12.5))
                    .cubic_to(p(13.6, 12.5), p(14.5, 10.8), p(14.0, 9.1))
                    .cubic_to(p(13.6, 7.8), p(12.4, 7.2), p(11.3, 7.2))
                    .cubic_to(p(10.8, 4.7), p(8.5, 3.4), p(6.2, 4.2))
                    .cubic_to(p(4.4, 4.8), p(3.5, 6.4), p(3.7, 8.0))
                    .cubic_to(p(2.2, 8.4), p(1.6, 10.0), p(2.2, 11.4))
                    .cubic_to(p(2.6, 12.1), p(3.5, 12.5), p(4.4, 12.5))
                    .close(),
                sw,
                LineCap::Round,
                col,
            );
        }
        Icon::CloudCheck => {
            shape = shape
                .stroke_path(
                    &Path::new()
                        .move_to(p(4.4, 12.5))
                        .line_to(p(11.6, 12.5))
                        .cubic_to(p(13.6, 12.5), p(14.5, 10.8), p(14.0, 9.1))
                        .cubic_to(p(13.6, 7.8), p(12.4, 7.2), p(11.3, 7.2))
                        .cubic_to(p(10.8, 4.7), p(8.5, 3.4), p(6.2, 4.2))
                        .cubic_to(p(4.4, 4.8), p(3.5, 6.4), p(3.7, 8.0))
                        .cubic_to(p(2.2, 8.4), p(1.6, 10.0), p(2.2, 11.4))
                        .cubic_to(p(2.6, 12.1), p(3.5, 12.5), p(4.4, 12.5))
                        .close(),
                    sw,
                    LineCap::Round,
                    col,
                )
                .stroke_path(
                    &Path::new()
                        .move_to(p(6.0, 9.3))
                        .line_to(p(7.5, 10.8))
                        .line_to(p(10.3, 7.8)),
                    sw,
                    LineCap::Round,
                    col,
                );
        }
        Icon::Upload => {
            shape = shape
                .stroke_path(&Path::new().move_to(p(8.0, 10.2)).line_to(p(8.0, 2.5)), sw, LineCap::Round, col)
                .stroke_path(
                    &Path::new()
                        .move_to(p(4.8, 5.6))
                        .line_to(p(8.0, 2.4))
                        .line_to(p(11.2, 5.6)),
                    sw,
                    LineCap::Round,
                    col,
                )
                .stroke_path(
                    &Path::new()
                        .move_to(p(2.5, 10.5))
                        .line_to(p(2.5, 13.4))
                        .line_to(p(13.5, 13.4))
                        .line_to(p(13.5, 10.5)),
                    sw,
                    LineCap::Round,
                    col,
                );
        }
        Icon::Download => {
            shape = shape
                .stroke_path(&Path::new().move_to(p(8.0, 2.4)).line_to(p(8.0, 10.2)), sw, LineCap::Round, col)
                .stroke_path(
                    &Path::new()
                        .move_to(p(4.8, 7.2))
                        .line_to(p(8.0, 10.4))
                        .line_to(p(11.2, 7.2)),
                    sw,
                    LineCap::Round,
                    col,
                )
                .stroke_path(
                    &Path::new()
                        .move_to(p(2.5, 10.8))
                        .line_to(p(2.5, 13.5))
                        .line_to(p(13.5, 13.5))
                        .line_to(p(13.5, 10.8)),
                    sw,
                    LineCap::Round,
                    col,
                );
        }
        Icon::ArrowUp => {
            shape = shape
                .stroke_path(&Path::new().move_to(p(8.0, 13.0)).line_to(p(8.0, 3.0)), sw, LineCap::Round, col)
                .stroke_path(
                    &Path::new()
                        .move_to(p(4.5, 6.5))
                        .line_to(p(8.0, 3.0))
                        .line_to(p(11.5, 6.5)),
                    sw,
                    LineCap::Round,
                    col,
                );
        }
        Icon::ArrowDown => {
            shape = shape
                .stroke_path(&Path::new().move_to(p(8.0, 3.0)).line_to(p(8.0, 13.0)), sw, LineCap::Round, col)
                .stroke_path(
                    &Path::new()
                        .move_to(p(4.5, 9.5))
                        .line_to(p(8.0, 13.0))
                        .line_to(p(11.5, 9.5)),
                    sw,
                    LineCap::Round,
                    col,
                );
        }
        Icon::File => {
            shape = shape
                .stroke_path(
                    &Path::new()
                        .move_to(p(3.0, 2.0))
                        .line_to(p(9.5, 2.0))
                        .line_to(p(13.0, 5.5))
                        .line_to(p(13.0, 14.0))
                        .line_to(p(3.0, 14.0))
                        .close(),
                    sw,
                    LineCap::Round,
                    col,
                )
                .stroke_path(
                    &Path::new()
                        .move_to(p(9.5, 2.0))
                        .line_to(p(9.5, 5.5))
                        .line_to(p(13.0, 5.5)),
                    sw,
                    LineCap::Round,
                    col,
                );
        }
        Icon::Pencil => {
            shape = shape
                .stroke_path(
                    &Path::new()
                        .move_to(p(11.2, 2.4))
                        .line_to(p(13.6, 4.8))
                        .line_to(p(5.4, 13.0))
                        .line_to(p(2.4, 13.6))
                        .line_to(p(3.0, 10.6))
                        .close(),
                    sw,
                    LineCap::Round,
                    col,
                )
                .stroke_path(&Path::new().move_to(p(9.4, 4.2)).line_to(p(11.8, 6.6)), sw, LineCap::Round, col);
        }
        Icon::Shield => {
            shape = shape.stroke_path(
                &Path::new()
                    .move_to(p(8.0, 1.8))
                    .line_to(p(13.5, 4.0))
                    .line_to(p(13.0, 9.2))
                    .cubic_to(p(12.6, 11.8), p(10.2, 13.5), p(8.0, 14.2))
                    .cubic_to(p(5.8, 13.5), p(3.4, 11.8), p(3.0, 9.2))
                    .line_to(p(2.5, 4.0))
                    .close(),
                sw,
                LineCap::Round,
                col,
            );
        }
        Icon::Lock => {
            shape = shape
                .stroke_path(
                    &Path::new()
                        .move_to(p(3.4, 7.2))
                        .line_to(p(12.6, 7.2))
                        .line_to(p(12.6, 13.8))
                        .line_to(p(3.4, 13.8))
                        .close(),
                    sw,
                    LineCap::Round,
                    col,
                )
                .stroke_path(
                    &Path::new()
                        .move_to(p(5.2, 7.2))
                        .line_to(p(5.2, 4.8))
                        .cubic_to(p(5.2, 2.8), p(10.8, 2.8), p(10.8, 4.8))
                        .line_to(p(10.8, 7.2)),
                    sw,
                    LineCap::Round,
                    col,
                );
        }
        Icon::Key => {
            shape = shape
                .stroke_path(&circle(5.2 * s, 10.6 * s, 2.7 * s), sw, LineCap::Round, col)
                .stroke_path(&Path::new().move_to(p(7.2, 8.6)).line_to(p(13.6, 2.2)), sw, LineCap::Round, col)
                .stroke_path(&Path::new().move_to(p(11.4, 4.4)).line_to(p(13.2, 6.2)), sw, LineCap::Round, col)
                .stroke_path(&Path::new().move_to(p(13.0, 2.8)).line_to(p(14.4, 4.2)), sw, LineCap::Round, col);
        }
        Icon::Cpu => {
            shape = shape
                .stroke_path(
                    &Path::new()
                        .move_to(p(4.0, 4.0))
                        .line_to(p(12.0, 4.0))
                        .line_to(p(12.0, 12.0))
                        .line_to(p(4.0, 12.0))
                        .close(),
                    sw,
                    LineCap::Round,
                    col,
                )
                .stroke_path(
                    &Path::new()
                        .move_to(p(6.4, 6.4))
                        .line_to(p(9.6, 6.4))
                        .line_to(p(9.6, 9.6))
                        .line_to(p(6.4, 9.6))
                        .close(),
                    sw,
                    LineCap::Round,
                    col,
                )
                .stroke_path(&Path::new().move_to(p(6.2, 1.8)).line_to(p(6.2, 4.0)), sw, LineCap::Round, col)
                .stroke_path(&Path::new().move_to(p(9.8, 1.8)).line_to(p(9.8, 4.0)), sw, LineCap::Round, col)
                .stroke_path(&Path::new().move_to(p(6.2, 12.0)).line_to(p(6.2, 14.2)), sw, LineCap::Round, col)
                .stroke_path(&Path::new().move_to(p(9.8, 12.0)).line_to(p(9.8, 14.2)), sw, LineCap::Round, col)
                .stroke_path(&Path::new().move_to(p(1.8, 6.2)).line_to(p(4.0, 6.2)), sw, LineCap::Round, col)
                .stroke_path(&Path::new().move_to(p(1.8, 9.8)).line_to(p(4.0, 9.8)), sw, LineCap::Round, col)
                .stroke_path(&Path::new().move_to(p(12.0, 6.2)).line_to(p(14.2, 6.2)), sw, LineCap::Round, col)
                .stroke_path(&Path::new().move_to(p(12.0, 9.8)).line_to(p(14.2, 9.8)), sw, LineCap::Round, col);
        }
        Icon::Palette => {
            shape = shape
                .stroke_path(&circle(8.0 * s, 8.0 * s, 5.8 * s), sw, LineCap::Round, col)
                .fill_path(&circle(5.5 * s, 6.5 * s, 1.1 * s), col)
                .fill_path(&circle(8.4 * s, 5.0 * s, 1.1 * s), col)
                .fill_path(&circle(10.8 * s, 7.6 * s, 1.1 * s), col)
                .fill_path(&circle(6.8 * s, 10.6 * s, 1.2 * s), col);
        }
        Icon::GitCompare => {
            shape = shape
                .stroke_path(&circle(4.5 * s, 4.5 * s, 2.0 * s), sw, LineCap::Round, col)
                .stroke_path(&circle(11.5 * s, 11.5 * s, 2.0 * s), sw, LineCap::Round, col)
                .stroke_path(
                    &Path::new()
                        .move_to(p(4.5, 6.5))
                        .line_to(p(4.5, 9.5))
                        .cubic_to(p(4.5, 11.2), p(6.0, 11.5), p(9.5, 11.5)),
                    sw,
                    LineCap::Round,
                    col,
                )
                .stroke_path(
                    &Path::new()
                        .move_to(p(11.5, 9.5))
                        .line_to(p(11.5, 6.5))
                        .cubic_to(p(11.5, 4.8), p(10.0, 4.5), p(6.5, 4.5)),
                    sw,
                    LineCap::Round,
                    col,
                );
        }
        Icon::History => {
            shape = shape
                .stroke_path(
                    &Path::new()
                        .move_to(p(3.0, 5.5))
                        .cubic_to(p(4.2, 3.0), p(7.6, 2.0), p(10.6, 3.0))
                        .cubic_to(p(13.4, 4.0), p(14.5, 7.4), p(13.2, 10.6))
                        .cubic_to(p(12.0, 13.4), p(8.4, 14.4), p(5.4, 13.0))
                        .cubic_to(p(3.6, 12.2), p(2.6, 10.4), p(2.5, 8.5)),
                    sw,
                    LineCap::Round,
                    col,
                )
                .stroke_path(
                    &Path::new()
                        .move_to(p(2.2, 3.2))
                        .line_to(p(2.8, 5.8))
                        .line_to(p(5.4, 5.2)),
                    sw,
                    LineCap::Round,
                    col,
                )
                .stroke_path(
                    &Path::new()
                        .move_to(p(8.0, 5.0))
                        .line_to(p(8.0, 8.3))
                        .line_to(p(10.6, 9.8)),
                    sw,
                    LineCap::Round,
                    col,
                );
        }
        Icon::SplitRight => {
            shape = shape
                .stroke_path(
                    &Path::new()
                        .move_to(p(2.2, 3.0))
                        .line_to(p(13.8, 3.0))
                        .line_to(p(13.8, 13.0))
                        .line_to(p(2.2, 13.0))
                        .close(),
                    sw,
                    LineCap::Round,
                    col,
                )
                .stroke_path(
                    &Path::new().move_to(p(8.0, 3.0)).line_to(p(8.0, 13.0)),
                    sw,
                    LineCap::Round,
                    col,
                );
        }
        Icon::SplitDown => {
            shape = shape
                .stroke_path(
                    &Path::new()
                        .move_to(p(2.2, 3.0))
                        .line_to(p(13.8, 3.0))
                        .line_to(p(13.8, 13.0))
                        .line_to(p(2.2, 13.0))
                        .close(),
                    sw,
                    LineCap::Round,
                    col,
                )
                .stroke_path(
                    &Path::new().move_to(p(2.2, 8.0)).line_to(p(13.8, 8.0)),
                    sw,
                    LineCap::Round,
                    col,
                );
        }
        Icon::MoreVertical => {
            shape = shape
                .fill_path(&circle(8.0 * s, 3.5 * s, 1.15 * s), col)
                .fill_path(&circle(8.0 * s, 8.0 * s, 1.15 * s), col)
                .fill_path(&circle(8.0 * s, 12.5 * s, 1.15 * s), col);
        }
    }

    el::canvas(shape).w(size).h(size)
}
