/**
 * ⛔⛔ **FIND SIMILAR — THE EXPLORER'S LOOK-ALIKE SEARCH** — TASK-484/485, FR-147 (Freally
 * Doppel's plan, made the explorer's own: the owner's answer to TASK-480).
 *
 * ▶ Pick a sound or a MIDI loop in the folder the explorer is showing and press *Find similar*:
 * every look-alike in every folder the explorer knows comes back ranked out of 100, each with a
 * plain reason measured from the two files, and the pair heard as A, B or A+B through the
 * explorer's own preview voice.
 *
 * ⚠ **The index is the explorer's own, extended** (`wavelyne_explorer::similar::store`): the
 * first time the panel is opened in a session it is brought up to date in the background —
 * only new or changed files are read — with a bar that is a number, never a spinner
 * (TASK-092's rule). The reading is Rust's, on a pool off the window's thread.
 *
 * ⛔ Its look is THE LAYOUT PASS's (`design-system/freally-wavelyne/MASTER.md`): the panel
 * header, a selector window for the reference, ONE main key (*Find similar*), a segmented
 * switch for A / B / A+B, icon buttons to hear a row, figures in tabular mono.
 */

import { useEffect, useMemo, useRef, useState } from 'react';
import { useTranslation } from 'react-i18next';

import type { SimilarIndexState } from '../../bindings/SimilarIndexState';
import type { SimilarResults } from '../../bindings/SimilarResults';
import type { SimilarRow } from '../../bindings/SimilarRow';
import type { SimilarSide } from '../../bindings/SimilarSide';
import type { Sounded } from '../../bindings/Sounded';

import { callBackend } from '../../lib/backend';
import { useBrowser } from '../../state/browser';
import { previewSounded } from '../../state/preview';
import { HardButton } from '../hardware/HardButton';
import { Dropdown } from '../kit/Dropdown';
import { IconButton, IconToggle } from '../kit/IconButton';
import { PanelHeader } from '../kit/Panel';
import { Segmented } from '../kit/Segmented';

import { figure, reasonsText, refusedText, tierText } from './findSimilarWords';
import './findsimilar.css';

/** ⚠ How often the bar is asked for while a scan runs — four times a second. */
const POLL_MS = 250;

/** The files a folder offers as a reference: its sounds and its loops. */
function referencesOf(entries: readonly { name: string; path: string; kind: string }[]) {
  return entries.filter((entry) => entry.kind === 'audio' || entry.kind === 'midi');
}

export function FindSimilar() {
  const { t, i18n } = useTranslation();
  const entries = useBrowser((store) => store.listing.entries);
  const references = useMemo(() => referencesOf(entries), [entries]);
  const [open, setOpen] = useState(false);
  const [picked, setPicked] = useState<string | null>(null);
  const [index, setIndex] = useState<SimilarIndexState | null>(null);
  /**
   * ⛔ **The answer, with the reference it was found for** (488.2, R7-2): A is always that
   * file — never whatever the selector shows now, which falls to another folder's first sound
   * the moment the explorer moves.
   */
  const [found, setFound] = useState<{
    readonly reference: string;
    /** Its name, and whether it is a loop — what the player shows of A. */
    readonly name: string;
    readonly midi: boolean;
    readonly results: SimilarResults;
  } | null>(null);
  const answer = found?.results ?? null;
  const [busy, setBusy] = useState(false);
  const [side, setSide] = useState<SimilarSide>('both');
  const [polls, setPolls] = useState(0);
  const scanned = useRef(false);
  /** ⚠ Which ask is the newest: an answer to an older one — another reference since — is dropped. */
  const asked = useRef(0);

  // ⛔ Opened: the index brought up to date once a session, then its bar followed.
  useEffect(() => {
    if (!open) return;
    let live = true;
    const ask = async () => {
      const state = scanned.current
        ? await callBackend<SimilarIndexState>('find_similar_state', {})
        : await callBackend<SimilarIndexState>('find_similar_scan', {});
      scanned.current = true;
      if (!live) return;
      setIndex(state ?? null);
    };
    void ask();
    return () => {
      live = false;
    };
  }, [open, polls]);

  // ⚠ While a scan runs, ask again on a timer — and stop the moment it ends or the panel shuts.
  useEffect(() => {
    if (!open || index?.scanning == null) return;
    const timer = setTimeout(() => {
      setPolls((n) => n + 1);
    }, POLL_MS);
    return () => {
      clearTimeout(timer);
    };
  }, [open, index]);

  const chosen =
    picked !== null && references.some((entry) => entry.path === picked)
      ? picked
      : references[0]?.path;
  const number = (value: number, digits = 0) => figure(value, i18n.language, digits);

  const find = async () => {
    if (chosen === undefined) return;
    const reference = chosen;
    const entry = references.find((each) => each.path === reference);
    asked.current += 1;
    const mine = asked.current;
    setBusy(true);
    const results = await callBackend<SimilarResults>('find_similar_search', { file: reference });
    if (mine !== asked.current) return;
    setFound(
      results === undefined
        ? null
        : {
            reference,
            name: entry?.name ?? reference,
            midi: entry?.kind === 'midi',
            results,
          },
    );
    setBusy(false);
  };

  const rescan = async () => {
    const state = await callBackend<SimilarIndexState>('find_similar_scan', {});
    setIndex(state ?? null);
  };

  /**
   * ⛔ Heard through the explorer's player, which then shows it (488.2, R7-7): its title, its
   * waveform, and its transport live — never the last file's over this sound. ⚠ The path is the
   * one sound it is (what Grain Layers may take); a loop, or the pair, is no file of its own.
   */
  const hear = (row: SimilarRow) => {
    if (found === null) return;
    const { reference, name, midi } = found;
    const heard = side;
    const label = heard === 'a' ? name : heard === 'b' ? row.name : `${name} + ${row.name}`;
    const one =
      heard === 'a'
        ? { path: reference, midi }
        : heard === 'b'
          ? { path: row.path, midi: row.midi }
          : null;
    const path = one !== null && !one.midi ? one.path : undefined;
    void previewSounded(
      () =>
        callBackend<Sounded>('find_similar_audition', {
          file: reference,
          otherFile: row.path,
          side: heard,
          lagMs: row.lagMs,
        }),
      label,
      path,
    );
  };

  const scanning = index?.scanning ?? null;
  const refused = answer?.refused ?? null;

  return (
    <section
      className="wavelyne-findsimilar"
      data-testid="find-similar"
      aria-label={t('similar.title')}
    >
      <PanelHeader
        title={t('similar.title')}
        actions={
          <>
            {open ? (
              <HardButton
                primary
                data-testid="find-similar-find"
                data-hint={t('similar.findHint')}
                disabled={busy || chosen === undefined}
                onClick={() => {
                  void find();
                }}
              >
                {t('similar.find')}
              </HardButton>
            ) : null}
            <IconToggle
              glyph="findSimilar"
              label={t('similar.show')}
              data-hint={t('similar.showHint')}
              testId="find-similar-open"
              on={open}
              onChange={setOpen}
            />
          </>
        }
      />

      {open ? (
        <div className="wavelyne-findsimilar-body" data-testid="find-similar-body">
          <div className="wavelyne-findsimilar-controls">
            {chosen !== undefined ? (
              <Dropdown
                label={t('similar.reference')}
                value={chosen}
                testId="find-similar-reference"
                hint={t('similar.referenceHint')}
                options={references.map((entry) => ({ value: entry.path, label: entry.name }))}
                onChange={(path) => {
                  setPicked(path);
                  // ⚠ And a search still out for the old one is no longer waited for.
                  asked.current += 1;
                  setFound(null);
                  setBusy(false);
                }}
              />
            ) : (
              <p className="wavelyne-findsimilar-status" data-testid="find-similar-no-reference">
                {t('similar.noReference')}
              </p>
            )}
            <Segmented
              label={t('similar.side')}
              showLabel
              value={side}
              testId="find-similar-side"
              hint={t('similar.sideHint')}
              options={[
                { value: 'a', label: t('similar.sideA') },
                { value: 'b', label: t('similar.sideB') },
                { value: 'both', label: t('similar.sideBoth') },
              ]}
              onChange={setSide}
            />
          </div>

          {/* ⛔ The bar: a number, never a spinner — a real <progress> with a value AND a max. */}
          {scanning !== null ? (
            <p
              className="wavelyne-findsimilar-status"
              role="status"
              data-testid="find-similar-scanning"
            >
              <progress
                className="wavelyne-index-bar"
                data-testid="find-similar-bar"
                value={scanning.done}
                max={Math.max(scanning.total, 1)}
              />
              {t('similar.reading', {
                done: number(scanning.done),
                total: number(scanning.total),
                name: scanning.current,
              })}
              <IconButton
                glyph="stop"
                size="sm"
                label={t('similar.stop')}
                testId="find-similar-stop"
                onClick={() => {
                  void callBackend('find_similar_cancel', {});
                }}
              />
            </p>
          ) : index !== null ? (
            <p className="wavelyne-findsimilar-status" data-testid="find-similar-indexed">
              {t('similar.indexed', { sounds: number(index.sounds), loops: number(index.loops) })}
              {index.unprinted > 0
                ? ` · ${t('similar.unreadable', { number: number(index.unprinted) })}`
                : ''}
              <IconButton
                glyph="refresh"
                size="sm"
                label={t('similar.rescan')}
                testId="find-similar-rescan"
                data-hint={t('similar.rescanHint')}
                onClick={() => {
                  void rescan();
                }}
              />
            </p>
          ) : null}

          {busy ? (
            <p
              role="status"
              className="wavelyne-findsimilar-status"
              data-testid="find-similar-busy"
            >
              {t('similar.searching')}
            </p>
          ) : null}

          {refused !== null ? (
            <p
              role="alert"
              className="wavelyne-findsimilar-status"
              data-testid="find-similar-refused"
            >
              {refusedText(t, refused)}
            </p>
          ) : null}

          {answer !== null && refused === null && answer.rows.length === 0 ? (
            <p className="wavelyne-findsimilar-status" data-testid="find-similar-none">
              {t('similar.none', { number: number(answer.indexed) })}
            </p>
          ) : null}

          {answer !== null && answer.rows.length > 0 ? (
            <>
              <table className="wavelyne-findsimilar-table" data-testid="find-similar-rows">
                <thead>
                  <tr>
                    <th scope="col">{t('similar.file')}</th>
                    <th scope="col">{t('similar.score')}</th>
                    <th scope="col">{t('similar.why')}</th>
                    <th scope="col">
                      <span className="wavelyne-visually-hidden">{t('similar.hear')}</span>
                    </th>
                  </tr>
                </thead>
                <tbody>
                  {answer.rows.map((row) => (
                    <tr key={row.path} data-testid={`find-similar-row-${row.name}`}>
                      <th scope="row" title={row.path}>
                        {row.name}
                        <span className="wavelyne-findsimilar-folder">{row.folder}</span>
                      </th>
                      <td className="wavelyne-findsimilar-figure">
                        {number(row.score)}
                        <span className="wavelyne-findsimilar-tier">{tierText(t, row.tier)}</span>
                      </td>
                      <td className="wavelyne-findsimilar-why">
                        {reasonsText(t, row.reasons, i18n.language)}
                      </td>
                      <td>
                        <IconButton
                          glyph="play"
                          size="sm"
                          label={t('similar.play', { name: row.name })}
                          testId={`find-similar-hear-${row.name}`}
                          onClick={() => {
                            hear(row);
                          }}
                        />
                      </td>
                    </tr>
                  ))}
                </tbody>
              </table>
              <p className="wavelyne-findsimilar-status" data-testid="find-similar-took">
                {t('similar.took', {
                  number: number(answer.rows.length),
                  seconds: number(answer.tookMs / 1000, 1),
                })}
              </p>
            </>
          ) : null}

          {/* ⛔ NFR-005: the honest limits, said where the results are. */}
          <p className="wavelyne-findsimilar-limits" data-testid="find-similar-limits">
            {t('similar.limits')}
          </p>
        </div>
      ) : null}
    </section>
  );
}
