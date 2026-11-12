//! ⛔⛔ **WHICH AUDITION OWNS THE PREVIEW VOICE** — TASK-382, the backend's
//! half of the page's ticket (`state/preview.ts`), made whole by M3's closeout
//! (R4-3, 2026-10-31).
//!
//! ▶ A render through a track takes a moment, and the pointer resting on one
//! row after another starts one per row; a slot, a file or a kit sound can be
//! pressed while one renders. Every audition claims a [`Ticket`] as it is
//! asked for, and the newest owns the voice. ▶ The guard was half applied:
//! three auditions loaded with no check at all; the one that checked let a
//! newer press in between its check and its load; every stale render still
//! queued for the library's one renderer; and a stale answer read exactly as
//! *"this track has nothing to play"*, so the page fell back and played the
//! row's own note over the sound just pressed.
//!
//! - ⛔ **[`Auditions::land`] is the one door into the voice**: its lock is
//!   held across the check AND the load, so whatever was asked for last is
//!   what is left playing — a stop included.
//! - ⛔ **[`Auditions::render`] gives way before it starts**: renders take
//!   their turn one at a time, and one whose audition is stale by its turn is
//!   never run.
//! - ⛔ **[`Heard::Stale`] is its own answer**, never [`Heard::Nothing`] —
//!   and on the page too ([`Sounded`], [`Rendered`]): a successful call that
//!   says [`Overtaken`], never a refused one (F2P-1, round two).

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, PoisonError};

use serde::Serialize;
use ts_rs::TS;

use crate::preview::MidiPreview;

/// ⛔ One audition, as it was asked for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ticket(u64);

/// ⛔ **What became of an audition.**
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Heard<T> {
    /// It rendered, or it is playing.
    Played(T),
    /// It had nothing to play.
    Nothing,
    /// A newer audition was asked for.
    Stale,
}

/// ⛔⛔ **"A NEWER AUDITION OWNS THE VOICE"**, as the page reads it —
/// `{ stale: true }`: handled, by the newer one, so nothing is said and
/// nothing falls back (F2P-1, M3's closeout round two).
///
/// ▶ R4-3 answered it as a refused call (`Err`), so every hover the pointer
/// left mid-render was a failed IPC call — what the release probe's guard and
/// the app leg's fail on, over a path working exactly as meant — and the sync
/// auditions folded it into `false`, which the page reads as *"this could not
/// be played"*: a `.wav` pressed while a stop landed was called unreadable.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[ts(export, export_to = "../../../src/bindings/")]
pub struct Overtaken {
    /// Always `true` — the marker the page tells this answer apart by.
    #[ts(type = "true")]
    stale: bool,
}

impl Overtaken {
    /// The one value there is.
    pub const NEWER: Self = Self { stale: true };
}

/// ⛔ **What an audition that plays a sound answers**: `true` it plays,
/// `false` it had nothing to play (the page says why), or [`Overtaken`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[ts(export, export_to = "../../../src/bindings/")]
#[serde(untagged)]
pub enum Sounded {
    /// Whether it plays.
    Heard(bool),
    /// A newer audition owns the voice.
    Stale(Overtaken),
}

impl Sounded {
    /// ⛔ **A sound's answer, landed by `land`** — which hands the voice what
    /// was made and answers how that went. Stale at either step is
    /// [`Overtaken`].
    pub fn of<T>(made: Heard<T>, land: impl FnOnce(T) -> Heard<()>) -> Self {
        match made {
            Heard::Played(made) => land(made).into(),
            Heard::Nothing => Self::Heard(false),
            Heard::Stale => Self::Stale(Overtaken::NEWER),
        }
    }
}

impl From<Heard<()>> for Sounded {
    fn from(heard: Heard<()>) -> Self {
        match heard {
            Heard::Played(()) => Self::Heard(true),
            Heard::Nothing => Self::Heard(false),
            Heard::Stale => Self::Stale(Overtaken::NEWER),
        }
    }
}

/// ⛔ **What a rendered audition answers** — the music it plays (its length
/// and the clip to draw), `null` for *"nothing to play"* (the page falls back
/// to the instrument's own note), or [`Overtaken`], which never falls back.
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[ts(export, export_to = "../../../src/bindings/")]
#[serde(untagged)]
pub enum Rendered {
    /// What plays, or `None`: nothing to play.
    Heard(Option<MidiPreview>),
    /// A newer audition owns the voice.
    Stale(Overtaken),
}

impl Rendered {
    /// ⛔ **A render's answer, landed by `land`** — which hands the voice what
    /// was rendered and answers how that went, with what to tell the page it
    /// plays. Stale at either step is [`Overtaken`]; nothing at either is
    /// `None`.
    pub fn of<T>(rendered: Heard<T>, land: impl FnOnce(T) -> (Heard<()>, MidiPreview)) -> Self {
        match rendered {
            Heard::Stale => Self::Stale(Overtaken::NEWER),
            Heard::Nothing => Self::Heard(None),
            Heard::Played(rendered) => match land(rendered) {
                (Heard::Played(()), preview) => Self::Heard(Some(preview)),
                (Heard::Nothing, _) => Self::Heard(None),
                (Heard::Stale, _) => Self::Stale(Overtaken::NEWER),
            },
        }
    }
}

/// ⛔ **Every audition, numbered as it is asked for.**
#[derive(Debug)]
pub struct Auditions {
    asked: AtomicU64,
    /// ⛔ Held across a landing's check and its load — see [`Self::land`].
    landing: Mutex<()>,
    /// ⛔ One render at a time — see [`Self::render`].
    turn: Mutex<()>,
}

impl Default for Auditions {
    fn default() -> Self {
        Self::new()
    }
}

impl Auditions {
    /// None asked for yet.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            asked: AtomicU64::new(0),
            landing: Mutex::new(()),
            turn: Mutex::new(()),
        }
    }

    /// ⛔ Claim the next audition; anything slower still in flight is now stale.
    pub fn claim(&self) -> Ticket {
        Ticket(self.asked.fetch_add(1, Ordering::SeqCst) + 1)
    }

    /// Whether `ticket` is still the audition the producer asked for last.
    #[must_use]
    pub fn still_wanted(&self, ticket: Ticket) -> bool {
        self.asked.load(Ordering::SeqCst) == ticket.0
    }

    /// ⛔⛔ **RENDER AN AUDITION, IN ITS TURN — OR NOT AT ALL.** Renders run
    /// one at a time, as the library's one renderer runs them anyway; one whose
    /// audition a newer one has overtaken by its turn answers
    /// [`Heard::Stale`] and is never run. ⚠ Off the audio thread and off every
    /// command's thread: the caller is a blocking task.
    pub fn render<T>(&self, ticket: Ticket, render: impl FnOnce() -> Option<T>) -> Heard<T> {
        let _turn = self.turn.lock().unwrap_or_else(PoisonError::into_inner);
        if !self.still_wanted(ticket) {
            return Heard::Stale;
        }
        match render() {
            Some(rendered) => Heard::Played(rendered),
            None => Heard::Nothing,
        }
    }

    /// ⛔⛔ **AN AUDITION WITH NOTHING TO RENDER — A SOUND ALREADY MADE.**
    /// Checked and read at once, never in the renderer's turn: a kit sound
    /// whose kit is rendered waits for nothing (F2-3, M3's closeout round
    /// two). ▶ It took the turn like a render, and so waited behind whatever
    /// render held it — a stale hover's `Wavelyne Modelled Synth` build, ~1.6 s. ⚠ `read`
    /// is a moment's work (a copy of what is cached), never a render.
    pub fn ready<T>(&self, ticket: Ticket, read: impl FnOnce() -> Option<T>) -> Heard<T> {
        if !self.still_wanted(ticket) {
            return Heard::Stale;
        }
        read().map_or(Heard::Nothing, Heard::Played)
    }

    /// ⛔⛔ **LAND AN AUDITION IN THE VOICE — THE ONE DOOR.** The check and the
    /// load are one step under the landing's lock, so an audition asked for in
    /// between waits for this load and lands after it: whatever was asked for
    /// last is what is left playing. `load` answers whether it played.
    pub fn land(&self, ticket: Ticket, load: impl FnOnce() -> bool) -> Heard<()> {
        let _landing = self.landing.lock().unwrap_or_else(PoisonError::into_inner);
        if !self.still_wanted(ticket) {
            return Heard::Stale;
        }
        if load() {
            Heard::Played(())
        } else {
            Heard::Nothing
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{mpsc, Arc, Mutex};

    /// ⛔⛔ **R4-3 — A STALE AUDITION NEVER TAKES THE RENDERER.** ▶ Every
    /// row the pointer rested on queued a render behind the library's one
    /// renderer, and each ran in turn after the producer had moved on —
    /// seconds of work for sounds nobody would hear.
    #[test]
    fn a_stale_audition_is_never_rendered() {
        let auditions = Auditions::new();
        let left = auditions.claim();
        let _resting_on = auditions.claim();
        let mut rendered = false;
        let heard = auditions.render(left, || {
            rendered = true;
            Some(())
        });
        assert!(!rendered, "⛔ a row the producer had left was rendered");
        assert_eq!(heard, Heard::Stale, "⛔ stale read as {heard:?}");
        let now = auditions.claim();
        assert_eq!(auditions.render(now, || None::<()>), Heard::Nothing);
        assert_eq!(auditions.render(now, || Some(7)), Heard::Played(7));
    }

    /// ⛔⛔ **F2P-1 — STALE CROSSES TO THE PAGE AS ITSELF.** ▶ It crossed as a
    /// refused call, and the sync auditions as `false`. ⚠ The wire shapes the
    /// page reads (`src/state/preview.ts`): `true`/`false`, a clip or `null`,
    /// and `{ "stale": true }` for both.
    #[test]
    fn a_stale_audition_is_an_answer_of_its_own() {
        assert_eq!(json(&Sounded::from(Heard::Played(()))), "true");
        assert_eq!(json(&Sounded::from(Heard::Nothing)), "false");
        assert_eq!(json(&Sounded::from(Heard::Stale)), r#"{"stale":true}"#);

        let preview = MidiPreview {
            seconds: 2.0,
            ..MidiPreview::default()
        };
        let never_landed = |_: ()| -> (Heard<()>, MidiPreview) {
            unreachable!("nothing rendered is never landed")
        };
        assert_eq!(
            Rendered::of(Heard::Stale, never_landed),
            Rendered::Stale(Overtaken::NEWER),
            "⛔ a render overtaken before its turn"
        );
        assert_eq!(
            Rendered::of(Heard::Nothing, never_landed),
            Rendered::Heard(None)
        );
        assert_eq!(
            Rendered::of(Heard::Played(()), |()| (Heard::Stale, preview.clone())),
            Rendered::Stale(Overtaken::NEWER),
            "⛔ a render overtaken as it landed"
        );
        assert_eq!(
            Rendered::of(Heard::Played(()), |()| (Heard::Played(()), preview.clone())),
            Rendered::Heard(Some(preview))
        );
        assert_eq!(json(&Rendered::Heard(None)), "null");
        assert_eq!(
            json(&Rendered::Stale(Overtaken::NEWER)),
            r#"{"stale":true}"#
        );
    }

    /// An answer as it crosses to the page.
    fn json(value: &impl Serialize) -> String {
        serde_json::to_string(value).unwrap_or_default()
    }

    /// ⛔⛔ **F2-3 — A SOUND ALREADY RENDERED NEVER WAITS FOR THE RENDERER.**
    /// ▶ A kit sound clicked while a hover's render held the turn waited the
    /// whole render (an `Wavelyne Modelled Synth` build, ~1.6 s) though its kit had been
    /// rendered long before: every audition took the turn, cached or not.
    #[test]
    fn a_cached_audition_never_waits_for_a_render() {
        let auditions = Arc::new(Auditions::new());
        let rendering = auditions.claim();
        let (holding, held) = mpsc::channel();
        let render = {
            let auditions = Arc::clone(&auditions);
            std::thread::spawn(move || {
                auditions.render(rendering, || {
                    let _ = holding.send(());
                    std::thread::sleep(std::time::Duration::from_millis(600));
                    None::<()>
                })
            })
        };
        held.recv().expect("the render took the turn");
        let pressed = auditions.claim();
        let started = std::time::Instant::now();
        let heard = auditions.ready(pressed, || Some(7));
        let waited = started.elapsed();
        let _ = render.join();
        assert_eq!(heard, Heard::Played(7), "the cached sound did not play");
        assert!(
            waited < std::time::Duration::from_millis(50),
            "⛔ a cached sound waited {waited:?} behind a render it needs nothing from"
        );
        let overtaken = auditions.claim();
        let _ = auditions.claim();
        assert_eq!(
            auditions.ready(overtaken, || Some(7)),
            Heard::Stale,
            "⛔ an overtaken cached sound would still land"
        );
    }

    /// ⛔⛔ **R4-3 — THE NEWEST AUDITION IS THE ONE LEFT IN THE VOICE.** ▶ A
    /// render that had checked it was still wanted could be overtaken between
    /// the check and its load: a slot pressed in that gap played, and the
    /// older render then loaded over it.
    #[test]
    fn an_audition_asked_for_while_another_lands_is_the_one_left_playing() {
        let auditions = Arc::new(Auditions::new());
        let voice = Arc::new(Mutex::new(""));
        let older = auditions.claim();
        let (ready, checked) = mpsc::channel();
        let (go, proceed) = mpsc::channel::<()>();
        let landing = {
            let (auditions, voice) = (Arc::clone(&auditions), Arc::clone(&voice));
            std::thread::spawn(move || {
                auditions.land(older, || {
                    let _ = ready.send(());
                    let _ = proceed.recv();
                    *voice
                        .lock()
                        .unwrap_or_else(std::sync::PoisonError::into_inner) = "older";
                    true
                })
            })
        };
        checked.recv().expect("the older audition reached its load");
        let pressed = {
            let (auditions, voice) = (Arc::clone(&auditions), Arc::clone(&voice));
            std::thread::spawn(move || {
                let newer = auditions.claim();
                auditions.land(newer, || {
                    *voice
                        .lock()
                        .unwrap_or_else(std::sync::PoisonError::into_inner) = "newer";
                    true
                })
            })
        };
        std::thread::sleep(std::time::Duration::from_millis(100));
        let _ = go.send(());
        let _ = landing.join();
        assert_eq!(
            pressed.join().ok(),
            Some(Heard::Played(())),
            "the newer audition did not play"
        );
        assert_eq!(
            *voice
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner),
            "newer",
            "⛔ an older audition loaded over the one pressed after it"
        );
    }
}
