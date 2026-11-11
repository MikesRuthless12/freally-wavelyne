/**
 * ⛔⛔ **SESSION TIMELAPSE** — TASK-120, FR-060, § F-25.
 *
 * ▶ *"A finished 'how I made this beat' video from a session you were going to
 * have anyway."*
 *
 * # ⛔ There is no toggle and no recording dot, and their absence is the feature
 *
 * § F-25 put a capture switch in the titlebar. The owner voided it on
 * 2026-09-09: the frames are **derived from the operation log at export time**,
 * so there is nothing to arm. ⚠ That also removes § F-25's own worst case — the
 * producer who had the session of their life and never pressed record. This
 * dialog says so in its first line, because a producer who expects to have had
 * to arm something will otherwise assume this one is empty.
 *
 * # ⛔ It says an APNG is not a video, BEFORE the export and not after
 *
 * The output plays in every browser and previews in Discord, and it cannot go
 * to YouTube or TikTok. Discovering that at somebody else's upload box is the
 * failure this warning exists to prevent, so it is not behind a tooltip.
 *
 * # ⚠ There is deliberately no preview
 *
 * The picture is rasterised in Rust. A preview would be a second renderer on
 * this side of the seam, and two renderers is two answers — the shape this
 * project keeps finding. What is previewed instead is what can be known without
 * drawing anything: the chapter list, the frame count and the session's length.
 */

import { useState } from 'react';
import { useTranslation } from 'react-i18next';

import type { ChapterCause } from '../../bindings/ChapterCause';
import type { FrameSize } from '../../bindings/FrameSize';
import type { TimelapsePlan } from '../../bindings/TimelapsePlan';
import {
  closeTimelapse,
  exportTimelapse,
  setTimelapseOptions,
  useTimelapse,
} from '../../state/timelapse';
import { Selector } from '../controls/Selector';
import { Toggle } from '../controls/Toggle';
import { useModalKeys, useModalSound } from '../motion/useModal';
import { HardButton } from '../hardware/HardButton';
import { IconButton } from '../kit/IconButton';

/**
 * ⛔ **A record, not a template literal.** An eighth chapter cause must be a
 * compile error here, not a raw key rendered into a chapter list — the same
 * rule `SCALE_KEYS` follows in `lib/notes`, for the same reason. ⚠ The keys are
 * `ChapterCause::label_key`'s in Rust, and `timelapse_chapters.rs` holds all
 * eighteen catalogues to that list.
 */
const CHAPTER_KEYS: Record<ChapterCause, string> = {
  sessionStart: 'timelapse.chapter.sessionStart',
  firstAudioClip: 'timelapse.chapter.firstAudioClip',
  firstMidiClip: 'timelapse.chapter.firstMidiClip',
  firstGroupClip: 'timelapse.chapter.firstGroupClip',
  firstMixerTouch: 'timelapse.chapter.firstMixerTouch',
  firstDevice: 'timelapse.chapter.firstDevice',
  roomOpened: 'timelapse.chapter.roomOpened',
};

/** The lengths the dialog offers, in seconds of output. */
const LENGTHS = [5, 10, 15, 30, 60] as const;
/** The frame rates it offers. ⚠ Bounded by `MIN_FPS`/`MAX_FPS` in Rust. */
const RATES = [6, 12, 15, 24, 30] as const;
/** The two frame sizes. ⚠ `FrameSize` in Rust, so a third is a compile error. */
const SIZES: readonly FrameSize[] = ['small', 'large'];

/** `mm:ss`, for a chapter's place in the exported animation. */
function stamp(seconds: number): string {
  const whole = Math.max(0, Math.floor(seconds));
  return `${String(Math.floor(whole / 60)).padStart(2, '0')}:${String(whole % 60).padStart(2, '0')}`;
}

export function Timelapse() {
  const { t } = useTranslation();
  const open = useTimelapse((state) => state.open);
  const held = useTimelapse((state) => state.plan);
  const options = useTimelapse((state) => state.options);

  // ⛔⛔ **A REOPENED DIALOG SHOWED THE LAST SESSION'S PLAN.** `openTimelapse`
  // re-reads, but the store keeps the previous `plan` until the reply lands —
  // so reopening drew the frame count and chapters of whatever session it was
  // last opened on, with Export enabled over them. ▶ The plan held at the
  // moment the dialog opens belongs to the LAST opening; it is treated as "not
  // arrived yet" until a newer one replaces it. ⚠ Adjusted during render, so
  // the stale plan is never painted even for one frame.
  const [wasOpen, setWasOpen] = useState(open);
  const [stale, setStale] = useState<TimelapsePlan | null>(null);
  if (open !== wasOpen) {
    setWasOpen(open);
    setStale(open ? held : null);
  }
  const plan = held !== null && held === stale ? null : held;
  const working = useTimelapse((state) => state.working);
  const report = useTimelapse((state) => state.report);
  const problem = useTimelapse((state) => state.problem);

  // ⛔ **The return value is the whole mechanism.** `SessionCard` called this
  // hook and threw the result away, so Escape did nothing and Tab walked the
  // chrome behind the scrim. Every modal binds both halves.
  const keys = useModalKeys<HTMLDivElement>(open, closeTimelapse);
  // ⛔ Its interface sounds: `modal.open` and `modal.close`.
  useModalSound(open);

  if (!open) return null;

  const chapters = plan?.chapters ?? [];
  // ⚠ The labels the sidecar will carry, translated here because Rust has no
  // locale — and in the plan's own order, which is what the backend indexes by.
  const labels = chapters.map((chapter) => t(CHAPTER_KEYS[chapter.cause]));
  // ⚠ `exportable` is the backend's word for "this session has a span to
  // sample". A plan that has not arrived yet is not exportable either, which is
  // why the button reads the plan rather than the absence of a problem.
  const exportable = plan?.exportable === true;

  return (
    <div className="wavelyne-modal-scrim" data-testid="timelapse">
      <div
        ref={keys.ref}
        className="wavelyne-modal wavelyne-modal-card"
        role="dialog"
        aria-modal="true"
        aria-label={t('timelapse.title')}
        onKeyDown={keys.onKeyDown}
      >
        <header className="wavelyne-modal-header" data-fluid-row>
          <h2 className="wavelyne-modal-title">{t('timelapse.title')}</h2>
          <span className="wavelyne-region-fill" aria-hidden="true" />
          {/* ⛔ TASK-437I: Close an icon in the dialog's bar; Export the one key. */}
          <IconButton
            label={t('timelapse.close')}
            glyph="cancel"
            size="sm"
            testId="timelapse-close"
            onClick={closeTimelapse}
          />
        </header>

        <div className="wavelyne-card-body">
          {/* ⛔ Nothing was recorded, and a producer needs to be told that
              before they look for the recording they never made. */}
          <p className="wavelyne-field-description" data-testid="timelapse-derived">
            {t('timelapse.derived')}
          </p>
          {/* ⛔ § F-25's Q5 cost, stated before the export rather than after. */}
          <p className="wavelyne-card-warning" data-testid="timelapse-not-a-video">
            {t('timelapse.notAVideo')}
          </p>

          {plan !== null && !exportable ? (
            /* ⛔ The empty state. A session with no span cannot be sampled, and
               an Export button over it would be a button that does nothing. */
            <p className="wavelyne-field-description" data-testid="timelapse-too-short">
              {t('timelapse.tooShort')}
            </p>
          ) : (
            <>
              {/* ⛔ SB9: the product's `Selector`, three times. These were bare
                  `<select>`s — the platform's unstyled default inside a dialog
                  whose every other control is the product's own. */}
              <Selector
                label={t('timelapse.length')}
                value={String(options.seconds)}
                options={LENGTHS.map((seconds) => ({
                  value: String(seconds),
                  label: t('timelapse.seconds', { count: seconds }),
                }))}
                onChange={(seconds) => {
                  void setTimelapseOptions({ seconds: Number(seconds) });
                }}
                testId="timelapse-length"
              />

              <Selector
                label={t('timelapse.rate')}
                value={String(options.fps)}
                options={RATES.map((fps) => ({ value: String(fps), label: String(fps) }))}
                onChange={(fps) => {
                  void setTimelapseOptions({ fps: Number(fps) });
                }}
                testId="timelapse-rate"
              />

              <Selector<FrameSize>
                label={t('timelapse.size')}
                value={options.size}
                options={SIZES.map((size) => ({
                  value: size,
                  label: size === 'small' ? t('timelapse.sizeSmall') : t('timelapse.sizeLarge'),
                }))}
                onChange={(size) => {
                  void setTimelapseOptions({ size });
                }}
                testId="timelapse-size"
              />

              {/* ⚠ The rendered switch, as every other on/off setting is
                  (owner, 2026-10-06). */}
              <div className="wavelyne-card-toggle">
                <Toggle
                  label={t('timelapse.includeChapters')}
                  checked={options.includeChapters}
                  testId="timelapse-include-chapters"
                  onChange={(on) => {
                    void setTimelapseOptions({ includeChapters: on });
                  }}
                />
              </div>

              {plan !== null && (
                <>
                  <div className="wavelyne-field-row">
                    <span className="wavelyne-field-text">
                      <span className="wavelyne-field-label">{t('timelapse.willWrite')}</span>
                    </span>
                    <span className="wavelyne-readout" data-testid="timelapse-frames">
                      {t('timelapse.frames', { count: plan.frames })}
                    </span>
                  </div>

                  {/* ⛔ § F-25: *"Chapters are editable before export."* ⚠ They
                      are not editable here and that is deliberate — a chapter
                      is DERIVED from an operation, so an edited label would be
                      a second, un-derived source of truth that the next export
                      would silently throw away. What is offered instead is the
                      derivation, visible, before anything is written. */}
                  <h3 className="wavelyne-field-label">{t('timelapse.chapters')}</h3>
                  {chapters.length === 0 ? (
                    <p className="wavelyne-field-description" data-testid="timelapse-no-chapters">
                      {t('timelapse.noChapters')}
                    </p>
                  ) : (
                    <ul data-testid="timelapse-chapter-list">
                      {chapters.map((chapter, at) => (
                        <li key={`${chapter.cause}-${String(chapter.lamport)}`}>
                          <span className="wavelyne-readout">
                            {stamp(chapter.through * options.seconds)}
                          </span>{' '}
                          {labels[at]}
                        </li>
                      ))}
                    </ul>
                  )}
                </>
              )}
            </>
          )}

          {working && (
            <p
              role="status"
              className="wavelyne-field-description"
              data-testid="timelapse-working"
            >
              {t('timelapse.working')}
            </p>
          )}
          {report !== null && (
            <p role="status" className="wavelyne-card-warning" data-testid="timelapse-saved">
              {report.chaptersPath === null
                ? t('timelapse.saved')
                : t('timelapse.savedWithChapters')}
            </p>
          )}
          {problem !== undefined && (
            <p role="alert" className="wavelyne-card-warning" data-testid="timelapse-problem">
              {problem}
            </p>
          )}
        </div>

        <footer className="wavelyne-card-actions" data-fluid-row>
          <HardButton
            primary
            data-testid="timelapse-export"
            disabled={!exportable || working}
            onClick={() => {
              void exportTimelapse(labels);
            }}
          >
            {t('timelapse.export')}
          </HardButton>
        </footer>
      </div>
    </div>
  );
}
