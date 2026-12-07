//! ⛔ **The note ids a hosted plugin's notes go out with** — TASK-618 (per-note expression for
//! hosted plugins), shared by `vst3.rs` and `clap.rs` so the two formats number a strike alike.

/// ⛔⛔ **AN ID PER STRIKE, FOR A PLUGIN THAT TAKES NOTE EXPRESSION** — TASK-618, one table for
/// both formats: a VST 3's `noteId` and a CLAP's `note_id`.
///
/// ▶ The id was the key's own (`channel·128 + key`), on the reasoning that one key sounds
/// once at a time. It does not: a released note rings on in its release tail, and the same
/// key struck again in it went out with the same id — so a plugin that keys its voices by
/// id bent, panned and brightened the releasing voice as well, or matched the expression to
/// the wrong one. Now each strike takes the next number of a running count, remembered for
/// its key until the key is struck again; its note-off, its choke and its expressions go out
/// with that one.
///
/// ⚠ **A fixed table, written in place**: `process` is the audio thread and allocates
/// nothing. ⚠ `-1`, "no id" (VST 3's own; a CLAP's wildcard), for a plugin without note expression — exactly as it
/// always was — and for a key never struck.
pub(crate) struct NoteIds {
    /// The id the next strike takes. ⛔ Never negative: it wraps to 0, never into `-1`.
    pub(crate) next: i32,
    /// The id each key on each channel was last struck with; `-1` for one never struck.
    struck: [[i32; 128]; 16],
}

impl NoteIds {
    pub(crate) const fn new() -> Self {
        Self {
            next: 0,
            struck: [[-1; 128]; 16],
        }
    }

    /// ⛔ **A strike of `key` on `channel`**: the next id, remembered for its off, choke and
    /// expressions — or `-1` (none) for a plugin without note expression, which changes nothing.
    pub(crate) fn strike(&mut self, expressions: bool, channel: u8, key: u8) -> i32 {
        if !expressions {
            return -1;
        }
        let id = self.next;
        // ⛔ Wraps to 0 past the largest: an `i32` that overflowed would be negative,
        // and `-1` is "no id". Two billion strikes on, the first is long silent.
        self.next = id.checked_add(1).unwrap_or(0);
        self.struck[usize::from(channel & 0x0F)][usize::from(key & 0x7F)] = id;
        id
    }

    /// ⛔ **The id of `key`'s last strike on `channel`**, for its off, choke and expressions —
    /// `-1` for a plugin without note expression, and for a key never struck.
    pub(crate) fn of(&self, expressions: bool, channel: u8, key: u8) -> i32 {
        if expressions {
            self.struck[usize::from(channel & 0x0F)][usize::from(key & 0x7F)]
        } else {
            -1
        }
    }
}
