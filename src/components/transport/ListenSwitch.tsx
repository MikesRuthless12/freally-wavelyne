/**
 * ⛔⛔ **PATTERN / SONG — WHAT PLAY PLAYS** — TASK-387C, FL Studio's PAT/SONG
 * switch, beside the transport (owner, 2026-10-31).
 *
 * ▶ *"In Pattern mode, Play loops the open pattern … Song mode is today's
 * transport."* Two buttons, one pressed: a toggle pair in the fleet's look —
 * gray off, white under the pointer, Freally green on, with the on rule's own
 * `:hover` (`.wavelyne-transport-button`'s, which Play and Float already use;
 * `styles/toggles.test.ts` holds it). Each is a real `<button>`, so Tab reaches
 * it and its text names it; the group says what the pair is for.
 *
 * ⛔ **It draws what Rust answered, never the click.** The switch lives in the
 * engine (`state/listening.ts`), read back as this mounts — *"remembered for
 * the session"* — so a reloaded or detached window shows it where it was left.
 *
 * ⚠ **The rack's open pattern is followed while it says *Pattern***: open
 * another pattern and that one loops, FL's rack. ⛔ Kept up with by the one
 * watcher this window runs (`useListeningSwitch`), which the Pattern Rack
 * starts too — R5C-2: a rack in a window of its own has no transport bar.
 */

import type { KeyboardEvent } from 'react';
import { useTranslation } from 'react-i18next';

import { listenTo, useListening, useListeningSwitch, type ListenMode } from '../../state/listening';
import { pageIsRtl } from '../kit/layer';

export function ListenSwitch() {
  const { t } = useTranslation();
  const mode = useListening((state) => state.mode);
  const asked = useListening((state) => state.asked);
  const problem = useListening((state) => state.problem);

  // ⛔ The switch where Rust holds it — the session's, not this window's.
  useListeningSwitch();

  const press = (side: ListenMode): void => {
    // ⚠ The side already on is not thrown again: the pattern it plays follows
    // the rack on its own. ⛔ "On" is the side the newest press ASKED for while
    // one is out (R5C-10), so Song pressed while a Pattern switch is still out
    // is sent — the last press wins.
    if (side === (asked ?? mode)) return;
    void listenTo(side);
  };

  /**
   * ⛔ **THE LAYOUT PASS** — TASK-437I: a segmented switch, `aria-pressed` per
   * cap (MASTER.md § 2). The arrows move between the two, mirrored right to
   * left; moving is not throwing — Enter or Space does that, as on any button.
   */
  const onKeyDown = (event: KeyboardEvent<HTMLDivElement>): void => {
    const rtl = pageIsRtl();
    const forward = event.key === (rtl ? 'ArrowLeft' : 'ArrowRight');
    const back = event.key === (rtl ? 'ArrowRight' : 'ArrowLeft');
    if (!forward && !back) return;
    const sides = [...event.currentTarget.querySelectorAll<HTMLButtonElement>('button')];
    const at = sides.indexOf(event.target as HTMLButtonElement);
    if (at < 0) return;
    event.preventDefault();
    sides[(at + (forward ? 1 : sides.length - 1)) % sides.length]?.focus();
  };

  return (
    <>
      <div
        role="group"
        className="wavelyne-transport-listen wavelyne-kit-well"
        aria-label={t('transport.listen.label')}
        data-testid="transport-listen"
        onKeyDown={onKeyDown}
      >
        <button
          type="button"
          className="wavelyne-transport-button"
          data-role="listen-pattern"
          aria-pressed={mode === 'pattern'}
          data-hint={t('hints.listenPattern')}
          data-testid="transport-listen-pattern"
          onClick={() => {
            press('pattern');
          }}
        >
          {t('transport.listen.pattern')}
        </button>
        <button
          type="button"
          className="wavelyne-transport-button"
          data-role="listen-song"
          aria-pressed={mode === 'song'}
          data-hint={t('hints.listenSong')}
          data-testid="transport-listen-song"
          onClick={() => {
            press('song');
          }}
        >
          {t('transport.listen.song')}
        </button>
      </div>
      {/* ⛔ A refusal is a sentence, never a switch that silently stays put. */}
      {problem !== null && (
        <output
          className="wavelyne-transport-warning"
          role="alert"
          data-testid="transport-listen-problem"
        >
          {problem}
        </output>
      )}
    </>
  );
}
