//! The two rings Tune keeps its recent past in, allocation-free once built.
//!
//! - [`Ring`]: the newest samples of a stream, a power of two long, addressed
//!   by their position in the stream (the detector's windows, the shifter's
//!   input).
//! - [`Recent`]: the newest `N` of something, newest first (the pitch marks,
//!   the readings).

/// The newest samples of a stream, addressed by their position in it.
#[derive(Debug, Clone)]
pub struct Ring<T> {
    buf: Vec<T>,
    mask: usize,
    written: u64,
}

impl<T: Copy + Default> Ring<T> {
    /// At least `min_len` samples (allocates: off the audio thread).
    pub fn new(min_len: usize) -> Self {
        let len = min_len.max(1).next_power_of_two();
        Self {
            buf: vec![T::default(); len],
            mask: len - 1,
            written: 0,
        }
    }

    /// How many samples it can hold.
    pub fn len(&self) -> usize {
        self.buf.len()
    }

    /// Whether nothing has been pushed yet.
    pub fn is_empty(&self) -> bool {
        self.written == 0
    }

    /// Samples written since the start (or the last [`Ring::restart`]).
    pub fn written(&self) -> u64 {
        self.written
    }

    /// Adds `x`, overwriting the oldest once full.
    pub fn push(&mut self, x: T) {
        self.buf[self.written as usize & self.mask] = x;
        self.written += 1;
    }

    /// The sample at position `i` — ⛔ one written, and not yet overwritten.
    pub fn at(&self, i: u64) -> T {
        self.buf[i as usize & self.mask]
    }

    /// The sample written `back` pushes before the newest.
    pub fn back(&self, back: usize) -> T {
        self.at(self.written.wrapping_sub(1 + back as u64))
    }

    /// The `out.len()` samples ending `skip` pushes before the newest, oldest
    /// first.
    pub fn copy_to(&self, out: &mut [T], skip: usize) {
        let n = out.len();
        for (i, v) in out.iter_mut().enumerate() {
            *v = self.back(skip + n - 1 - i);
        }
    }

    /// Start the stream again. ⚠ What it held stays in the buffer, unread:
    /// every reader asks only for positions written since (nothing is cleared
    /// on the audio thread).
    pub fn restart(&mut self) {
        self.written = 0;
    }
}

/// The newest `N` items, newest first.
#[derive(Debug, Clone, Copy)]
pub struct Recent<T, const N: usize> {
    items: [T; N],
    /// The slot the next item goes in.
    head: usize,
    len: usize,
}

impl<T: Copy + Default, const N: usize> Default for Recent<T, N> {
    fn default() -> Self {
        Self {
            items: [T::default(); N],
            head: 0,
            len: 0,
        }
    }
}

impl<T: Copy + Default, const N: usize> Recent<T, N> {
    /// Keeps `item` as the newest, dropping the oldest once full.
    pub fn push(&mut self, item: T) {
        self.items[self.head] = item;
        self.head = (self.head + 1) % N;
        self.len = (self.len + 1).min(N);
    }

    /// How many items it holds.
    pub fn len(&self) -> usize {
        self.len
    }

    /// Whether it holds none.
    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// The `i`-th newest (0: the newest).
    pub fn get(&self, i: usize) -> Option<T> {
        (i < self.len).then(|| self.items[(self.head + N - 1 - i) % N])
    }

    /// Newest first.
    pub fn iter(&self) -> impl Iterator<Item = T> + '_ {
        (0..self.len).map(|i| self.items[(self.head + N - 1 - i) % N])
    }

    /// Forgets every item.
    pub fn clear(&mut self) {
        self.head = 0;
        self.len = 0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_ring_reads_by_position_and_back_from_the_newest() {
        let mut r: Ring<f32> = Ring::new(5);
        assert_eq!(r.len(), 8);
        for x in 0..20 {
            r.push(x as f32);
        }
        assert_eq!(r.at(17), 17.0);
        assert_eq!(r.back(0), 19.0);
        let mut out = [0.0; 3];
        r.copy_to(&mut out, 1);
        assert_eq!(out, [16.0, 17.0, 18.0]);
        r.restart();
        assert!(r.is_empty());
    }

    #[test]
    fn recent_keeps_the_newest_n_newest_first() {
        let mut r: Recent<u8, 3> = Recent::default();
        for x in 1..=5 {
            r.push(x);
        }
        assert_eq!(r.iter().collect::<Vec<_>>(), [5, 4, 3]);
        assert_eq!(r.get(2), Some(3));
        assert_eq!(r.get(3), None);
        r.clear();
        assert!(r.is_empty());
    }
}
