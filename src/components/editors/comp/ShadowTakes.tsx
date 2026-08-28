/**
 * ⛔ **Shadow Takes** — TASK-060, FR-019.
 *
 * ⛔ **RONIN NEVER THROWS A TAKE AWAY.** F-13: *"Never prune automatically, by
 * age, by count or by size. Never lose shadows on save/reload, on flatten, or on
 * export. Never hide the storage cost."* Comping does not delete, re-recording
 * does not delete, saving does not delete. The only way a take is ever lost is
 * *Delete take* on that specific take, and it confirms.
 *
 * ⛔ **The honest way to bound this is to say what it costs.** A DAW that quietly
 * threw away the take somebody wanted is a DAW nobody trusts with the take they
 * wanted — so the strip carries the number, in megabytes, where it can be read.
 *
 * ⚠ **A shadow is a take the comp does not choose**, decided by the SAME
 * `comp_at` the planner reads. A panel that decided for itself would show a
 * producer a list of takes they are actually hearing.
 */

import { useEffect, useState } from 'react';
import { useTranslation } from 'react-i18next';

import type { ShadowTakes as Shadows } from '../../../bindings/ShadowTakes';
import { callBackend } from '../../../lib/backend';
import { edit as arrangementEdit, useArrangement } from '../../../state/arrangement';
import { useMixer } from '../../../state/mixer';

/** Bytes in a megabyte, as a producer's file manager counts them. */
const MEGABYTE = 1024 * 1024;

/** What a size reads as. ⚠ One decimal — a shadow strip is not a disk utility. */
export function megabytes(bytes: number): string {
  return (bytes / MEGABYTE).toFixed(1);
}

export function ShadowTakes() {
  const { t } = useTranslation();
  const [shadows, setShadows] = useState<Shadows | null>(null);
  const [open, setOpen] = useState(false);
  const [confirming, setConfirming] = useState<string | null>(null);

  const selected = useMixer((state) => state.selected);
  // ⚠ Re-read when the clips change, so deleting a take or swiping the comp
  // updates the count without a second gesture.
  const clips = useArrangement((state) => state.clips);

  useEffect(() => {
    let alive = true;
    if (selected === null) {
      setShadows(null);
      return;
    }
    void callBackend<Shadows>('arrangement_shadows', { track: selected }).then((found) => {
      if (alive) setShadows(found ?? null);
    });
    return () => {
      alive = false;
    };
  }, [selected, clips]);

  if (shadows === null) return null;

  return (
    <div className="ronin-shadows" data-testid="shadow-takes">
      <button
        type="button"
        className="ronin-shadows-head"
        aria-expanded={open}
        data-testid="shadow-toggle"
        onClick={() => {
          setOpen(!open);
        }}
      >
        {/* ⛔ **The count and the cost, always visible.** Hiding either is what
            F-13 forbids: a producer must be able to see what they are keeping
            and what it is costing them, and then decide for themselves. */}
        <span data-testid="shadow-count">
          {t('editor.shadowTakes', { count: shadows.takes.length })}
        </span>
        <span className="ronin-shadows-size" data-testid="shadow-size">
          {t('editor.shadowSize', { megabytes: megabytes(shadows.bytes) })}
        </span>
      </button>

      {open && (
        <ul className="ronin-shadows-list" data-testid="shadow-list">
          {shadows.takes.map((take) => (
            <li key={take.clip} className="ronin-shadows-take" data-testid={`shadow-${take.clip}`}>
              <span className="ronin-shadows-name">{take.name}</span>
              <span className="ronin-shadows-lane">
                {t('editor.takeLane', { lane: take.lane + 1 })}
              </span>

              {/* ⛔ **Any shadow can be brought back into the comp.** It is the
                  same swipe the take lanes make — one operation, one press of
                  undo — over exactly the take's own span. */}
              <button
                type="button"
                className="ronin-roll-button"
                data-testid={`shadow-choose-${take.clip}`}
                onClick={() => {
                  void arrangementEdit({
                    do: 'compSwipe',
                    track: shadows.track,
                    fromTick: take.startTick,
                    toTick: take.startTick + take.lengthTicks,
                    lane: take.lane,
                  });
                }}
              >
                {t('editor.chooseTake')}
              </button>

              {/* ⛔ **The ONLY way a take is ever lost, and it confirms.** */}
              {confirming === take.clip ? (
                <>
                  <span className="ronin-shadows-warn" role="status">
                    {t('editor.deleteTakeConfirm')}
                  </span>
                  <button
                    type="button"
                    className="ronin-roll-button"
                    data-testid={`shadow-delete-yes-${take.clip}`}
                    onClick={() => {
                      setConfirming(null);
                      void arrangementEdit({ do: 'deleteTake', clip: take.clip });
                    }}
                  >
                    {t('editor.deleteTakeYes')}
                  </button>
                  <button
                    type="button"
                    className="ronin-roll-button"
                    data-testid={`shadow-delete-no-${take.clip}`}
                    onClick={() => {
                      setConfirming(null);
                    }}
                  >
                    {t('project.dismiss')}
                  </button>
                </>
              ) : (
                <button
                  type="button"
                  className="ronin-roll-button"
                  data-testid={`shadow-delete-${take.clip}`}
                  onClick={() => {
                    setConfirming(take.clip);
                  }}
                >
                  {t('editor.deleteTake')}
                </button>
              )}
            </li>
          ))}
        </ul>
      )}
    </div>
  );
}
