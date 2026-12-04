/**
 * ⛔⛔ **SHAPE: THE TWO FILTERS AND THE MIXER** — TASK-674. Each filter side by side: its switch
 * and type at the head, its curve (its model's own response, the morph type's dashed beside it
 * while the morph is up) with the newest voice's cutoff marked, its main knobs large, its type's
 * own controls and its morph under them; then the mixer — how the filters run, each one's level,
 * pan and sends, the direct path and the buses.
 */

import { useTranslation } from 'react-i18next';

import type { CurvesView } from '../../../bindings/CurvesView';
import { Cluster, Ctl } from './controls';
import { useFace, useLabel } from './face';
import { MIXER_BLOCKS, filter, filterBlocks, filterHead } from './layout';
import { FilterView } from './Lines';
import { useLive } from './live';
import { Blocks } from './Sources';

/** ⛔ One filter. */
function Filter({ u, curves }: { readonly u: number; readonly curves: CurvesView | null }) {
  const { t } = useTranslation();
  const { device, byId } = useFace();
  const cutoff = useLive(device, (live) => live.cutoffs[u - 1] ?? undefined);
  const name = useLabel(byId.get(filter(u, 'on'))?.param);
  return (
    <section
      className="wavelyne-wt-filter"
      aria-label={name}
      data-testid={`wt-filter${String(u)}`}
    >
      <div className="wavelyne-wt-source-head">
        {filterHead(u).map((id) => (
          <Ctl key={id} id={id} />
        ))}
      </div>
      <FilterView
        curve={curves?.filters[u - 1]}
        freqs={curves?.freqs ?? []}
        cutoff={cutoff}
        label={t('wavetable.filters.curve', { n: u })}
        testId={`wt-filter${String(u)}-curve`}
      />
      <Blocks blocks={filterBlocks(u)} testId={`wt-filter${String(u)}-blocks`} />
    </section>
  );
}

/** ⛔⛔ **The shape section.** */
export function ShapeSection({ curves }: { readonly curves: CurvesView | null }) {
  const { t } = useTranslation();
  return (
    <div className="wavelyne-wt-shape" data-testid="wt-shape">
      <div className="wavelyne-wt-filters">
        <Filter u={1} curves={curves} />
        <Filter u={2} curves={curves} />
      </div>
      <Cluster label={t('wavetable.groups.mixer')} testId="wt-mixer">
        <Blocks blocks={MIXER_BLOCKS} testId="wt-mixer-blocks" />
      </Cluster>
    </div>
  );
}
