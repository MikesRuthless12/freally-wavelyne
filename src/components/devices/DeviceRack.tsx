/**
 * ⛔ **The device rack — the list the cards live in** — TASK-071A.
 *
 * ⚠ **What already existed and why it was not enough.** `Track.chain` has been
 * an ordered `[Device]` since Phase 0, `prd.md` § 8.4 names a "device rack" tab
 * and § 8.5 names "device chain slots" — but those are **prose, not tasks**.
 * Nothing built the list the devices live in, and *"a hosted plugin you can load
 * but cannot see, move or remove is worse than one you cannot load."*
 *
 * ⛔ **Collapsed past a few devices.** A rack of twelve at full height is a
 * scroll, and the thing a producer looks at the rack *for* is the order.
 *
 * ⛔ **Reordering is on POINTER events.** WebView2 hands every in-page HTML5
 * drag to Tauri's file-drop handler before the page sees it, so `draggable` is
 * wired, green in Chromium, and dead in the shipped app — the trap that killed
 * the mixer's reorder at Phase 4. See `lib/pointerDrag.ts`.
 */

import { useEffect, useState } from 'react';
import { useTranslation } from 'react-i18next';

import { PLUGIN_DRAG_GROUP, type PointerDrag } from '../../lib/pointerDrag';
import {
  applyDeviceRecipe,
  closeDevicePanel,
  deviceRecipe,
  gapRefusal,
  locateDevice,
  moveDevice,
  openDeviceEditor,
  openDevicePanel,
  previewDeviceRecipe,
  recallChainPreset,
  refreshRack,
  reloadDevice,
  removeDevice,
  saveChainPreset,
  setDeviceEnabled,
  groupDevices,
  setDeviceParam,
  setGroupCollapsed,
  setGroupEnabled,
  setRackCollapsed,
  ungroupDevices,
  useRack,
} from '../../state/plugins';
import { useMixer } from '../../state/seam';

import { ChainDropTarget } from './ChainDropTarget';
import { ChainPresetMenu } from './ChainPresetMenu';
import { DeviceCardView } from './DeviceCard';
import { DevicePanel } from './DevicePanel';

export function DeviceRack() {
  const { t } = useTranslation();
  // ⛔ **The rack follows the mixer's selection.** One selection in the
  // product: two would be two answers to "which track am I working on", which
  // is the owner's own reason the mixer and the arrangement share theirs.
  const track = useMixer((state) => state.selected);
  const view = useRack((state) => state.view);
  const collapsed = useRack((state) => state.collapsed);
  const refusal = useRack((state) => state.refusal);
  const picked = useRack((state) => state.picked);
  const panel = useRack((state) => state.panel);
  const panelFor = useRack((state) => state.panelFor);
  // ⛔ **The device's own line, fetched when its panel opens** — TASK-084.
  //
  // ⚠ **Not derived in this file from the panel's values.** The format, the
  // version and the encoding all live in `wavelyne_dsp::preset`, and a second
  // writer here would produce lines the reader there stopped accepting the
  // first time either changed.
  const [line, setLine] = useState<string | undefined>(undefined);
  useEffect(() => {
    // ⚠ No track selected is an ordinary state, not an error — the rack draws
    // its empty message and there is nothing to make a line out of.
    if (panelFor === undefined || track === null) {
      setLine(undefined);
      return;
    }
    let current = true;
    void deviceRecipe(track, panelFor).then((got) => {
      if (current) setLine(got);
    });
    return () => {
      current = false;
    };
  }, [track, panelFor, panel]);
  const [dragging, setDragging] = useState<string | null>(null);
  const [over, setOver] = useState<string | null>(null);

  useEffect(() => {
    void refreshRack(track);
    // ⚠ A panel belongs to a device on a track, so changing track closes it.
    // Leaving it open would draw one track's device over another's rack.
    closeDevicePanel();
  }, [track]);

  /**
   * ⛔⛔ **WHICH CARDS ARE PICKED FOR GROUPING** — TASK-102.
   *
   * ▶ Owner, 2026-09-04: *"you need to be able to group them together."* A
   * group has to be MADE by somebody, and without a gesture the whole feature
   * would be a mechanism with no caller — which is this project's signature
   * defect, fourteen instances deep.
   *
   * ⚠ **Local to the rack, not in the store.** A tick against a card is
   * ephemeral: it means *"I am about to group these"*, and a producer who
   * switches track and comes back has finished that thought.
   *
   * ⛔ **Declared above the `track === null` return.** A hook after an early
   * return is a hook called conditionally, and React's order rule is not
   * advice — ESLint caught it here.
   */
  const [picking, setPicking] = useState<readonly string[]>([]);

  if (track === null) {
    return (
      <p className="wavelyne-region-empty" data-testid="rack-no-track">
        {t('devices.noTrack')}
      </p>
    );
  }

  const order = view.cards.map((card) => card.id);

  const commitReorder = (from: string, to: string | null): void => {
    setDragging(null);
    setOver(null);
    if (to === null || from === to) return;
    const fromAt = order.indexOf(from);
    const toAt = order.indexOf(to);
    if (fromAt < 0 || toAt < 0) return;
    // ⛔ **Dragging forward lands AFTER the target; dragging back lands
    // before.** ⚠ Using the target's own index either way is the obvious
    // version and it is wrong in one direction — dragging the first card onto
    // the second takes it out and puts it back, so the drag appears to do
    // nothing. The mixer's reorder carries the same note for the same reason.
    void moveDevice(track, from, fromAt < toAt ? toAt + 1 : toAt);
  };

  const reorder: PointerDrag = {
    group: 'device-card',
    onStart: setDragging,
    onOver: setOver,
    onEnd: commitReorder,
  };

  return (
    <section
      className="wavelyne-device-rack"
      data-testid="device-rack"
      data-collapsed={collapsed ? 'true' : 'false'}
      aria-label={t('devices.rack')}
    >
      <header className="wavelyne-device-rack-head">
        <h2>{t('devices.rack')}</h2>
        {/* ⛔ **The chain's whole delay, in one place.** It is what the mixer
            compensates every other track by, and a producer who cannot see it
            cannot tell a latent chain from a slow machine. */}
        <span className="wavelyne-device-rack-latency" data-testid="rack-latency">
          {t('devices.chainLatency', {
            samples: view.totalLatencySamples,
            ms: view.totalLatencyMs.toFixed(1),
          })}
        </span>
        {/* ⛔ **Save a whole rack, and recall one** — TASK-084A. ⚠ In the
            rack's own header rather than on a device, because what it saves is
            the chain and its order, not any one device's settings. */}
        {track !== null && (
          <ChainPresetMenu
            hasDevices={view.cards.length > 0}
            onSave={(name) => saveChainPreset(track, name)}
            onRecall={() => recallChainPreset(track)}
          />
        )}
        {/* ⛔⛔ **MAKE A GROUP OF WHAT IS TICKED** — TASK-102.
            ⚠ **Only once two are ticked**, because a group of one is not a
            group — `wavelyne_project::groups` refuses it, and a button that can
            only fail is one this project does not draw. */}
        {picking.length > 1 ? (
          <button
            type="button"
            data-testid="rack-group"
            onClick={() => {
              void groupDevices(track, picking, t('devices.newGroup'));
              setPicking([]);
            }}
          >
            {t('devices.group')}
          </button>
        ) : null}
        {view.cards.length > 0 ? (
          <button
            type="button"
            data-testid="rack-collapse"
            aria-pressed={collapsed}
            onClick={() => setRackCollapsed(!collapsed)}
          >
            {collapsed ? t('devices.expand') : t('devices.collapse')}
          </button>
        ) : null}
      </header>

      {refusal !== undefined && refusal !== '' ? (
        <p className="wavelyne-device-refusal" role="status" data-testid="rack-refusal">
          {refusal}
        </p>
      ) : null}

      {view.cards.length === 0 ? (
        <p className="wavelyne-region-empty" data-testid="rack-empty">
          {t('devices.empty')}
        </p>
      ) : null}

      {/* ⛔ **A gap before every card and one after the last**, so a plugin
          dragged out of the Plugins tab can land anywhere § 2.4a allows — and
          the ones it does not allow say why, before the drop rather than after
          it (§ F-34). */}
      <ol className="wavelyne-device-list">
        <li className="wavelyne-chain-gap-row">
          <ChainDropTarget
            index={0}
            group={PLUGIN_DRAG_GROUP}
            active={picked !== undefined}
            refusal={picked === undefined ? undefined : gapRefusal(view, picked.domain, 0)}
          />
        </li>
        {view.cards.map((card, index) => (
          <li className="wavelyne-chain-slot" key={card.id}>
            {/* ⛔⛔ **THE GROUP HEADING, WHERE THE DOMAIN CHANGES.**

                ▶ Owner instruction, 2026-09-02: the cards *"be grouped"*.

                ⛔ **By DOMAIN, because that is the grouping the chain already
                has.** § 2.4a says a chain reads `Note* Instrument? Audio*` and
                `gapRefusal` enforces it — so the rack was already three groups
                and only the drop refusals said so, *after* a producer tried
                something. A heading says it before.

                ⚠ **Derived from the order, not stored.** The cards arrive in
                render order and the domains cannot interleave, so "did the
                domain change since the card above?" is the whole rule. A stored
                grouping would be a second opinion about a structure the chain
                already guarantees — and one that could disagree with it. */}
            {/* ⛔⛔ **THE PRODUCER'S OWN GROUP, WITH ITS ONE DOT** — TASK-102.

                ▶ Owner, 2026-09-04: *"when you group the effects/plugins
                together that it's just one dot that fills and is hollow when it
                is on and off for the entire group."*

                ⚠ **Drawn where the RUN starts**, which is the first card
                carrying this group id — the backend keeps a group's members
                contiguous for exactly this reason, and sorts the groups into
                chain order so a header cannot appear above somebody else's
                devices. */}
            {card.group !== null && view.cards[index - 1]?.group !== card.group
              ? (() => {
                  const group = view.groups.find((held) => held.id === card.group);
                  return group === undefined ? null : (
                    <div
                      className="wavelyne-device-groupbar"
                      data-testid={`device-groupbar-${group.id}`}
                      data-on={group.enabled ? 'true' : 'false'}
                    >
                      {/* ⛔ **ONE dot for the whole group.** It writes the
                          group's own switch and never the members', so
                          switching a group off and on again gives back the one
                          device inside it the producer had bypassed. */}
                      <button
                        type="button"
                        className="wavelyne-device-power"
                        data-testid={`group-power-${group.id}`}
                        data-on={group.enabled ? 'true' : 'false'}
                        aria-pressed={group.enabled}
                        aria-label={group.enabled ? t('devices.switchOff') : t('devices.switchOn')}
                        title={group.enabled ? t('devices.switchOff') : t('devices.switchOn')}
                        onClick={() => void setGroupEnabled(track, group.id, !group.enabled)}
                      />
                      <button
                        type="button"
                        className="wavelyne-device-groupfold"
                        data-testid={`group-fold-${group.id}`}
                        aria-expanded={!group.collapsed}
                        aria-label={t('devices.groupCollapse')}
                        title={t('devices.groupCollapse')}
                        onClick={() => void setGroupCollapsed(track, group.id, !group.collapsed)}
                      >
                        {group.collapsed ? '\u203a' : '\u2039'}
                      </button>
                      <span
                        className="wavelyne-device-groupname"
                        data-testid={`group-name-${group.id}`}
                      >
                        {group.name}
                      </span>
                      <button
                        type="button"
                        className="wavelyne-device-groupundo"
                        data-testid={`group-ungroup-${group.id}`}
                        onClick={() => void ungroupDevices(track, group.id)}
                      >
                        {t('devices.ungroup')}
                      </button>
                    </div>
                  );
                })()
              : null}
            {view.cards[index - 1]?.domain !== card.domain ? (
              <h4
                className="wavelyne-device-group"
                data-testid={`device-group-${card.domain}`}
                data-domain={card.domain}
              >
                {t(`devices.groups.${card.domain}`)}
              </h4>
            ) : null}
            {/* ⛔ **A folded group hides its DEVICES and keeps its header** —
                *"collapse them by their groups"*. ⚠ The card is not rendered at
                all rather than hidden with CSS: a rack of forty devices folded
                into four groups should cost four headers, not forty cards. */}
            {view.groups.some((held) => held.id === card.group && held.collapsed) ? null : (
              <>
                {/* ⛔ **The tick that picks a card for a group.** ⚠ A real
                checkbox with a label: it is a state a screen reader has to be
                able to read, and § 9 forbids meaning by appearance alone. */}
                <label className="wavelyne-device-pick" data-testid={`device-pick-${card.id}`}>
                  <input
                    type="checkbox"
                    checked={picking.includes(card.id)}
                    aria-label={t('devices.pickForGroup')}
                    onChange={(event) => {
                      setPicking((held) =>
                        event.target.checked
                          ? [...held, card.id]
                          : held.filter((id) => id !== card.id),
                      );
                    }}
                  />
                </label>
                <DeviceCardView
                  card={card}
                  index={index}
                  reorder={reorder}
                  dragging={dragging === card.id || over === card.id}
                  onBypass={(id, enabled) => void setDeviceEnabled(track, id, enabled)}
                  onRemove={(id) => void removeDevice(track, id)}
                  // ⛔ **`Open` means two different things and the device decides
                  //     which.** One of Wavelyne's own opens its panel in the rack;
                  //     a hosted plugin opens its OWN window, because that window
                  //     is the vendor's and drawing our own controls over it would
                  //     be a second opinion about the plugin's state.
                  onOpenEditor={(id) => {
                    if (card.badge === 'STOCK') {
                      if (panelFor === id) {
                        closeDevicePanel();
                      } else {
                        void openDevicePanel(track, id);
                      }
                    } else {
                      void openDeviceEditor(track, id);
                    }
                  }}
                  onReload={(id) => void reloadDevice(track, id)}
                  onLocate={(id) => void locateDevice(track, id)}
                  // ⚠ **The same call the open panel makes.** A knob on the card and
                  // the same knob on the panel move one value through one door —
                  // `setDeviceParam` — rather than two paths that could clamp or
                  // undo differently.
                  onParam={(id, at, value) => void setDeviceParam(track, id, at, value)}
                />
              </>
            )}
            {/* ⛔ **The panel, under the card it belongs to.** One at a time —
                see `RackStore.panel` for why. */}
            {panel !== undefined && panelFor === card.id ? (
              <DevicePanel
                panel={panel}
                enabled={card.enabled}
                onBypass={(enabled) => void setDeviceEnabled(track, card.id, enabled)}
                onParam={(at, value) => void setDeviceParam(track, card.id, at, value)}
                recipe={{
                  recipe: line,
                  onPreview: (text) => previewDeviceRecipe(track, card.id, text),
                  onApply: (text) => applyDeviceRecipe(track, card.id, text),
                }}
              />
            ) : null}
            <ChainDropTarget
              index={index + 1}
              group={PLUGIN_DRAG_GROUP}
              active={picked !== undefined}
              refusal={
                picked === undefined ? undefined : gapRefusal(view, picked.domain, index + 1)
              }
            />
          </li>
        ))}
      </ol>
    </section>
  );
}
