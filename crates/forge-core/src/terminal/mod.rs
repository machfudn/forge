pub mod shells;

pub use alacritty_terminal::selection::SelectionType;
pub use shells::{
    default_os_monospace_font, detect_system_shells, find_in_path, pick_profile,
    resolve_effective_font_family, resolve_shell_profiles, AvailableShell, ShellIconKind,
    ShellProfile, TerminalCursorStyle, TerminalSettings,
};

use alacritty_terminal::event::{Event as AlacEvent, EventListener};
use alacritty_terminal::grid::Dimensions;
use alacritty_terminal::index::{Column, Direction, Line, Point, Side};
use alacritty_terminal::selection::Selection;
use alacritty_terminal::term::cell::Flags;
use alacritty_terminal::term::search::{Match, RegexIter, RegexSearch};
use alacritty_terminal::term::{Config as TermConfig, Term, TermMode};
use alacritty_terminal::vte::ansi::{Color, NamedColor, Processor};
use portable_pty::{native_pty_system, Child as PtyChild, CommandBuilder, MasterPty, PtySize};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex};

/// Events pushed from PTY sessions to the UI thread over a single shared channel.
#[derive(Debug, Clone)]
pub enum TerminalEvent {
    Wake { session_id: String },
    TitleChanged { session_id: String, title: String },
    CwdChanged { session_id: String, cwd: String },
    Bell { session_id: String },
    ClipboardStore { session_id: String, text: String },
    Exited { session_id: String, exit_code: i32 },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TermColor {
    DefaultFg,
    DefaultBg,
    Indexed(u8),
    Rgb(u8, u8, u8),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TermCell {
    pub c: char,
    pub fg: TermColor,
    pub bg: TermColor,
    pub bold: bool,
    pub italic: bool,
    pub underline: bool,
    pub strikethrough: bool,
    pub dim: bool,
    pub inverse: bool,
    pub wide: bool,
    pub wide_spacer: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TermCursor {
    pub col: usize,
    pub row: usize,
    pub visible: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TermLink {
    pub target: String,
    pub is_url: bool,
    pub col_start: usize,
    pub col_end: usize,
    pub row: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TermSearchHighlight {
    pub row: usize,
    pub col_start: usize,
    pub col_end: usize,
    pub is_active: bool,
}

#[derive(Debug, Clone)]
pub struct TermSnapshot {
    pub cols: usize,
    pub rows: usize,
    pub display_offset: usize,
    pub history_size: usize,
    pub cells: Vec<TermCell>,
    pub cursor: TermCursor,
    pub app_cursor_mode: bool,
    pub bracketed_paste: bool,
    pub mouse_mode: bool,
    pub alt_screen: bool,
    /// Selection highlights as `(row, col_start, col_end)` in viewport coordinates.
    pub selection_ranges: Vec<(usize, usize, usize)>,
    pub search_highlights: Vec<TermSearchHighlight>,
    pub search_match_count: usize,
    pub search_active_idx: usize,
    pub has_selection: bool,
}

struct TermSize {
    cols: usize,
    rows: usize,
}

impl Dimensions for TermSize {
    fn total_lines(&self) -> usize {
        self.rows
    }

    fn screen_lines(&self) -> usize {
        self.rows
    }

    fn columns(&self) -> usize {
        self.cols
    }
}

#[derive(Clone)]
struct ForgeEventListener {
    session_id: String,
    tx: Sender<TerminalEvent>,
    writer: Arc<Mutex<Option<Box<dyn Write + Send>>>>,
}

impl EventListener for ForgeEventListener {
    fn send_event(&self, event: AlacEvent) {
        match event {
            AlacEvent::Wakeup => {
                let _ = self.tx.send(TerminalEvent::Wake {
                    session_id: self.session_id.clone(),
                });
            }
            AlacEvent::Title(title) => {
                let _ = self.tx.send(TerminalEvent::TitleChanged {
                    session_id: self.session_id.clone(),
                    title,
                });
            }
            AlacEvent::ResetTitle => {
                let _ = self.tx.send(TerminalEvent::TitleChanged {
                    session_id: self.session_id.clone(),
                    title: String::new(),
                });
            }
            AlacEvent::Bell => {
                let _ = self.tx.send(TerminalEvent::Bell {
                    session_id: self.session_id.clone(),
                });
            }
            AlacEvent::ClipboardStore(_, text) => {
                let _ = self.tx.send(TerminalEvent::ClipboardStore {
                    session_id: self.session_id.clone(),
                    text,
                });
            }
            AlacEvent::PtyWrite(text) => {
                if let Ok(mut guard) = self.writer.lock() {
                    if let Some(w) = guard.as_mut() {
                        let _ = w.write_all(text.as_bytes());
                        let _ = w.flush();
                    }
                }
            }
            _ => {}
        }
    }
}

struct SearchState {
    matches: Vec<Match>,
    active_idx: usize,
}

struct PtySession {
    master: Mutex<Box<dyn MasterPty + Send>>,
    writer: Arc<Mutex<Option<Box<dyn Write + Send>>>>,
    child: Mutex<Option<Box<dyn PtyChild + Send + Sync>>>,
    term: Arc<Mutex<Term<ForgeEventListener>>>,
    search: Mutex<Option<SearchState>>,
    alive: Arc<AtomicBool>,
    cols: Mutex<usize>,
    rows: Mutex<usize>,
}

/// Manages multiple concurrent real-PTY terminal sessions backed by `alacritty_terminal`.
pub struct TerminalManager {
    sessions: Mutex<HashMap<String, Arc<PtySession>>>,
    cwds: Mutex<HashMap<String, PathBuf>>,
}

impl Default for TerminalManager {
    fn default() -> Self {
        Self::new()
    }
}

impl TerminalManager {
    pub fn new() -> Self {
        Self {
            sessions: Mutex::new(HashMap::new()),
            cwds: Mutex::new(HashMap::new()),
        }
    }

    pub fn list_available_shells() -> Vec<AvailableShell> {
        detect_system_shells()
            .into_iter()
            .map(|p| AvailableShell {
                id: p.id,
                label: p.label,
                path: p.path,
                is_installed: true,
                is_default: p.is_default,
            })
            .collect()
    }

    pub fn resolve_cwd(&self, session_id: &str, repo_fallback: &str) -> PathBuf {
        if let Ok(map) = self.cwds.lock() {
            if let Some(p) = map.get(session_id) {
                if p.exists() {
                    return p.clone();
                }
            }
        }
        let p = PathBuf::from(repo_fallback);
        if p.exists() {
            p
        } else {
            std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."))
        }
    }

    pub fn set_cwd(&self, session_id: &str, cwd: PathBuf) {
        if let Ok(mut map) = self.cwds.lock() {
            map.insert(session_id.to_string(), cwd);
        }
    }

    pub fn has_session(&self, session_id: &str) -> bool {
        self.sessions
            .lock()
            .map(|m| m.contains_key(session_id))
            .unwrap_or(false)
    }

    pub fn spawn_session(
        &self,
        session_id: &str,
        profile: &ShellProfile,
        cwd: &str,
        cols: u16,
        rows: u16,
        scrollback_lines: usize,
        event_tx: Sender<TerminalEvent>,
    ) -> Result<(), String> {
        // Kill any existing session with the same id first.
        let _ = self.kill_session(session_id);

        let cols = cols.max(10);
        let rows = rows.max(4);
        let pty_system = native_pty_system();
        let pair = pty_system
            .openpty(PtySize {
                rows,
                cols,
                pixel_width: 0,
                pixel_height: 0,
            })
            .map_err(|e| format!("Failed to open PTY: {e}"))?;

        let mut cmd = CommandBuilder::new(&profile.path);
        for arg in &profile.args {
            cmd.arg(arg);
        }

        let resolved_cwd = self.resolve_cwd(session_id, cwd);
        cmd.cwd(&resolved_cwd);
        cmd.env("TERM", "xterm-256color");
        cmd.env("COLORTERM", "truecolor");
        cmd.env("FORGE_TERMINAL", "1");
        for (k, v) in &profile.env {
            cmd.env(k, v);
        }

        let child = pair
            .slave
            .spawn_command(cmd)
            .map_err(|e| format!("Failed to spawn shell '{}': {e}", profile.path))?;
        drop(pair.slave);

        let mut reader = pair
            .master
            .try_clone_reader()
            .map_err(|e| format!("Failed to clone PTY reader: {e}"))?;
        let writer = pair
            .master
            .take_writer()
            .map_err(|e| format!("Failed to take PTY writer: {e}"))?;
        let writer_arc = Arc::new(Mutex::new(Some(writer)));

        let listener = ForgeEventListener {
            session_id: session_id.to_string(),
            tx: event_tx.clone(),
            writer: Arc::clone(&writer_arc),
        };

        let term_config = TermConfig {
            scrolling_history: scrollback_lines.clamp(1000, 50_000),
            ..TermConfig::default()
        };
        let term = Arc::new(Mutex::new(Term::new(
            term_config,
            &TermSize {
                cols: cols as usize,
                rows: rows as usize,
            },
            listener,
        )));

        let alive = Arc::new(AtomicBool::new(true));
        let session = Arc::new(PtySession {
            master: Mutex::new(pair.master),
            writer: writer_arc,
            child: Mutex::new(Some(child)),
            term: Arc::clone(&term),
            search: Mutex::new(None),
            alive: Arc::clone(&alive),
            cols: Mutex::new(cols as usize),
            rows: Mutex::new(rows as usize),
        });

        self.set_cwd(session_id, resolved_cwd);
        if let Ok(mut map) = self.sessions.lock() {
            map.insert(session_id.to_string(), Arc::clone(&session));
        }

        // Background PTY reader thread -> feeds alacritty_terminal + extracts OSC 7 CWD.
        let sid = session_id.to_string();
        let tx_reader = event_tx.clone();
        let session_for_exit = Arc::clone(&session);
        std::thread::spawn(move || {
            let mut processor: Processor = Processor::new();
            let mut buf = [0u8; 8192];
            let mut osc_buf: Vec<u8> = Vec::new();
            loop {
                match reader.read(&mut buf) {
                    Ok(0) => break,
                    Ok(n) => {
                        let chunk = &buf[..n];
                        // Parse OSC 7 CWD updates without interfering with VT processing.
                        for cwd in extract_osc7_cwds(&mut osc_buf, chunk) {
                            let _ = tx_reader.send(TerminalEvent::CwdChanged {
                                session_id: sid.clone(),
                                cwd,
                            });
                        }
                        if let Ok(mut t) = term.lock() {
                            processor.advance(&mut *t, chunk);
                        }
                        let _ = tx_reader.send(TerminalEvent::Wake {
                            session_id: sid.clone(),
                        });
                    }
                    Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
                    Err(_) => break,
                }
            }
            alive.store(false, Ordering::SeqCst);
            let exit_code = session_for_exit
                .child
                .lock()
                .ok()
                .and_then(|mut g| g.take())
                .and_then(|mut c| c.wait().ok())
                .map(|status| status.exit_code() as i32)
                .unwrap_or(0);
            let _ = tx_reader.send(TerminalEvent::Exited {
                session_id: sid,
                exit_code,
            });
        });

        Ok(())
    }

    fn get_session(&self, session_id: &str) -> Option<Arc<PtySession>> {
        self.sessions
            .lock()
            .ok()
            .and_then(|m| m.get(session_id).cloned())
    }

    pub fn write_bytes(&self, session_id: &str, data: &[u8]) -> Result<(), String> {
        let Some(session) = self.get_session(session_id) else {
            return Err(format!("Terminal session not found: {session_id}"));
        };
        if let Ok(mut guard) = session.writer.lock() {
            if let Some(w) = guard.as_mut() {
                w.write_all(data).map_err(|e| e.to_string())?;
                w.flush().map_err(|e| e.to_string())?;
            }
        }
        // Reset scrollback to bottom when the user types.
        if let Ok(mut term) = session.term.lock() {
            if term.grid().display_offset() > 0 {
                term.scroll_display(alacritty_terminal::grid::Scroll::Bottom);
            }
        }
        Ok(())
    }

    pub fn resize(&self, session_id: &str, cols: u16, rows: u16) -> Result<(), String> {
        let cols = cols.max(10);
        let rows = rows.max(4);
        let Some(session) = self.get_session(session_id) else {
            return Ok(());
        };
        let changed = {
            let mut c = session.cols.lock().unwrap_or_else(|e| e.into_inner());
            let mut r = session.rows.lock().unwrap_or_else(|e| e.into_inner());
            if *c == cols as usize && *r == rows as usize {
                false
            } else {
                *c = cols as usize;
                *r = rows as usize;
                true
            }
        };
        if !changed {
            return Ok(());
        }
        if let Ok(master) = session.master.lock() {
            let _ = master.resize(PtySize {
                rows,
                cols,
                pixel_width: 0,
                pixel_height: 0,
            });
        }
        if let Ok(mut term) = session.term.lock() {
            term.resize(TermSize {
                cols: cols as usize,
                rows: rows as usize,
            });
        }
        Ok(())
    }

    pub fn kill_session(&self, session_id: &str) -> Result<(), String> {
        let session_opt = self
            .sessions
            .lock()
            .ok()
            .and_then(|mut m| m.remove(session_id));
        if let Some(session) = session_opt {
            session.alive.store(false, Ordering::SeqCst);
            if let Ok(mut w) = session.writer.lock() {
                w.take();
            }
            if let Ok(mut child) = session.child.lock() {
                if let Some(mut c) = child.take() {
                    let _ = c.kill();
                }
            }
        }
        Ok(())
    }

    pub fn scroll_display(&self, session_id: &str, delta_lines: i32) {
        let Some(session) = self.get_session(session_id) else {
            return;
        };
        if let Ok(mut term) = session.term.lock() {
            term.scroll_display(alacritty_terminal::grid::Scroll::Delta(delta_lines));
        }
    }

    pub fn scroll_to_bottom(&self, session_id: &str) {
        let Some(session) = self.get_session(session_id) else {
            return;
        };
        if let Ok(mut term) = session.term.lock() {
            term.scroll_display(alacritty_terminal::grid::Scroll::Bottom);
        }
    }

    /// Jump directly to a specific `display_offset` (0 = bottom, `history_size` = oldest line).
    pub fn set_display_offset(&self, session_id: &str, target_offset: usize) {
        let Some(session) = self.get_session(session_id) else {
            return;
        };
        if let Ok(mut term) = session.term.lock() {
            let history = term.grid().history_size();
            let clamped = target_offset.min(history);
            let current = term.grid().display_offset();
            let delta = clamped as i32 - current as i32;
            if delta != 0 {
                term.scroll_display(alacritty_terminal::grid::Scroll::Delta(delta));
            }
        }
    }

    pub fn clear_screen(&self, session_id: &str) {
        let Some(session) = self.get_session(session_id) else {
            return;
        };
        if let Ok(mut term) = session.term.lock() {
            term.grid_mut().clear_history();
            term.selection = None;
        }
        // Ask the shell to repaint its prompt cleanly (FF / Ctrl+L).
        let _ = self.write_bytes(session_id, b"\x0c");
    }

    pub fn start_selection(
        &self,
        session_id: &str,
        col: usize,
        row: usize,
        sel_type: SelectionType,
    ) {
        let Some(session) = self.get_session(session_id) else {
            return;
        };
        if let Ok(mut term) = session.term.lock() {
            let point = viewport_to_point(&term, col, row);
            term.selection = Some(Selection::new(sel_type, point, Side::Left));
        }
    }

    pub fn update_selection(&self, session_id: &str, col: usize, row: usize) {
        let Some(session) = self.get_session(session_id) else {
            return;
        };
        if let Ok(mut term) = session.term.lock() {
            let point = viewport_to_point(&term, col, row);
            if let Some(ref mut sel) = term.selection {
                sel.update(point, Side::Right);
            }
        }
    }

    pub fn clear_selection(&self, session_id: &str) {
        let Some(session) = self.get_session(session_id) else {
            return;
        };
        if let Ok(mut term) = session.term.lock() {
            term.selection = None;
        }
    }

    pub fn select_all(&self, session_id: &str) {
        let Some(session) = self.get_session(session_id) else {
            return;
        };
        if let Ok(mut term) = session.term.lock() {
            let top = term.topmost_line();
            let bottom = term.bottommost_line();
            let last_col = Column(term.columns().saturating_sub(1));
            let mut sel = Selection::new(SelectionType::Simple, Point::new(top, Column(0)), Side::Left);
            sel.update(Point::new(bottom, last_col), Side::Right);
            term.selection = Some(sel);
        }
    }

    pub fn selected_text(&self, session_id: &str) -> Option<String> {
        let session = self.get_session(session_id)?;
        let term = session.term.lock().ok()?;
        let text = term.selection_to_string()?;
        if text.is_empty() { None } else { Some(text) }
    }

    pub fn set_search(&self, session_id: &str, query: &str, case_sensitive: bool) -> (usize, usize) {
        let Some(session) = self.get_session(session_id) else {
            return (0, 0);
        };
        let trimmed = query.to_string();
        if trimmed.is_empty() {
            if let Ok(mut s) = session.search.lock() {
                *s = None;
            }
            return (0, 0);
        }
        let pattern = if case_sensitive {
            escape_regex(&trimmed)
        } else {
            format!("(?i){}", escape_regex(&trimmed))
        };
        let Ok(mut dfas) = RegexSearch::new(&pattern) else {
            return (0, 0);
        };
        let Ok(mut term) = session.term.lock() else {
            return (0, 0);
        };
        let start = Point::new(term.topmost_line(), Column(0));
        let end = Point::new(term.bottommost_line(), Column(term.columns().saturating_sub(1)));
        let matches: Vec<Match> = RegexIter::new(start, end, Direction::Right, &term, &mut dfas).collect();
        let count = matches.len();
        let active_idx = if count > 0 { 0 } else { 0 };
        if let Some(m) = matches.first() {
            scroll_term_to_line(&mut term, m.start().line);
        }
        if let Ok(mut s) = session.search.lock() {
            *s = Some(SearchState {
                matches,
                active_idx,
            });
        }
        (if count > 0 { 1 } else { 0 }, count)
    }

    pub fn search_navigate(&self, session_id: &str, forward: bool) -> (usize, usize) {
        let Some(session) = self.get_session(session_id) else {
            return (0, 0);
        };
        let (target_line, idx, count) = {
            let Ok(mut s) = session.search.lock() else {
                return (0, 0);
            };
            let Some(state) = s.as_mut() else {
                return (0, 0);
            };
            let count = state.matches.len();
            if count == 0 {
                return (0, 0);
            }
            if forward {
                state.active_idx = (state.active_idx + 1) % count;
            } else {
                state.active_idx = (state.active_idx + count - 1) % count;
            }
            (state.matches[state.active_idx].start().line, state.active_idx, count)
        };
        if let Ok(mut term) = session.term.lock() {
            scroll_term_to_line(&mut term, target_line);
        }
        (idx + 1, count)
    }

    pub fn clear_search(&self, session_id: &str) {
        if let Some(session) = self.get_session(session_id) {
            if let Ok(mut s) = session.search.lock() {
                *s = None;
            }
        }
    }

    pub fn detect_link_at(&self, session_id: &str, col: usize, row: usize) -> Option<TermLink> {
        let session = self.get_session(session_id)?;
        let term = session.term.lock().ok()?;
        let cols = term.columns();
        let rows = term.screen_lines();
        if row >= rows || col >= cols {
            return None;
        }
        let point = viewport_to_point(&term, col, row);
        let grid = term.grid();
        let mut line_str = String::with_capacity(cols);
        for c in 0..cols {
            let cell = &grid[Point::new(point.line, Column(c))];
            if cell.flags.contains(Flags::WIDE_CHAR_SPACER) {
                continue;
            }
            line_str.push(cell.c);
        }

        // First check URLs (`https://...`, `http://...`).
        if let Some((start, end, url)) = find_token_at_col(&line_str, col, |tok| {
            tok.starts_with("https://") || tok.starts_with("http://")
        }) {
            return Some(TermLink {
                target: url.trim_end_matches(&[')', ']', ',', '.', ';', '"', '\''][..]).to_string(),
                is_url: true,
                col_start: start,
                col_end: end,
                row,
            });
        }

        // Then check existing file paths relative to session CWD.
        let cwd = self.cwds.lock().ok().and_then(|m| m.get(session_id).cloned());
        if let Some((start, end, raw_tok)) = find_token_at_col(&line_str, col, |tok| {
            tok.contains('/') || tok.contains('\\') || tok.contains('.')
        }) {
            let cleaned = raw_tok
                .trim_matches(&['"', '\'', '(', ')', '[', ']', ',', ';'][..]);
            // Strip optional `:line` or `:line:col` suffix.
            let path_part = strip_line_col_suffix(cleaned);
            if !path_part.is_empty() {
                let candidate = if Path::new(path_part).is_absolute() {
                    PathBuf::from(path_part)
                } else if let Some(ref base) = cwd {
                    base.join(path_part)
                } else {
                    PathBuf::from(path_part)
                };
                if candidate.exists() {
                    return Some(TermLink {
                        target: candidate.to_string_lossy().to_string(),
                        is_url: false,
                        col_start: start,
                        col_end: end,
                        row,
                    });
                }
            }
        }
        None
    }

    pub fn snapshot(&self, session_id: &str) -> Option<TermSnapshot> {
        let session = self.get_session(session_id)?;
        let term = session.term.lock().ok()?;
        let cols = term.columns();
        let rows = term.screen_lines();
        let grid = term.grid();
        let display_offset = grid.display_offset();
        let history_size = grid.history_size();
        let mode = *term.mode();

        let mut cells = Vec::with_capacity(cols * rows);
        let top_viewport_line = Line(-(display_offset as i32));
        for r in 0..rows {
            let line = Line(top_viewport_line.0 + r as i32);
            for c in 0..cols {
                let cell = &grid[Point::new(line, Column(c))];
                cells.push(TermCell {
                    c: cell.c,
                    fg: map_color(cell.fg),
                    bg: map_color(cell.bg),
                    bold: cell.flags.contains(Flags::BOLD),
                    italic: cell.flags.contains(Flags::ITALIC),
                    underline: cell.flags.intersects(
                        Flags::UNDERLINE
                            | Flags::DOUBLE_UNDERLINE
                            | Flags::UNDERCURL
                            | Flags::DOTTED_UNDERLINE
                            | Flags::DASHED_UNDERLINE,
                    ),
                    strikethrough: cell.flags.contains(Flags::STRIKEOUT),
                    dim: cell.flags.contains(Flags::DIM),
                    inverse: cell.flags.contains(Flags::INVERSE),
                    wide: cell.flags.contains(Flags::WIDE_CHAR),
                    wide_spacer: cell.flags.contains(Flags::WIDE_CHAR_SPACER),
                });
            }
        }

        let cursor_point = grid.cursor.point;
        let cursor_viewport_row = cursor_point.line.0 - top_viewport_line.0;
        let cursor_visible = mode.contains(TermMode::SHOW_CURSOR)
            && cursor_viewport_row >= 0
            && (cursor_viewport_row as usize) < rows;
        let cursor = TermCursor {
            col: cursor_point.column.0.min(cols.saturating_sub(1)),
            row: cursor_viewport_row.max(0) as usize,
            visible: cursor_visible,
        };

        let mut selection_ranges = Vec::new();
        let has_selection = term
            .selection
            .as_ref()
            .and_then(|s| s.to_range(&term))
            .map(|range| {
                for r in 0..rows {
                    let line = Line(top_viewport_line.0 + r as i32);
                    if line < range.start.line || line > range.end.line {
                        continue;
                    }
                    let c_start = if line == range.start.line {
                        range.start.column.0
                    } else {
                        0
                    };
                    let c_end = if line == range.end.line {
                        range.end.column.0.min(cols.saturating_sub(1))
                    } else {
                        cols.saturating_sub(1)
                    };
                    if c_start <= c_end {
                        selection_ranges.push((r, c_start, c_end));
                    }
                }
                true
            })
            .unwrap_or(false);

        let mut search_highlights = Vec::new();
        let mut search_match_count = 0usize;
        let mut search_active_idx = 0usize;
        if let Ok(search_guard) = session.search.lock() {
            if let Some(ref s) = *search_guard {
                search_match_count = s.matches.len();
                search_active_idx = if search_match_count > 0 {
                    s.active_idx + 1
                } else {
                    0
                };
                for (mi, m) in s.matches.iter().enumerate() {
                    let is_active = mi == s.active_idx;
                    for r in 0..rows {
                        let line = Line(top_viewport_line.0 + r as i32);
                        if line < m.start().line || line > m.end().line {
                            continue;
                        }
                        let c_start = if line == m.start().line {
                            m.start().column.0
                        } else {
                            0
                        };
                        let c_end = if line == m.end().line {
                            m.end().column.0.min(cols.saturating_sub(1))
                        } else {
                            cols.saturating_sub(1)
                        };
                        if c_start <= c_end {
                            search_highlights.push(TermSearchHighlight {
                                row: r,
                                col_start: c_start,
                                col_end: c_end,
                                is_active,
                            });
                        }
                    }
                }
            }
        }

        Some(TermSnapshot {
            cols,
            rows,
            display_offset,
            history_size,
            cells,
            cursor,
            app_cursor_mode: mode.contains(TermMode::APP_CURSOR),
            bracketed_paste: mode.contains(TermMode::BRACKETED_PASTE),
            mouse_mode: mode.intersects(
                TermMode::MOUSE_REPORT_CLICK | TermMode::MOUSE_DRAG | TermMode::MOUSE_MOTION,
            ),
            alt_screen: mode.contains(TermMode::ALT_SCREEN),
            selection_ranges,
            search_highlights,
            search_match_count,
            search_active_idx,
            has_selection,
        })
    }
}

fn viewport_to_point<T: EventListener>(term: &Term<T>, col: usize, row: usize) -> Point {
    let display_offset = term.grid().display_offset() as i32;
    let line = Line(row as i32 - display_offset);
    let clamped_col = col.min(term.columns().saturating_sub(1));
    Point::new(line, Column(clamped_col))
}

fn scroll_term_to_line<T: EventListener>(term: &mut Term<T>, line: Line) {
    let screen_lines = term.screen_lines() as i32;
    let max_offset = term.grid().history_size() as i32;
    let target_offset = (-line.0 + screen_lines / 2).clamp(0, max_offset);
    let cur = term.grid().display_offset() as i32;
    let delta = target_offset - cur;
    if delta != 0 {
        term.scroll_display(alacritty_terminal::grid::Scroll::Delta(delta));
    }
}

fn map_color(color: Color) -> TermColor {
    match color {
        Color::Named(NamedColor::Foreground | NamedColor::BrightForeground) => TermColor::DefaultFg,
        Color::Named(NamedColor::Background) => TermColor::DefaultBg,
        Color::Named(n) => TermColor::Indexed(n as u8),
        Color::Indexed(i) => TermColor::Indexed(i),
        Color::Spec(rgb) => TermColor::Rgb(rgb.r, rgb.g, rgb.b),
    }
}

fn escape_regex(s: &str) -> String {
    let mut out = String::with_capacity(s.len() * 2);
    for ch in s.chars() {
        match ch {
            '\\' | '.' | '+' | '*' | '?' | '(' | ')' | '|' | '[' | ']' | '{' | '}' | '^' | '$' => {
                out.push('\\');
                out.push(ch);
            }
            _ => out.push(ch),
        }
    }
    out
}

fn find_token_at_col(
    line: &str,
    target_col: usize,
    predicate: impl Fn(&str) -> bool,
) -> Option<(usize, usize, &str)> {
    let mut char_col = 0usize;
    let mut in_tok = false;
    let mut start_byte = 0usize;
    let mut start_col = 0usize;

    for (byte_idx, ch) in line.char_indices() {
        let is_ws = ch.is_whitespace();
        if !is_ws && !in_tok {
            in_tok = true;
            start_byte = byte_idx;
            start_col = char_col;
        } else if is_ws && in_tok {
            let end_col = char_col.saturating_sub(1);
            if target_col >= start_col && target_col <= end_col {
                let tok = &line[start_byte..byte_idx];
                if predicate(tok) {
                    return Some((start_col, end_col, tok));
                }
            }
            in_tok = false;
        }
        char_col += 1;
    }
    if in_tok {
        let end_col = char_col.saturating_sub(1);
        if target_col >= start_col && target_col <= end_col {
            let tok = &line[start_byte..];
            if predicate(tok) {
                return Some((start_col, end_col, tok));
            }
        }
    }
    None
}

fn strip_line_col_suffix(s: &str) -> &str {
    // Handles `foo/bar.rs:12:5` or `foo/bar.rs:12` without breaking Windows drive `C:\foo`.
    let bytes = s.as_bytes();
    let drive_prefix = bytes.len() >= 2 && bytes[1] == b':';
    let search_from = if drive_prefix { 2 } else { 0 };
    if let Some(rel) = s[search_from..].find(':') {
        let idx = search_from + rel;
        let rest = &s[idx + 1..];
        if rest.chars().all(|c| c.is_ascii_digit() || c == ':') {
            return &s[..idx];
        }
    }
    s
}

/// Extracts OSC 7 (`file://host/path`) CWD sequences from streaming PTY bytes.
pub fn extract_osc7_cwds(osc_buf: &mut Vec<u8>, chunk: &[u8]) -> Vec<String> {
    let mut results = Vec::new();
    osc_buf.extend_from_slice(chunk);
    // Keep buffer bounded if no terminator arrives.
    if osc_buf.len() > 16_384 {
        let keep = osc_buf.len() - 4096;
        osc_buf.drain(..keep);
    }

    let mut search_pos = 0usize;
    while let Some(rel) = osc_buf[search_pos..].windows(4).position(|w| w == b"\x1b]7;") {
        let start = search_pos + rel + 4;
        // Find BEL (0x07) or ST (\x1b\\).
        let mut end_opt = None;
        let mut term_len = 1usize;
        for i in start..osc_buf.len() {
            if osc_buf[i] == 0x07 {
                end_opt = Some(i);
                term_len = 1;
                break;
            }
            if osc_buf[i] == 0x1b && i + 1 < osc_buf.len() && osc_buf[i + 1] == b'\\' {
                end_opt = Some(i);
                term_len = 2;
                break;
            }
        }
        let Some(end) = end_opt else {
            // Incomplete sequence; wait for next chunk.
            if search_pos > 0 {
                osc_buf.drain(..search_pos);
            }
            return results;
        };
        let payload = String::from_utf8_lossy(&osc_buf[start..end]).to_string();
        if let Some(path) = parse_osc7_uri(&payload) {
            results.push(path);
        }
        search_pos = end + term_len;
    }
    // Keep at most the last 3 bytes in case `\x1b]7;` straddles chunks.
    if osc_buf.len() > 3 {
        let drain_to = osc_buf.len().saturating_sub(3).max(search_pos).min(osc_buf.len());
        osc_buf.drain(..drain_to);
    }
    results
}

fn parse_osc7_uri(uri: &str) -> Option<String> {
    let rest = uri.strip_prefix("file://")?;
    let path_start = rest.find('/')?;
    let encoded_path = &rest[path_start..];
    let decoded = percent_decode(encoded_path);
    if cfg!(windows) {
        // Turn `/C:/Users/...` into `C:\Users\...`.
        let trimmed = decoded.strip_prefix('/').unwrap_or(&decoded);
        let bytes = trimmed.as_bytes();
        if bytes.len() >= 2 && bytes[1] == b':' {
            return Some(trimmed.replace('/', "\\"));
        }
    }
    Some(decoded)
}

fn percent_decode(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0usize;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let Ok(hex_str) = std::str::from_utf8(&bytes[i + 1..i + 3]) {
                if let Ok(val) = u8::from_str_radix(hex_str, 16) {
                    out.push(val);
                    i += 3;
                    continue;
                }
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_shells_with_single_default() {
        let shells = detect_system_shells();
        assert!(!shells.is_empty());
        let defaults = shells.iter().filter(|s| s.is_default).count();
        assert_eq!(defaults, 1);
    }

    #[test]
    fn merges_custom_profile_and_respects_default() {
        let mut settings = TerminalSettings::default();
        settings.custom_profiles.push(ShellProfile {
            id: "my-custom".into(),
            label: "My Shell".into(),
            path: if cfg!(windows) { "cmd.exe".into() } else { "/bin/sh".into() },
            args: Vec::new(),
            env: std::collections::BTreeMap::new(),
            icon_kind: ShellIconKind::Custom,
            font_family: None,
            is_default: false,
            is_custom: true,
        });
        settings.default_shell_id = Some("my-custom".into());
        let profiles = resolve_shell_profiles(&settings);
        let picked = pick_profile(&settings, None);
        assert!(profiles.iter().any(|p| p.id == "my-custom" && p.is_custom));
        assert_eq!(picked.id, "my-custom");
        assert!(picked.is_default);
    }

    #[test]
    fn parses_osc7_cwd_sequences() {
        let mut buf = Vec::new();
        let seq = b"hello\x1b]7;file://localhost/tmp/my%20repo\x07world";
        let cwds = extract_osc7_cwds(&mut buf, seq);
        assert_eq!(cwds.len(), 1);
        assert!(cwds[0].contains("my repo"));
    }

    #[test]
    fn spawns_pty_execs_echo_and_resizes() {
        let tm = TerminalManager::new();
        let (tx, rx) = std::sync::mpsc::channel();
        let settings = TerminalSettings::default();
        // Prefer cmd.exe on Windows for instant, profile-free ConPTY test startup.
        let profile = if cfg!(windows) {
            pick_profile(&settings, Some("cmd"))
        } else {
            pick_profile(&settings, Some("sh"))
        };
        tm.spawn_session("test-pty", &profile, ".", 80, 24, 5000, tx)
            .expect("spawn_session should succeed");

        std::thread::sleep(std::time::Duration::from_millis(200));
        let cmd = "echo FORGE_PTY_OK\r\n";
        tm.write_bytes("test-pty", cmd.as_bytes()).expect("write_bytes");
        tm.resize("test-pty", 100, 30).expect("resize");

        let mut found = false;
        let mut last_text = String::new();
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(8);
        while std::time::Instant::now() < deadline {
            let _ = rx.recv_timeout(std::time::Duration::from_millis(100));
            if let Some(snap) = tm.snapshot("test-pty") {
                last_text = snap.cells.iter().map(|c| c.c).collect();
                if last_text.contains("FORGE_PTY_OK") {
                    found = true;
                    break;
                }
            }
        }
        let _ = tm.kill_session("test-pty");
        assert!(
            found,
            "Expected PTY grid snapshot to contain FORGE_PTY_OK; got: {}",
            last_text.trim()
        );
    }

    #[test]
    fn strip_line_col_handles_windows_and_unix_paths() {
        assert_eq!(strip_line_col_suffix("src/main.rs:42:7"), "src/main.rs");
        assert_eq!(strip_line_col_suffix(r"C:\dev\app.rs:12"), r"C:\dev\app.rs");
        assert_eq!(strip_line_col_suffix(r"C:\dev\app.rs"), r"C:\dev\app.rs");
    }
}
