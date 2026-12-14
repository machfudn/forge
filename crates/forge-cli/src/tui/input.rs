use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

#[derive(Clone, Default, PartialEq, Eq)]
pub struct TextInput {
    pub buf: Vec<char>,
    pub cursor: usize,
}

impl TextInput {
    pub fn new() -> Self { Self::default() }
    pub fn from_str(s: &str) -> Self {
        let buf: Vec<char> = s.chars().collect();
        let cursor = buf.len();
        Self { buf, cursor }
    }
    pub fn text(&self) -> String { self.buf.iter().collect() }
    pub fn is_empty(&self) -> bool { self.buf.is_empty() }
    pub fn clear(&mut self) { self.buf.clear(); self.cursor = 0; }

    /// Returns true if key consumed as editing/navigation.
    pub fn handle(&mut self, key: &KeyEvent) -> bool {
        match key.code {
            KeyCode::Left => { self.cursor = self.cursor.saturating_sub(1); true }
            KeyCode::Right => { self.cursor = (self.cursor + 1).min(self.buf.len()); true }
            KeyCode::Home => { self.cursor = 0; true }
            KeyCode::End => { self.cursor = self.buf.len(); true }
            KeyCode::Delete => {
                if self.cursor < self.buf.len() { self.buf.remove(self.cursor); }
                true
            }
            KeyCode::Backspace => {
                if self.cursor > 0 {
                    self.cursor -= 1;
                    self.buf.remove(self.cursor);
                }
                true
            }
            KeyCode::Char(c) => {
                if key.modifiers.contains(KeyModifiers::CONTROL) || key.modifiers.contains(KeyModifiers::ALT) {
                    return false;
                }
                self.buf.insert(self.cursor, c);
                self.cursor += 1;
                true
            }
            _ => false,
        }
    }

    /// Display text with cursor column (in chars) for set_cursor_position.
    pub fn cursor_col(&self) -> usize { self.cursor }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn key(code: KeyCode) -> KeyEvent { KeyEvent::new(code, KeyModifiers::NONE) }
    fn ch(c: char) -> KeyEvent { key(KeyCode::Char(c)) }

    #[test]
    fn insert_at_cursor_and_delete() {
        let mut t = TextInput::new();
        for c in "ac".chars() { t.handle(&ch(c)); }
        t.handle(&key(KeyCode::Left));
        t.handle(&ch('b'));
        assert_eq!(t.text(), "abc");
        t.handle(&key(KeyCode::Delete));
        assert_eq!(t.text(), "ab");
        t.handle(&key(KeyCode::Backspace));
        assert_eq!(t.text(), "a");
        t.handle(&key(KeyCode::Home));
        assert_eq!(t.cursor_col(), 0);
        t.handle(&key(KeyCode::End));
        assert_eq!(t.cursor_col(), 1);
    }

    #[test]
    fn ctrl_char_not_inserted() {
        let mut t = TextInput::from_str("x");
        let ctrl_c = KeyEvent::new(KeyCode::Char('c'), KeyModifiers::CONTROL);
        assert!(!t.handle(&ctrl_c));
        assert_eq!(t.text(), "x");
    }
}
