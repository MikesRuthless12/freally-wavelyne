/**
 * ⛔⛔ **KICK AND BASS MATCH — THE EXPLORER'S PANEL** — TASK-444, FR-135 (the owner, 2026-11-04:
 * *Sub Matchmaker* made an explorer panel, *Kick and Bass Match*).
 *
 * ▶ Pick a kick in the folder the explorer is showing; every other sound in it is read as a bass
 * and ranked against it out of 100 — interval, roughness, low-frequency overlap and decay fit —
 * with the retune in cents that would put the kick on that bass's root, fifth or octave, and a
 * pair auditioned through the player under it (a bar of the kick, retuned, over the bass).
 *
 * ⚠ **Drawn when there is something to match**: a folder with two sounds or more. The reading is
 * Rust's, on a pool off the window's thread (`kick_bass_match`); the panel shows the numbers,
 * each with its words — never a colour alone.
 *
 * ⛔ Its look is THE LAYOUT PASS's (`design-system/freally-wavelyne/MASTER.md`): the panel
 * header, a selector window for the kick, one main key (*Rank the basses*), icon buttons to
 * audition, figures in tabular mono.
 */

import { useMemo, useState } from 'react';
import { useTranslation } from 'react-i18next';

import type { KickBassMatch as Match } from '../../bindings/KickBassMatch';
import type { KickBassRow } from '../../bindings/KickBassRow';
import type { Sounded } from '../../bindings/Sounded';

import { callBackend } from '../../lib/backend';
import { useBrowser } from '../../state/browser';
import { previewSounded } from '../../state/preview';
import { HardButton } from '../hardware/HardButton';
import { Dropdown } from '../kit/Dropdown';
import { IconButton } from '../kit/IconButton';
import { PanelHeader } from '../kit/Panel';

import './kickbass.css';

/**
 * The sounds a folder offers: its audio files. ⚠ By the row's kind alone — a folder named
 * `one shots.wav` is a folder (R4-7).
 */
function soundsOf(entries: readonly { name: string; path: string; kind: string }[]) {
  return entries.filter((entry) => entry.kind === 'audio');
}

/** A signed number of cents, as a producer reads it: `+12 ¢`, `−23 ¢`. */
function signedCents(cents: number, whole: Intl.NumberFormat): string {
  const sign = cents > 0.05 ? '+' : cents < -0.05 ? '−' : '';
  return `${sign}${whole.format(Math.abs(cents))} ¢`;
}

export function KickBassMatch() {
  const { t, i18n } = useTranslation();
  const entries = useBrowser((store) => store.listing.entries);
  const sounds = useMemo(() => soundsOf(entries), [entries]);
  const [kick, setKick] = useState<string | null>(null);
  /** ⛔ A ranking, with the kick it was read for. */
  const [ranked, setRanked] = useState<{ readonly kick: string; readonly match: Match } | null>(
    null,
  );
  const [busy, setBusy] = useState(false);

  if (sounds.length < 2) return null;
  const chosen =
    kick !== null && sounds.some((sound) => sound.path === kick) ? kick : sounds[0]?.path;
  if (chosen === undefined) return null;
  // ⛔ Shown only for the kick chosen now (R4-8): a ranking that lands after another kick was
  // picked, or after the folder changed, is another kick's — and its retunes are that kick's.
  const answer = ranked !== null && ranked.kick === chosen ? ranked.match : null;
  // ⚠ Made once a render, not once a cell: the table can run to every sound of the folder.
  const whole = new Intl.NumberFormat(i18n.language, { maximumFractionDigits: 0 });
  const tenths = new Intl.NumberFormat(i18n.language, { maximumFractionDigits: 1 });

  const rank = async () => {
    setBusy(true);
    const readFor = chosen;
    const basses = sounds.filter((sound) => sound.path !== readFor).map((sound) => sound.path);
    const match = await callBackend<Match>('kick_bass_match', { kick: readFor, basses });
    setRanked(match === undefined ? null : { kick: readFor, match });
    setBusy(false);
  };

  /**
   * ⛔ R4-14: through the player's own door (`previewSounded`, Find Similar's), so the player's
   * title, waveform and transport are the pair's. ▶ The pair replaced the preview voice's sound
   * and told the player nothing: it kept the last file's title and waveform — or showed nothing,
   * Stop disabled, over the pair — and a pair that could not play said nothing.
   */
  const audition = (row: KickBassRow) => {
    const kickName = sounds.find((sound) => sound.path === chosen)?.name ?? chosen;
    void previewSounded(
      () =>
        callBackend<Sounded>('kick_bass_audition', {
          kick: chosen,
          bass: row.path,
          cents: row.retuneCents ?? 0,
        }),
      `${kickName} + ${row.name}`,
    );
  };

  // ⚠ Each word by its own key, so the catalogues' gate sees every one.
  const targetWord = (target: string | null) =>
    target === 'fifth'
      ? t('kickBass.target.fifth')
      : target === 'octave'
        ? t('kickBass.target.octave')
        : t('kickBass.target.root');

  const kickView = answer?.kick ?? null;
  return (
    <section
      className="wavelyne-kickbass"
      data-testid="kick-bass-match"
      aria-label={t('kickBass.title')}
    >
      <PanelHeader
        title={t('kickBass.title')}
        actions={
          <HardButton
            primary
            data-testid="kick-bass-rank"
            disabled={busy}
            onClick={() => {
              void rank();
            }}
          >
            {t('kickBass.rank')}
          </HardButton>
        }
      >
        <Dropdown
          label={t('kickBass.kick')}
          value={chosen}
          testId="kick-bass-kick"
          options={sounds.map((sound) => ({ value: sound.path, label: sound.name }))}
          onChange={(path) => {
            setKick(path);
          }}
        />
      </PanelHeader>

      {busy ? (
        <p role="status" className="wavelyne-kickbass-status" data-testid="kick-bass-busy">
          {t('kickBass.ranking', { number: sounds.length - 1 })}
        </p>
      ) : null}

      {answer !== null && answer.kickRefused !== null ? (
        <p role="alert" className="wavelyne-kickbass-status" data-testid="kick-bass-kick-refused">
          {t('kickBass.kickUnreadable')}
        </p>
      ) : null}

      {kickView !== null ? (
        <p className="wavelyne-kickbass-kick" data-testid="kick-bass-kick-read">
          {kickView.note !== null
            ? t('kickBass.body', {
                note: kickView.note[0],
                cents: signedCents(kickView.note[1], whole),
              })
            : t('kickBass.noBody')}
        </p>
      ) : null}

      {answer !== null && answer.rows.length > 0 ? (
        <>
          <table className="wavelyne-kickbass-table" data-testid="kick-bass-rows">
            <thead>
              <tr>
                <th scope="col">{t('kickBass.bass')}</th>
                <th scope="col">{t('kickBass.score')}</th>
                <th scope="col">{t('kickBass.interval')}</th>
                <th scope="col">{t('kickBass.roughness')}</th>
                <th scope="col">{t('kickBass.overlap')}</th>
                <th scope="col">{t('kickBass.decayFit')}</th>
                <th scope="col">{t('kickBass.retune')}</th>
                <th scope="col">
                  <span className="wavelyne-visually-hidden">{t('kickBass.hear')}</span>
                </th>
              </tr>
            </thead>
            <tbody>
              {answer.rows.map((row) => (
                <tr key={row.path} data-testid={`kick-bass-row-${row.name}`}>
                  <th scope="row">
                    {row.name}
                    {row.root !== null ? (
                      <span className="wavelyne-kickbass-note">{row.root[1]}</span>
                    ) : null}
                  </th>
                  {row.score !== null ? (
                    row.score.map((part, at) => (
                      <td key={at} className="wavelyne-kickbass-figure">
                        {whole.format(part)}
                      </td>
                    ))
                  ) : row.refused !== null ? (
                    <td colSpan={5} className="wavelyne-kickbass-refused">
                      {t('kickBass.unreadable')}
                    </td>
                  ) : (
                    // ⛔ R4-13: read, but with no kick to score against (the kick could not be
                    // read, which the panel says above) — never called unreadable itself.
                    <td colSpan={5} className="wavelyne-kickbass-figure">
                      —
                    </td>
                  )}
                  <td className="wavelyne-kickbass-figure">
                    {row.retuneCents !== null
                      ? `${signedCents(row.retuneCents, whole)} · ${targetWord(row.target)}`
                      : '—'}
                  </td>
                  <td>
                    <IconButton
                      glyph="play"
                      size="sm"
                      label={t('kickBass.audition', { name: row.name })}
                      testId={`kick-bass-hear-${row.name}`}
                      disabled={row.refused !== null}
                      onClick={() => {
                        audition(row);
                      }}
                    />
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
          <p className="wavelyne-kickbass-status" data-testid="kick-bass-took">
            {t('kickBass.took', {
              number: answer.rows.length,
              seconds: tenths.format(answer.tookMs / 1000),
            })}
          </p>
        </>
      ) : null}
    </section>
  );
}
