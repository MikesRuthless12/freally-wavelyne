//! ⛔⛔ **A WORKER THAT SLEEPS UNTIL IT IS NEEDED** — TASK-679D (the owner,
//! 2026-11-14: *"i want this project to be fast and nimble, not slow and hogging
//! the ram and cpu usage across the board e2e"*).
//!
//! ▶ Four threads woke on a timer whether or not there was work for them: the
//! playback worker fifty times a second, taking the project's lock with the
//! transport stopped; the masking radar's and the loudness meter's ten times a
//! second each with their panels closed; Retro Record's twenty times a second
//! with nothing held. ⚠ Each wake-up is a context switch on a machine whose
//! audio thread must not be starved, and the playback worker's took the lock
//! every command a producer presses waits on.
//!
//! - [`Waker`] is the bell one worker sleeps by: a command that gives it work
//!   rings it, and it answers at once rather than at its next tick.
//! - [`Pacer`] decides how long the playback worker may sleep after a pass.
//! - [`tick_while_on`] is the loop of a worker that ticks while a switch is on
//!   and parks while it is off.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::OnceLock;
use std::thread::Thread;
use std::time::{Duration, Instant};

/// ⛔ **The bell one worker sleeps by.**
///
/// ⚠ [`Self::wake`] takes no lock and allocates nothing (an atomic store and an
/// `unpark`), so any thread may ring it, the MIDI port's included. A ring that
/// comes before the worker sleeps is kept: its next [`Self::sleep`] returns at
/// once, so a wake is never lost between a worker's check and its sleep.
#[derive(Debug, Default)]
pub struct Waker {
    /// The thread this wakes, once it has adopted the bell.
    thread: OnceLock<Thread>,
    /// Rung since the worker last slept.
    rung: AtomicBool,
}

impl Waker {
    /// A bell no thread sleeps by yet.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            thread: OnceLock::new(),
            rung: AtomicBool::new(false),
        }
    }

    /// ⛔ **The calling thread is the one this wakes.** The first caller keeps
    /// it, and asks for prompt timers ([`crate::qos`]: on macOS a thread's
    /// timers may fire late by as much as its class allows, and these clocks pace
    /// the app); answers whether this call was that one.
    pub fn adopt(&self) -> bool {
        let first = self.thread.set(std::thread::current()).is_ok();
        if first {
            crate::qos::ask_for_prompt_timers();
        }
        first
    }

    /// ⛔ **Wakes the worker now**, or makes its next sleep return at once.
    pub fn wake(&self) {
        self.rung.store(true, Ordering::Release);
        if let Some(thread) = self.thread.get() {
            thread.unpark();
        }
    }

    /// ⛔ **Sleeps until rung, or for `limit` at most** (`None`: until rung).
    /// Answers whether it was rung.
    ///
    /// ⚠ Only the adopted thread may call this: it parks the caller. A spurious
    /// wake-up from `park` sleeps again, so a `None` sleep ends only on a ring.
    pub fn sleep(&self, limit: Option<Duration>) -> bool {
        let deadline = limit.map(|limit| Instant::now() + limit);
        loop {
            if self.rung.swap(false, Ordering::AcqRel) {
                return true;
            }
            match deadline {
                None => std::thread::park(),
                Some(deadline) => {
                    let now = Instant::now();
                    if now >= deadline {
                        return self.rung.swap(false, Ordering::AcqRel);
                    }
                    std::thread::park_timeout(deadline - now);
                }
            }
        }
    }
}

/// ⛔ **How often the playback worker tops the streams up while there is work:**
/// twenty milliseconds, against a ring that holds about seven hundred at 48 kHz.
pub const TICK: Duration = Duration::from_millis(20);

/// ⛔⛔ **THE LONGEST THE PLAYBACK WORKER SLEEPS WHEN NOTHING WAKES IT.**
///
/// ▶ Every command that moves the transport or the project rings the worker
/// ([`Waker::wake`]); this is the net under one that was missed. ⚠ A quarter of
/// a second keeps such a miss inside the play ring (about 680 ms at 48 kHz, 340
/// at 96 kHz) and inside the beat the notes are planned ahead by, up to 240 BPM.
pub const IDLE: Duration = Duration::from_millis(250);

/// ⛔ **After a ring, the passes the worker runs at [`TICK`] before it may
/// sleep again.**
///
/// ⚠ The transport takes a request (Play, a locate) at the audio thread's next
/// block, which can come after the pass the ring woke: a pass that read the
/// transport a moment before the block would find nothing new and go back to
/// sleep with the transport about to roll. Twelve passes are a quarter of a
/// second, longer than any block a device runs at.
pub const SETTLE_PASSES: u32 = 12;

/// ⛔⛔ **HOW LONG THE PLAYBACK WORKER MAY SLEEP AFTER A PASS.**
///
/// ▶ It slept twenty milliseconds whatever it found, and took the project's
/// lock every time: fifty passes a second with the transport stopped and every
/// stream full. ⚠ Now it ticks at [`TICK`] while the transport rolls, while a
/// pass had work, while what it reads moved, and for [`SETTLE_PASSES`] after a
/// ring; otherwise it sleeps for [`IDLE`], or until rung.
///
/// ⛔ **The first block after Play does not wait on this.** The streams are
/// full where the playhead stands before the worker sleeps (a pass with work
/// keeps it ticking), so the audio thread plays the moment it takes the
/// request; the ring wakes the worker at once to keep them topped up.
///
/// `F` is what the worker read before planning (the transport's observation,
/// the bank, the rate): anything a pass would act on that can change without a
/// ring.
#[derive(Debug)]
pub struct Pacer<F> {
    /// What the last pass read.
    last: Option<F>,
    /// Passes still to run at [`TICK`] after a ring.
    settle: u32,
}

impl<F> Default for Pacer<F> {
    fn default() -> Self {
        Self::new()
    }
}

impl<F> Pacer<F> {
    /// ⚠ Starts settling, as after a ring: the first passes fill the streams.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            last: None,
            settle: SETTLE_PASSES,
        }
    }

    /// ⛔ **The worker was rung**: a command gave it work, so it ticks for the
    /// next [`SETTLE_PASSES`].
    pub const fn woken(&mut self) {
        self.settle = SETTLE_PASSES;
    }
}

impl<F: PartialEq> Pacer<F> {
    /// ⛔ **After a pass, how long to sleep.** `seen` is what the pass read;
    /// `rolling` whether the transport is anything but stopped; `worked`
    /// whether the pass planned, read or published anything.
    pub fn after(&mut self, seen: F, rolling: bool, worked: bool) -> Duration {
        let moved = self.last.as_ref() != Some(&seen);
        self.last = Some(seen);
        let settling = self.settle > 0;
        self.settle = self.settle.saturating_sub(1);
        if rolling || worked || moved || settling {
            TICK
        } else {
            IDLE
        }
    }
}

/// ⛔ **A worker that ticks while a switch is on and parks while it is off** —
/// the masking radar's and the loudness meter's.
///
/// `pass` gets the time since the last pass that was on (`tick` for the first
/// after a park, never the minutes it was parked), and answers `Some(true)` when
/// it was on, `Some(false)` when it was off, and `None` to end the loop. ⛔ The
/// switch's command rings `waker` after turning it on.
pub fn tick_while_on(
    waker: &Waker,
    tick: Duration,
    mut pass: impl FnMut(Duration) -> Option<bool>,
) {
    waker.adopt();
    let mut last: Option<Instant> = None;
    loop {
        std::thread::sleep(tick);
        let now = Instant::now();
        let since = last.map_or(tick, |last| now.saturating_duration_since(last));
        match pass(since) {
            None => return,
            Some(true) => last = Some(now),
            Some(false) => {
                last = None;
                waker.sleep(None);
            }
        }
    }
}

/// ⛔⛔ **The clock tests' lines: held everywhere but GitHub's macOS runner** (the owner,
/// 2026-12-07: *"option 2 then fall back to 1 if you only need to"*). Option 2, the real fix, is
/// in: every pacing worker asks for user-interactive quality of service ([`crate::qos`]), and
/// GitHub's Mac grants it (`qos::tests`), yet its virtual machine still ran the timers late
/// (asleep 4 passes in 600 ms against a line of 3, down from 5; Retro Record's worker 3 in
/// 400 ms against 1). So there, and only there, a clock test prints its figures and fails only
/// when a worker never wakes (nothing within a second) or never sleeps (as many passes as the
/// old always-on tick made). On his PC, Linux, Windows and a real Mac every line holds.
#[cfg(test)]
pub(crate) mod clock_lines {
    use std::time::Duration;

    /// Whether this run holds the clock tests to their lines: not on GitHub's macOS runner.
    pub(crate) fn hold() -> bool {
        hold_on(
            cfg!(target_os = "macos"),
            std::env::var("GITHUB_ACTIONS").as_deref() == Ok("true"),
        )
    }

    /// [`hold`] on a machine said outright.
    pub(crate) fn hold_on(macos: bool, github: bool) -> bool {
        !(macos && github)
    }

    /// At most `line` passes; where the lines don't hold, fewer than `never` (the old tick's
    /// count over the same time: as many as that, and it never slept).
    pub(crate) fn at_most(count: u64, line: u64, never: u64) -> bool {
        at_most_on(hold(), count, line, never)
    }

    /// [`at_most`] on a machine said outright.
    pub(crate) fn at_most_on(hold: bool, count: u64, line: u64, never: u64) -> bool {
        if hold {
            count <= line
        } else {
            count < never
        }
    }

    /// At least `line` passes; where the lines don't hold, at least one (it woke).
    pub(crate) fn at_least(count: u64, line: u64) -> bool {
        at_least_on(hold(), count, line)
    }

    /// [`at_least`] on a machine said outright.
    pub(crate) fn at_least_on(hold: bool, count: u64, line: u64) -> bool {
        count >= if hold { line } else { 1 }
    }

    /// Within `line`; where the lines don't hold, within a second (it woke at all).
    pub(crate) fn within(took: Duration, line: Duration) -> bool {
        within_on(hold(), took, line)
    }

    /// [`within`] on a machine said outright.
    pub(crate) fn within_on(hold: bool, took: Duration, line: Duration) -> bool {
        took < if hold { line } else { Duration::from_secs(1) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// ⛔ The lines hold everywhere but GitHub's macOS runner, and there a worker that never
    /// wakes or never sleeps still fails.
    #[test]
    fn the_clock_lines_hold_everywhere_but_githubs_mac() {
        use clock_lines::{at_least_on, at_most_on, hold_on, within_on};
        assert!(hold_on(false, false) && hold_on(false, true) && hold_on(true, false));
        assert!(!hold_on(true, true));
        assert!(at_most_on(true, 3, 3, 30) && !at_most_on(true, 4, 3, 30));
        assert!(at_most_on(false, 4, 3, 30) && !at_most_on(false, 30, 3, 30));
        assert!(at_least_on(true, 10, 10) && !at_least_on(true, 9, 10));
        assert!(at_least_on(false, 1, 10) && !at_least_on(false, 0, 10));
        let ms = Duration::from_millis;
        assert!(within_on(true, ms(19), ms(20)) && !within_on(true, ms(21), ms(20)));
        assert!(within_on(false, ms(999), ms(20)) && !within_on(false, ms(1_000), ms(20)));
    }
    use std::sync::atomic::{AtomicU32, AtomicU8};
    use std::sync::Arc;

    /// ⚠ What "at once" means on a loaded test machine: no later than the old
    /// fixed tick could have been ([`TICK`]). A ring answers in well under a
    /// millisecond on a quiet one; the bound is the design's, not the
    /// scheduler's.
    const PROMPT: Duration = TICK;

    #[test]
    fn a_ring_before_the_sleep_is_kept() {
        let waker = Waker::new();
        waker.adopt();
        waker.wake();
        let began = Instant::now();
        assert!(waker.sleep(Some(Duration::from_secs(5))), "rung");
        assert!(began.elapsed() < Duration::from_secs(1));
        // ⚠ Kept once: the next sleep runs out.
        assert!(!waker.sleep(Some(Duration::from_millis(5))));
    }

    #[test]
    #[ignore = "a clock-reading test, run alone after the lanes by scripts/cargo-test-parallel.mjs (ALONE_TESTS)"]
    fn a_sleeping_worker_answers_a_ring_at_once() {
        let waker = Arc::new(Waker::new());
        let woke = Arc::new(std::sync::Mutex::new(None::<Instant>));
        let worker = {
            let waker = Arc::clone(&waker);
            let woke = Arc::clone(&woke);
            std::thread::spawn(move || {
                waker.adopt();
                let rung = waker.sleep(None);
                *woke.lock().unwrap() = Some(Instant::now());
                rung
            })
        };
        // ⚠ Long enough that the worker is parked, not on its way there.
        std::thread::sleep(Duration::from_millis(100));
        assert!(woke.lock().unwrap().is_none(), "asleep until rung");
        let rang = Instant::now();
        waker.wake();
        assert!(worker.join().unwrap());
        let woke = woke.lock().unwrap().expect("woke");
        assert!(
            woke.duration_since(rang) < PROMPT,
            "answered in {:?}",
            woke.duration_since(rang)
        );
    }

    #[test]
    fn a_stopped_session_with_nothing_to_do_sleeps() {
        let mut pacer = Pacer::new();
        // The first passes settle, as after a ring.
        for _ in 0..SETTLE_PASSES {
            assert_eq!(pacer.after(7_u32, false, false), TICK);
        }
        assert_eq!(pacer.after(7, false, false), IDLE);
        assert_eq!(pacer.after(7, false, false), IDLE);
    }

    #[test]
    fn rolling_work_or_a_move_ticks() {
        let mut pacer = Pacer::new();
        for _ in 0..=SETTLE_PASSES {
            pacer.after(1_u32, false, false);
        }
        assert_eq!(pacer.after(1, false, false), IDLE);
        assert_eq!(pacer.after(1, true, false), TICK, "rolling");
        assert_eq!(
            pacer.after(1, false, true),
            TICK,
            "a pass that filled a stream"
        );
        assert_eq!(pacer.after(2, false, false), TICK, "the playhead moved");
        assert_eq!(pacer.after(2, false, false), IDLE);
    }

    #[test]
    fn a_ring_ticks_until_the_transport_has_taken_the_request() {
        let mut pacer = Pacer::new();
        for _ in 0..=SETTLE_PASSES {
            pacer.after(0_u32, false, false);
        }
        pacer.woken();
        // ⚠ Play rang, and the audio thread has not taken it yet: nothing moved.
        for _ in 0..SETTLE_PASSES {
            assert_eq!(pacer.after(0, false, false), TICK);
        }
        assert_eq!(pacer.after(0, false, false), IDLE);
    }

    /// ⛔⛔ **Play is answered as promptly as the old tick answered it**: the
    /// worker's loop, asleep for [`IDLE`], passes within [`PROMPT`] of the ring
    /// (the old worker's next pass came anywhere up to a [`TICK`] after a
    /// press), and then holds [`TICK`] while the transport rolls.
    #[test]
    #[ignore = "a clock-reading test, run alone after the lanes by scripts/cargo-test-parallel.mjs (ALONE_TESTS)"]
    fn play_is_answered_at_once_and_then_every_tick() {
        let waker = Arc::new(Waker::new());
        let rolling = Arc::new(AtomicBool::new(false));
        let passes = Arc::new(std::sync::Mutex::new(Vec::<Instant>::new()));
        let stop = Arc::new(AtomicBool::new(false));
        let worker = {
            let (waker, rolling, passes, stop) = (
                Arc::clone(&waker),
                Arc::clone(&rolling),
                Arc::clone(&passes),
                Arc::clone(&stop),
            );
            std::thread::spawn(move || {
                waker.adopt();
                let mut pacer = Pacer::new();
                let mut wait = Duration::ZERO;
                while !stop.load(Ordering::Acquire) {
                    if waker.sleep(Some(wait)) {
                        pacer.woken();
                    }
                    passes.lock().unwrap().push(Instant::now());
                    wait = pacer.after(0_u32, rolling.load(Ordering::Acquire), false);
                }
            })
        };
        // Settled and asleep: a stopped session.
        std::thread::sleep(SETTLE_PASSES * TICK + IDLE + Duration::from_millis(100));
        let before = passes.lock().unwrap().len();
        std::thread::sleep(Duration::from_millis(600));
        let idle = passes.lock().unwrap().len() - before;
        // ⚠ Every figure printed, pass or fail, so a run on another machine (GitHub's Mac,
        // 2026-12-07) shows how near its line each one came.
        println!("[clock] asleep: {idle} passes in 600 ms (line: 3)");
        assert!(
            clock_lines::at_most(idle as u64, 3, 30),
            "{idle} passes in 600 ms asleep, where the old tick ran 30"
        );

        // ⛔ Play.
        let pressed = Instant::now();
        rolling.store(true, Ordering::Release);
        waker.wake();
        std::thread::sleep(Duration::from_millis(400));
        let after: Vec<Instant> = passes
            .lock()
            .unwrap()
            .iter()
            .copied()
            .filter(|at| *at >= pressed)
            .collect();
        let first = after.first().expect("a pass after Play");
        println!(
            "[clock] Play: first pass {:?} after it (line: {PROMPT:?}), {} passes in 400 ms rolling \
             (line: 12)",
            first.duration_since(pressed),
            after.len()
        );
        assert!(
            clock_lines::within(first.duration_since(pressed), PROMPT),
            "the first pass came {:?} after Play",
            first.duration_since(pressed)
        );
        // ⚠ And it ticks while rolling: about twenty in 400 ms.
        assert!(
            clock_lines::at_least(after.len() as u64, 12),
            "{} passes in 400 ms rolling",
            after.len()
        );
        stop.store(true, Ordering::Release);
        waker.wake();
        worker.join().unwrap();
    }

    /// ⛔ **The analysis threads park while their panels are closed.**
    #[test]
    #[ignore = "a clock-reading test, run alone after the lanes by scripts/cargo-test-parallel.mjs (ALONE_TESTS)"]
    fn a_switched_off_worker_parks_and_a_ring_brings_it_back() {
        const ON: u8 = 1;
        const END: u8 = 2;
        let waker = Arc::new(Waker::new());
        let state = Arc::new(AtomicU8::new(0));
        let passes = Arc::new(AtomicU32::new(0));
        let firsts = Arc::new(std::sync::Mutex::new(Vec::<Duration>::new()));
        let worker = {
            let (waker, state, passes, firsts) = (
                Arc::clone(&waker),
                Arc::clone(&state),
                Arc::clone(&passes),
                Arc::clone(&firsts),
            );
            std::thread::spawn(move || {
                let mut was_on = false;
                tick_while_on(&waker, Duration::from_millis(10), |since| {
                    passes.fetch_add(1, Ordering::AcqRel);
                    match state.load(Ordering::Acquire) {
                        END => None,
                        ON => {
                            if !was_on {
                                firsts.lock().unwrap().push(since);
                            }
                            was_on = true;
                            Some(true)
                        }
                        _ => {
                            was_on = false;
                            Some(false)
                        }
                    }
                });
            })
        };
        // Off: one look, then parked.
        std::thread::sleep(Duration::from_millis(300));
        let off = passes.load(Ordering::Acquire);
        println!("[clock] switched off: {off} passes in 300 ms (line: 1)");
        assert!(
            clock_lines::at_most(u64::from(off), 1, 30),
            "{off} passes in 300 ms switched off, where the old tick ran 30"
        );

        // On: it ticks.
        state.store(ON, Ordering::Release);
        waker.wake();
        std::thread::sleep(Duration::from_millis(300));
        let on = passes.load(Ordering::Acquire) - off;
        println!(
            "[clock] switched on: {on} passes in 300 ms (line: 10), the first told {:?}",
            firsts.lock().unwrap().first()
        );
        assert!(
            clock_lines::at_least(u64::from(on), 10),
            "{on} passes in 300 ms switched on"
        );
        // ⚠ The first pass after the park is told one tick passed, not the
        // 300 ms it was parked.
        assert!(firsts.lock().unwrap()[0] < Duration::from_millis(100));

        // Off again: parked again.
        state.store(0, Ordering::Release);
        std::thread::sleep(Duration::from_millis(50));
        let parked = passes.load(Ordering::Acquire);
        std::thread::sleep(Duration::from_millis(300));
        assert_eq!(passes.load(Ordering::Acquire), parked, "parked");

        state.store(END, Ordering::Release);
        waker.wake();
        worker.join().unwrap();
    }
}
