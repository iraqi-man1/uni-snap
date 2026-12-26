//! A guide: several captures in order, each with a title, a note and a link. It lives in memory only
//! and reaches the disk when the user exports it.
use crate::objects::{List, Shape};
use crate::{Frame, Rect};
use std::rc::Rc;

/// What is needed to open a capture for editing again.
#[derive(Clone)]
pub struct Source {
    /// The whole frozen monitor, compressed.
    pub frame: Vec<u8>,
    pub area: Rect,
    pub objects: List,
    pub scale: f64,
}

#[derive(Clone)]
pub struct Shot {
    pub id: u32,
    /// The finished image as PNG. Covered and pixelated parts are already flat here.
    pub image: Rc<Vec<u8>>,
    pub width: u32,
    pub height: u32,
    pub title: String,
    pub note: String,
    pub url: String,
    /// The number the user gave this step. Used only without automatic numbers; may be empty.
    pub number: String,
    /// Small, for the row of saved captures on screen.
    pub thumb: Rc<Frame>,
    pub source: Source,
}

/// The largest size of `Shot::thumb`.
pub const THUMB: (u32, u32) = (144, 88);

pub struct Guide {
    pub title: String,
    pub shots: Vec<Shot>,
    /// Something would be lost if the app quit now.
    pub unsaved: bool,
    last_id: u32,
    /// Steps and their circles number themselves in their order.
    pub auto: bool,
}

impl Default for Guide {
    fn default() -> Self {
        Self { title: String::new(), shots: vec![], unsaved: false, last_id: 0, auto: true }
    }
}

impl Guide {
    /// What stands before the title of a step. Empty when the user left it out.
    pub fn number(&self, i: usize) -> String {
        if self.auto { (i + 1).to_string() } else { self.shots[i].number.trim().to_string() }
    }

    /// Going over to own numbers starts with the ones shown so far.
    pub fn set_auto(&mut self, auto: bool) {
        if self.auto && !auto {
            self.shots.iter_mut().enumerate().for_each(|(i, s)| s.number = (i + 1).to_string());
        }
        self.unsaved |= self.auto != auto && !self.shots.is_empty();
        self.auto = auto;
    }

    /// Adds a capture at the end and returns its number.
    pub fn add(&mut self, image: &Frame, source: Source) -> Result<usize, String> {
        self.last_id += 1;
        self.shots.push(Shot {
            id: self.last_id,
            image: Rc::new(image.to_png()?),
            width: image.width,
            height: image.height,
            title: String::new(),
            note: String::new(),
            url: String::new(),
            number: (self.shots.len() + 1).to_string(),
            thumb: Rc::new(image.shrunk(THUMB)),
            source,
        });
        self.unsaved = true;
        Ok(self.shots.len())
    }

    pub fn position(&self, id: u32) -> Option<usize> {
        self.shots.iter().position(|s| s.id == id)
    }

    /// The highest step number used so far: the next capture counts on from there.
    pub fn last_step(&self) -> u32 {
        self.shots.iter().flat_map(|s| s.source.objects.iter()).filter_map(|o| step(&o.shape)).max().unwrap_or(0)
    }

    pub fn move_shot(&mut self, from: usize, to: usize) {
        if from < self.shots.len() && to < self.shots.len() && from != to {
            let s = self.shots.remove(from);
            self.shots.insert(to, s);
            self.unsaved = true;
        }
    }

    /// Counts the step numbers through all captures in their present order. Returns the captures
    /// whose image must be made again.
    pub fn renumber(&mut self) -> Vec<usize> {
        if !self.auto {
            return vec![];
        }
        let mut next = 0;
        let mut changed = Vec::new();
        for (i, shot) in self.shots.iter_mut().enumerate() {
            let mut steps: Vec<(u32, u32)> = shot.source.objects.iter().filter_map(|o| step(&o.shape).map(|n| (n, o.id))).collect();
            steps.sort();
            let mut touched = false;
            for (old, id) in steps {
                next += 1;
                if old != next {
                    touched = true;
                    for o in shot.source.objects.iter_mut().filter(|o| o.id == id) {
                        if let Shape::Step { n, .. } = &mut Rc::make_mut(o).shape {
                            *n = next;
                        }
                    }
                }
            }
            if touched {
                changed.push(i);
            }
        }
        changed
    }
}

fn step(s: &Shape) -> Option<u32> {
    match s {
        Shape::Step { n, .. } => Some(*n),
        _ => None,
    }
}

/// A web address a reader may click, or None. Only http and https, never something that runs.
pub fn web_address(text: &str) -> Option<String> {
    let text = text.trim();
    if text.is_empty() || text.chars().any(|c| c.is_whitespace() || c.is_control() || "<>\"\\^`{|}".contains(c)) {
        return None;
    }
    let lower = text.to_ascii_lowercase();
    let full = if lower.starts_with("http://") || lower.starts_with("https://") {
        text.to_string()
    } else if lower.contains("://") || lower.split(['/', '?', '#']).next()?.contains(':') && !lower.split(':').nth(1)?.starts_with(|c: char| c.is_ascii_digit()) {
        return None;
    } else {
        format!("https://{text}")
    };
    let host = full.split("://").nth(1)?.split(['/', '?', '#', ':']).next()?;
    let known = host == "localhost" || host.contains('.') && !host.starts_with('.') && !host.ends_with('.');
    known.then_some(full)
}

/// Letters outside plain ASCII written the way web addresses carry them.
pub fn ascii_address(url: &str) -> String {
    url.bytes().map(|b| if b.is_ascii_graphic() { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::objects::Annotation;
    use crate::pt;

    pub fn guide(steps: &[&[u32]]) -> Guide {
        let mut g = Guide::default();
        for (i, numbers) in steps.iter().enumerate() {
            let w = 40 + i as u32;
            let image = Frame { width: w, height: 30, rgba: (0..w * 30).flat_map(|p| [p as u8, (p >> 8) as u8, i as u8, 255]).collect() };
            let objects = numbers.iter().enumerate().map(|(id, n)| {
                Rc::new(Annotation { id: id as u32, color: 0, width: 10.0, shape: Shape::Step { at: pt(1.0, 1.0), n: *n } })
            });
            g.add(&image, Source { frame: vec![], area: Rect::new(0, 0, w, 30), objects: objects.collect(), scale: 1.0 }).unwrap();
        }
        g
    }
    fn numbers(g: &Guide) -> Vec<Vec<u32>> {
        g.shots.iter().map(|s| s.source.objects.iter().filter_map(|o| step(&o.shape)).collect()).collect()
    }

    #[test]
    fn numbers_continue_through_the_captures() {
        let mut g = guide(&[&[1, 2], &[], &[3]]);
        assert_eq!(g.last_step(), 3);
        assert!(g.renumber().is_empty());
        g.move_shot(2, 0);
        assert_eq!(g.renumber(), [0, 1]);
        assert_eq!(numbers(&g), [vec![1], vec![2, 3], vec![]]);
        g.shots.remove(0);
        assert_eq!(g.renumber(), [0]);
        assert_eq!(numbers(&g), [vec![1, 2], vec![]]);
    }

    #[test]
    fn numbers_are_automatic_or_the_users_own() {
        let mut g = guide(&[&[1], &[2], &[3]]);
        g.set_auto(false);
        g.shots[1].number = " 2-b ".into();
        g.shots[2].number = String::new();
        g.move_shot(1, 0);
        assert_eq!([0, 1, 2].map(|i| g.number(i)), ["2-b", "1", ""]);
        assert!(g.renumber().is_empty(), "own numbers stay as they are");
        g.set_auto(true);
        assert_eq!([0, 1, 2].map(|i| g.number(i)), ["1", "2", "3"]);
        assert_eq!(g.renumber(), [0, 1]);
    }

    #[test]
    fn only_real_web_addresses_become_links() {
        for (text, want) in [
            ("https://example.com/a?b=1#c", Some("https://example.com/a?b=1#c")),
            (" example.com/x ", Some("https://example.com/x")),
            ("example.com:8080/x", Some("https://example.com:8080/x")),
            ("http://localhost:3000", Some("http://localhost:3000")),
            ("https://ar.wikipedia.org/wiki/بغداد", Some("https://ar.wikipedia.org/wiki/بغداد")),
            ("javascript:alert(1)", None),
            ("JavaScript://x.com/%0aalert(1)", None),
            ("file:///c:/x", None),
            ("mailto:a@b.c", None),
            ("hello", None),
            ("two words.com", None),
            ("a.com\"onclick=1", None),
            ("", None),
        ] {
            assert_eq!(web_address(text).as_deref(), want, "{text}");
        }
        assert_eq!(ascii_address("https://a.b/ب"), "https://a.b/%D8%A8");
    }
}
