use ratatui::style::{Color, Modifier, Style};

/// GitHub-dark inspired palette matching `src/styles/tokens.css`
pub const BG_CANVAS: Color = Color::Rgb(13, 17, 23);
pub const BG_SIDEBAR: Color = Color::Rgb(19, 24, 32);
pub const BG_PANEL: Color = Color::Rgb(22, 27, 34);
pub const BG_SELECTED: Color = Color::Rgb(31, 51, 82);

pub const BORDER_DEFAULT: Color = Color::Rgb(48, 54, 61);
pub const BORDER_ACTIVE: Color = Color::Rgb(88, 166, 255);

pub const TEXT_PRIMARY: Color = Color::Rgb(230, 237, 243);
pub const TEXT_SECONDARY: Color = Color::Rgb(157, 167, 179);
pub const TEXT_MUTED: Color = Color::Rgb(145, 152, 161);
pub const TEXT_ACCENT: Color = Color::Rgb(108, 182, 255);

pub const ACCENT_GREEN: Color = Color::Rgb(35, 134, 54);
pub const ACCENT_BLUE: Color = Color::Rgb(88, 166, 255);
pub const WARN_YELLOW: Color = Color::Rgb(210, 153, 34);
pub const DANGER_RED: Color = Color::Rgb(248, 81, 73);

pub const DIFF_ADD_FG: Color = Color::Rgb(63, 185, 80);
pub const DIFF_ADD_BG: Color = Color::Rgb(18, 38, 30);
pub const DIFF_DEL_FG: Color = Color::Rgb(255, 123, 114);
pub const DIFF_DEL_BG: Color = Color::Rgb(45, 22, 26);
pub const DIFF_META_FG: Color = Color::Rgb(121, 192, 255);

pub fn border_style(active: bool) -> Style {
    if active {
        Style::default().fg(BORDER_ACTIVE)
    } else {
        Style::default().fg(BORDER_DEFAULT)
    }
}

pub fn highlight_style() -> Style {
    Style::default()
        .bg(BG_SELECTED)
        .fg(TEXT_PRIMARY)
        .add_modifier(Modifier::BOLD)
}
