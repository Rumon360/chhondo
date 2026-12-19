//! Minimal single-line text editing state. (No IME composition in v1; typed and pasted text work.)

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LineInput {
    text: String,
    /// Byte offset, always on a char boundary.
    cursor: usize,
}

impl LineInput {
    pub fn with_text(t: &str) -> Self {
        Self { text: t.to_string(), cursor: t.len() }
    }
    pub fn text(&self) -> &str {
        &self.text
    }
    pub fn cursor(&self) -> usize {
        self.cursor
    }
    pub fn before_cursor(&self) -> &str {
        &self.text[..self.cursor]
    }
    pub fn after_cursor(&self) -> &str {
        &self.text[self.cursor..]
    }

    pub fn insert(&mut self, s: &str) {
        let clean: String = s.chars().filter(|c| !c.is_control()).collect();
        self.text.insert_str(self.cursor, &clean);
        self.cursor += clean.len();
    }

    fn prev(&self, from: usize) -> usize {
        self.text[..from].char_indices().next_back().map(|(i, _)| i).unwrap_or(0)
    }
    fn next(&self, from: usize) -> usize {
        self.text[from..].chars().next().map(|c| from + c.len_utf8()).unwrap_or(from)
    }

    pub fn backspace(&mut self) {
        let p = self.prev(self.cursor);
        self.text.replace_range(p..self.cursor, "");
        self.cursor = p;
    }
    pub fn delete(&mut self) {
        let n = self.next(self.cursor);
        self.text.replace_range(self.cursor..n, "");
    }
    pub fn backspace_word(&mut self) {
        let mut p = self.cursor;
        while p > 0 && self.text[..p].ends_with(char::is_whitespace) {
            p = self.prev(p);
        }
        while p > 0 && !self.text[..p].ends_with(char::is_whitespace) {
            p = self.prev(p);
        }
        self.text.replace_range(p..self.cursor, "");
        self.cursor = p;
    }
    pub fn left(&mut self) {
        self.cursor = self.prev(self.cursor);
    }
    pub fn right(&mut self) {
        self.cursor = self.next(self.cursor);
    }
    pub fn home(&mut self) {
        self.cursor = 0;
    }
    pub fn end(&mut self) {
        self.cursor = self.text.len();
    }
    pub fn clear(&mut self) {
        self.text.clear();
        self.cursor = 0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn typing_and_backspace_with_multibyte() {
        let mut i = LineInput::default();
        i.insert("café 🚀");
        i.backspace();
        i.backspace();
        assert_eq!(i.text(), "café");
        i.left();
        i.insert("X");
        assert_eq!(i.text(), "cafXé");
    }

    #[test]
    fn backspace_on_empty_and_delete_at_end_do_not_panic() {
        let mut i = LineInput::default();
        i.backspace();
        i.delete();
        i.left();
        i.right();
        assert_eq!(i.text(), "");
    }

    #[test]
    fn ctrl_backspace_deletes_a_word() {
        let mut i = LineInput::with_text("move window  ");
        i.backspace_word();
        assert_eq!(i.text(), "move ");
    }

    #[test]
    fn control_characters_are_dropped_on_insert() {
        let mut i = LineInput::default();
        i.insert("a\nb\tc");
        assert_eq!(i.text(), "abc");
    }
}
