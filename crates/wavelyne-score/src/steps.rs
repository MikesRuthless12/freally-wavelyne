//! Undo and Redo through whole values (PRD FR-146, FR-147): the value as it was before each
//! change, kept for Undo, and the value each Undo took back, kept for Redo — the drum machine's
//! sounds and the sequencer's part each keep theirs.

/// The most steps Undo goes back through.
pub const MAX_STEPS: usize = 64;

/// One value's steps to take back and to do again, the newest [`MAX_STEPS`].
#[derive(Clone, Debug)]
pub struct Steps<T> {
    undo: Vec<T>,
    redo: Vec<T>,
}

impl<T> Default for Steps<T> {
    fn default() -> Self {
        Self {
            undo: Vec::new(),
            redo: Vec::new(),
        }
    }
}

impl<T> Steps<T> {
    /// `before`, the value as it was before a change, remembered as one step; what Redo held
    /// is gone.
    pub fn keep(&mut self, before: T) {
        self.undo.push(before);
        if self.undo.len() > MAX_STEPS {
            self.undo.remove(0);
        }
        self.redo.clear();
    }

    /// A new value that is not the last one's (a new loop, a take kept): its steps are not
    /// these.
    pub fn clear(&mut self) {
        self.undo.clear();
        self.redo.clear();
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }
}

impl<T: Clone> Steps<T> {
    /// The value before the last step, `now` kept for Redo; `None` with nothing to undo.
    pub fn undo(&mut self, now: &T) -> Option<T> {
        let before = self.undo.pop()?;
        self.redo.push(now.clone());
        Some(before)
    }

    /// The value the last Undo took back, `now` kept for Undo; `None` with nothing to redo.
    pub fn redo(&mut self, now: &T) -> Option<T> {
        let after = self.redo.pop()?;
        self.undo.push(now.clone());
        Some(after)
    }
}
