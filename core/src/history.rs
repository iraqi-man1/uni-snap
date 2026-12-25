//! Undo and redo over whole values. The values share their unchanged objects, so steps are small.
const LIMIT: usize = 200;

#[derive(Clone, Debug, Default)]
pub struct History<T> {
    past: Vec<T>,
    present: T,
    future: Vec<T>,
}

impl<T: Clone + PartialEq + Default> History<T> {
    pub fn new(present: T) -> Self {
        Self { present, ..Self::default() }
    }
    pub fn present(&self) -> &T {
        &self.present
    }
    pub fn can_undo(&self) -> bool {
        !self.past.is_empty()
    }
    pub fn can_redo(&self) -> bool {
        !self.future.is_empty()
    }

    /// Records a change and drops what could be redone. The same value again records nothing.
    pub fn commit(&mut self, next: T) {
        if next == self.present {
            return;
        }
        self.past.push(std::mem::replace(&mut self.present, next));
        if self.past.len() > LIMIT {
            self.past.remove(0);
        }
        self.future.clear();
    }

    pub fn undo(&mut self) {
        if let Some(p) = self.past.pop() {
            self.future.push(std::mem::replace(&mut self.present, p));
        }
    }

    pub fn redo(&mut self) {
        if let Some(n) = self.future.pop() {
            self.past.push(std::mem::replace(&mut self.present, n));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn walks_back_and_forward() {
        let mut h = History::<i32>::default();
        h.commit(1);
        h.commit(2);
        h.undo();
        h.undo();
        h.undo();
        assert_eq!((*h.present(), h.can_undo(), h.can_redo()), (0, false, true));
        h.redo();
        h.redo();
        h.redo();
        assert_eq!((*h.present(), h.can_undo(), h.can_redo()), (2, true, false));
    }

    #[test]
    fn a_new_change_drops_redo_but_no_change_does_not() {
        let mut h = History::<i32>::default();
        h.commit(1);
        h.undo();
        h.commit(0);
        assert!(h.can_redo());
        h.commit(5);
        assert!(!h.can_redo());
    }

    #[test]
    fn keeps_a_limited_number_of_steps() {
        let mut h = History::<i32>::default();
        (1..=500).for_each(|i| h.commit(i));
        assert_eq!(h.past.len(), LIMIT);
        h.undo();
        assert_eq!(*h.present(), 499);
    }
}
