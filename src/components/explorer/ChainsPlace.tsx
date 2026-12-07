/**
 * ⛔⛔ **CHAINS — A WHOLE RACK WAVELYNE SHIPS, LOADED IN ONE PRESS** —
 * TASK-374A, TASK-679H.
 *
 * ▶ The rock guitars as a ready chain: *Overdriven Guitar* and *Distortion
 * Guitar*, the factory Electric Guitar dry into the Wavelyne Guitar Amp, then a delay and
 * a room after the amp (`wavelyne_app::chains`). The stage stands either as the
 * rock guitar.
 *
 * ▶ ⛔ **The vocal chains** (TASK-679H): about eighty, grouped by who they are for — Rap,
 * Singing, Backing, Spoken, Effect voices — each a voice's whole chain from its EQ to its room,
 * every figure from a published range (`docs/vocal-chains-sources.md`). Each is named by its
 * words in the producer's language (`chains.role.*` · `chains.flavour.*`), and the search finds
 * it by those, by its English name and by any device in it.
 *
 * ⚠ **Drawn as *My Sounds* is drawn, not as a list of devices**: a chain is
 * several devices, so its row names them in order — the search box finds a
 * chain by any of them — and its one key loads the whole chain onto the
 * selected track, in place of its rack, as one undo step (`chain_factory_load`).
 * ⚠ The guitars' names are the factory's words and are not translated, like the
 * instruments' and the devices' own; the shelf's label, its groups and its key are.
 *
 * ⛔ THE LAYOUT PASS (TASK-437I): a chain's *Load* is the kit's small icon on its
 * row — named, its name its tooltip, and with no track the tooltip says why —
 * and the devices in order ride on the kit's tooltip, not a native one.
 */

import { useEffect } from 'react';
import { useTranslation } from 'react-i18next';

import type { ChainRow } from '../../bindings/ChainRow';
import { loadChain, refreshChains, useChains } from '../../state/chains';
import { IconButton } from '../kit/IconButton';

interface Props {
  /** The selected track, which *Load* puts a chain on. */
  readonly track: string | null;
  /** The search box's text, lowercased and trimmed. */
  readonly needle: string;
}

/** ⛔ The shelf's groups, in the order they are drawn (TASK-679H). */
const GROUPS = ['guitars', 'rap', 'singing', 'backing', 'spoken', 'effects'] as const;

/** ⚠ The chain's name, every device in it, and its name as drawn. */
const matches = (row: ChainRow, label: string, needle: string): boolean =>
  needle === '' ||
  [label, row.name, ...row.devices].some((field) => field.toLowerCase().includes(needle));

/** ⚠ The devices in the order they play, as one line. */
const order = (row: ChainRow): string => row.devices.join(' › ');

export function ChainsPlace({ track, needle }: Props) {
  const { t } = useTranslation();
  const rows = useChains((store) => store.rows);

  useEffect(() => {
    void refreshChains();
  }, []);

  /** What a chain is called here: a vocal chain's words, a guitar's own name. */
  const labelOf = (row: ChainRow): string =>
    row.role && row.flavour
      ? `${t(`chains.role.${row.role}`)} · ${t(`chains.flavour.${row.flavour}`)}`
      : row.name;

  return (
    <div data-testid="chains-list" aria-label={t('places.chains')} role="group">
      {GROUPS.map((group) => {
        const shown = rows
          .filter((row) => (row.group ?? 'guitars') === group)
          .map((row) => ({ row, label: labelOf(row) }))
          .filter(({ row, label }) => matches(row, label, needle));
        if (shown.length === 0) return null;
        return (
          <section key={group} data-testid={`chains-group-${group}`}>
            <h3 className="wavelyne-browser-heading">{t(`chains.group.${group}`)}</h3>
            <ul
              className="wavelyne-browser-list"
              data-composite-rows
              aria-label={t(`chains.group.${group}`)}
            >
              {shown.map(({ row, label }) => (
                <li key={row.id}>
                  <span
                    className="wavelyne-browser-row"
                    data-testid={`chain-${row.id}`}
                    data-tip={order(row)}
                  >
                    <span className="wavelyne-browser-name">{label}</span>
                    <span className="wavelyne-browser-count">{order(row)}</span>
                  </span>
                  <span className="wavelyne-browser-actions" role="group" aria-label={label}>
                    <IconButton
                      glyph="add"
                      size="sm"
                      label={t('chains.load')}
                      description={t('chains.loadHint')}
                      testId={`chain-load-${row.id}`}
                      disabled={track === null}
                      disabledReason={t('plugins.noTrack')}
                      data-hint={t('chains.loadHint')}
                      onClick={() => {
                        if (track !== null) void loadChain(track, row.id);
                      }}
                    />
                  </span>
                </li>
              ))}
            </ul>
          </section>
        );
      })}
    </div>
  );
}
