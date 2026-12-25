//! Text: direction, and the editing model behind the text tool. Positions count UTF-16 units,
//! because that is how Windows measures and draws text.
use crate::history::History;
use std::ops::Range;

/// Chooses between what an Arabic and another reader found in the same image. A reader finds little
/// or nonsense in a script it does not know, so the script with the most real letters decides.
pub fn better_reading(arabic: Option<String>, other: Option<String>) -> String {
    let letters = |t: &str| t.chars().filter(|c| c.is_alphabetic()).count();
    let arabic_letters = |t: &str| t.chars().filter(|c| ('\u{600}'..='\u{6ff}').contains(c) && c.is_alphabetic()).count();
    match (arabic, other) {
        (Some(a), Some(o)) => {
            let own = arabic_letters(&a);
            if own * 5 >= letters(&a) * 2 && own * 3 >= letters(&o) && own > 0 { a } else { o }
        }
        (a, o) => a.or(o).unwrap_or_default(),
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dir {
    Ltr,
    Rtl,
}

/// Relative to the letter size.
pub const LINE_HEIGHT: f64 = 1.5;

/// Direction of the first letter, as the Unicode rules ask. Digits and signs do not count.
pub fn direction_of(text: &str, fallback: Dir) -> Dir {
    match text.chars().find(|c| c.is_alphabetic()) {
        Some('\u{590}'..='\u{8ff}' | '\u{fb1d}'..='\u{fdff}' | '\u{fe70}'..='\u{feff}') => Dir::Rtl,
        Some(_) => Dir::Ltr,
        None => fallback,
    }
}

/// Drops empty lines around the text, but keeps those inside.
pub fn tidy(text: &str) -> String {
    let text = text.trim_end();
    let lead = text.len() - text.trim_start().len();
    text[text[..lead].rfind('\n').map_or(0, |i| i + 1)..].to_string()
}

/// Marks that belong to the letter before them, such as Arabic vowel signs.
fn is_mark(c: char) -> bool {
    matches!(c, '\u{300}'..='\u{36f}' | '\u{610}'..='\u{61a}' | '\u{64b}'..='\u{65f}' | '\u{670}'
        | '\u{6d6}'..='\u{6dc}' | '\u{6df}'..='\u{6e4}' | '\u{6e7}' | '\u{6e8}' | '\u{6ea}'..='\u{6ed}'
        | '\u{200d}' | '\u{fe00}'..='\u{fe0f}')
}

#[derive(Clone, Debug, Default, PartialEq)]
struct State {
    units: Vec<u16>,
    caret: usize,
}

/// A text being typed: caret, selection, and its own undo.
#[derive(Clone, Debug, Default)]
pub struct TextEdit {
    now: State,
    anchor: usize,
    history: History<State>,
}

impl TextEdit {
    pub fn new(text: &str) -> Self {
        let units: Vec<u16> = text.encode_utf16().collect();
        let now = State { caret: units.len(), units };
        let mut history = History::default();
        history.commit(now.clone());
        Self { anchor: now.caret, now, history }
    }

    pub fn text(&self) -> String {
        String::from_utf16_lossy(&self.now.units)
    }
    pub fn caret(&self) -> usize {
        self.now.caret
    }
    pub fn selection(&self) -> Range<usize> {
        self.now.caret.min(self.anchor)..self.now.caret.max(self.anchor)
    }
    pub fn selected_text(&self) -> String {
        String::from_utf16_lossy(&self.now.units[self.selection()])
    }

    /// The lines, without their line breaks.
    pub fn lines(&self) -> Vec<Range<usize>> {
        let mut out = Vec::new();
        let mut from = 0;
        for (i, u) in self.now.units.iter().enumerate() {
            if *u == 10 {
                out.push(from..i);
                from = i + 1;
            }
        }
        out.push(from..self.now.units.len());
        out
    }
    pub fn line_of(&self, pos: usize) -> usize {
        self.now.units[..pos].iter().filter(|u| **u == 10).count()
    }

    fn char_at(&self, pos: usize) -> Option<char> {
        char::decode_utf16(self.now.units[pos..].iter().copied()).next().map(|c| c.unwrap_or('\u{fffd}'))
    }
    fn char_before(&self, pos: usize) -> Option<(usize, char)> {
        let low = *self.now.units.get(pos.checked_sub(1)?)?;
        let start = if (0xdc00..0xe000).contains(&low) && pos > 1 { pos - 2 } else { pos - 1 };
        self.char_at(start).map(|c| (start, c))
    }
    /// The next position the caret can rest at: never between a letter and its marks.
    pub fn after(&self, pos: usize) -> usize {
        let Some(c) = self.char_at(pos) else { return pos };
        let mut p = pos + c.len_utf16();
        while let Some(m) = self.char_at(p).filter(|c| is_mark(*c)) {
            p += m.len_utf16();
        }
        p
    }
    pub fn before(&self, mut pos: usize) -> usize {
        while let Some((start, c)) = self.char_before(pos) {
            pos = start;
            if !is_mark(c) {
                break;
            }
        }
        pos
    }
    pub fn word_after(&self, mut pos: usize) -> usize {
        let space = |p| self.char_at(p).is_some_and(char::is_whitespace);
        while self.char_at(pos).is_some() && !space(pos) {
            pos = self.after(pos);
        }
        while space(pos) {
            pos = self.after(pos);
        }
        pos
    }
    pub fn word_before(&self, mut pos: usize) -> usize {
        let space = |p| self.char_before(p).is_some_and(|(_, c)| c.is_whitespace());
        while space(pos) {
            pos = self.before(pos);
        }
        while pos > 0 && !space(pos) {
            pos = self.before(pos);
        }
        pos
    }

    pub fn move_to(&mut self, pos: usize, extend: bool) {
        self.now.caret = pos.min(self.now.units.len());
        if !extend {
            self.anchor = self.now.caret;
        }
    }
    pub fn select_all(&mut self) {
        self.anchor = 0;
        self.now.caret = self.now.units.len();
    }

    fn replace(&mut self, range: Range<usize>, with: &str) {
        let with: Vec<u16> = with.encode_utf16().collect();
        self.now.caret = range.start + with.len();
        self.now.units.splice(range, with);
        self.anchor = self.now.caret;
        self.history.commit(self.now.clone());
    }
    /// Types or pastes. Replaces the selection.
    pub fn insert(&mut self, text: &str) {
        let clean: String = text.replace("\r\n", "\n").replace('\r', "\n").chars().filter(|c| *c == '\n' || !c.is_control()).collect();
        if !clean.is_empty() || !self.selection().is_empty() {
            self.replace(self.selection(), &clean);
        }
    }
    /// Removes the selection, or one sign before the caret: a vowel mark goes before its letter.
    pub fn backspace(&mut self) {
        let mut range = self.selection();
        if range.is_empty() {
            range.start = self.char_before(range.end).map_or(range.end, |(s, _)| s);
        }
        if !range.is_empty() {
            self.replace(range, "");
        }
    }
    /// Removes the selection, or the letter after the caret with its marks.
    pub fn delete(&mut self) {
        let mut range = self.selection();
        if range.is_empty() {
            range.end = self.after(range.end);
        }
        if !range.is_empty() {
            self.replace(range, "");
        }
    }
    pub fn undo(&mut self) {
        if self.history.can_undo() {
            self.history.undo();
            // The very first step is the empty state before the text was opened.
            if !self.history.can_undo() {
                self.history.redo();
            }
        }
        self.now = self.history.present().clone();
        self.anchor = self.now.caret;
    }
    pub fn redo(&mut self) {
        self.history.redo();
        self.now = self.history.present().clone();
        self.anchor = self.now.caret;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn direction_follows_the_first_letter() {
        assert_eq!(direction_of("مرحبا world", Dir::Ltr), Dir::Rtl);
        assert_eq!(direction_of("Hello مرحبا", Dir::Rtl), Dir::Ltr);
        assert_eq!(direction_of("123 - مرحبا", Dir::Ltr), Dir::Rtl);
        assert_eq!(direction_of("١٢٣", Dir::Ltr), Dir::Ltr);
        assert_eq!(direction_of("", Dir::Rtl), Dir::Rtl);
    }

    #[test]
    fn chooses_the_reader_that_knows_the_script() {
        let pick = |a: &str, o: &str| better_reading(Some(a.into()), Some(o.into()));
        assert_eq!(pick("مرحبا بكم في البرنامج", "lJ yo l."), "مرحبا بكم في البرنامج");
        assert_eq!(pick("ا Hello wor", "Hello world"), "Hello world");
        assert_eq!(pick("", "Hello"), "Hello");
        assert_eq!(better_reading(None, Some("x".into())), "x");
        assert_eq!(better_reading(None, None), "");
    }

    #[test]
    fn tidies_the_ends_only() {
        assert_eq!(tidy("\n\n  a\n\n b \n "), "  a\n\n b");
        assert_eq!(tidy(" \n "), "");
    }

    #[test]
    fn types_selects_and_undoes() {
        let mut t = TextEdit::new("");
        for c in ["a", "b", "\r", "c"] {
            t.insert(c);
        }
        assert_eq!((t.text().as_str(), t.lines()), ("ab\nc", vec![0..2, 3..4]));
        assert_eq!((t.line_of(2), t.line_of(3)), (0, 1));
        t.move_to(1, false);
        t.move_to(3, true);
        assert_eq!(t.selected_text(), "b\n");
        t.insert("X");
        assert_eq!((t.text().as_str(), t.caret()), ("aXc", 2));
        t.undo();
        assert_eq!(t.text(), "ab\nc");
        t.redo();
        assert_eq!(t.text(), "aXc");
        t.select_all();
        t.delete();
        assert_eq!(t.text(), "");
    }

    #[test]
    fn undo_stops_at_the_opened_text() {
        let mut t = TextEdit::new("old");
        t.insert("!");
        (0..5).for_each(|_| t.undo());
        assert_eq!(t.text(), "old");
    }

    #[test]
    fn keeps_letters_marks_and_emoji_whole() {
        let mut t = TextEdit::new("بِسْم😀");
        assert_eq!(t.after(0), 2, "letter with its mark");
        assert_eq!(t.before(t.caret()), t.caret() - 2, "emoji");
        t.backspace();
        assert_eq!(t.text(), "بِسْم");
        t.move_to(2, false);
        t.backspace();
        assert_eq!(t.text(), "بسْم", "only the mark");
        t.move_to(1, false);
        t.delete();
        assert_eq!(t.text(), "بم", "the letter and its mark");
    }

    #[test]
    fn jumps_over_words() {
        let t = TextEdit::new("one  two");
        assert_eq!((t.word_after(0), t.word_after(5), t.word_before(8), t.word_before(5)), (5, 8, 5, 0));
    }
}
