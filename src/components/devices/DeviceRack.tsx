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

import { useCallback, useEffect, useRef, useState } from 'react';
import { useTranslation } from 'react-i18next';

import type { DevicePanelView } from '../../bindings/DevicePanelView';
import { PLUGIN_DRAG_GROUP, type PointerDrag } from '../../lib/pointerDrag';
import {
  addToGroup,
  applyDeviceRecipe,
  closeDevicePanel,
  deviceRecipe,
  drawDeviceEnvelope,
  gapRefusal,
  locateDevice,
  moveDevice,
  closeDeviceEditor,
  openDeviceEditor,
  openDevicePanel,
  previewDeviceRecipe,
  recallChainPreset,
  refreshRack,
  reloadDevice,
  removeDevice,
  renameGroup,
  saveChainPreset,
  setDeviceEnabled,
  groupDevices,
  setDeviceParam,
  setKeyFrom,
  setGroupCollapsed,
  setGroupEnabled,
  setRackCollapsed,
  ungroupDevices,
  useRack,
} from '../../state/plugins';
import { MAX_TRACK_NAME_LEN } from '../../state/mixer';
import { useMixer } from '../../state/seam';
import { applyDeviceSuggestion, suggestDevice } from '../../state/suggest';

import { ChainDropTarget } from './ChainDropTarget';
import { ChainPresetMenu } from './ChainPresetMenu';
import { DeviceCardView } from './DeviceCard';
import { DevicePanel } from './DevicePanel';
import { DrumMachineFace } from './drums/DrumMachineFace';
import { SampleSlots } from './SampleSlots';
import { DispersionFace } from './DispersionFace';
import { BusCompressorFace, CompressorFace } from './m12faces/CompressorFaces';
import { EqFace } from './m12faces/EqFace';
import { LimiterFace } from './m12faces/LimiterFace';
import { ResonanceFace } from './m12faces/ResonanceFace';
import { LoFiFace, PitchDelayFace, StutterFace } from './m13c';
import { SubFace, WidthFace } from './LowEndFaces';
import { ChordTriggerFace } from './chordtrigger/ChordTriggerFace';
import { GlideFace } from './GlideFace';
import { GrooveFace } from './GrooveFace';
import { FLAGSHIP_FACES } from './flagship';
import { GrainLayersFace } from './grainlayers/GrainLayersFace';
import { M13B_FACES } from './m13b';
import { EchoReverbFace } from './echoreverb';
import { LookPanelFace } from './look/LookPanelFace';
import { LOOK_FACES } from './look/registry';
import { OwnFrame } from './look/OwnFrame';
import { inTheFrame, wearsTheLook } from './look/wears';
import { revisionOf } from './m13b/controls';
import { SirenFace } from './SirenFace';
import { ShaperFace } from './shaper/ShaperFace';
import { StormFace } from './StormFace';
import { DeEsserFace } from './DeEsserFace';
import { GateFace, SmartGateFace } from './GateFaces';
import { MultibandFace } from './MultibandFace';
import { TransientShaperFace } from './TransientShaperFace';
import { WavetableFace } from './wavetable/WavetableFace';
import { SAMPLERS } from './samplers';
import { StripSuggestion } from './StripSuggestion';
import { LampToggle } from '../hardware/LampToggle';
import { IconButton, IconToggle } from '../kit/IconButton';
import { VRule } from '../kit/Panel';
import { useOtherTracks } from '../mixer/trackSources';

export function DeviceRack() {
  const { t } = useTranslation();
  // ⛔ **The rack follows the mixer's selection.** One selection in the
  // product: two would be two answers to "which track am I working on", which
  // is the owner's own reason the mixer and the arrangement share theirs.
  const track = useMixer((state) => state.selected);
  const view = useRack((state) => state.view);
  /**
   * ⛔⛔ **THE TRACK THE CARDS ON SCREEN ARE ON** — M3's closeout probe
   * (2026-10-31): `device_samples` refused twice, *"that device is not on
   * this track"*.
   *
   * ▶ The selection above moves the moment a producer picks another track; the
   * cards stay the last track's until `device_rack` answers. Every card was
   * bound to the SELECTION, so for that render the open drum machine's face
   * (and a sampler's slots) read the new track with the old device — one
   * refusal per selection change — and a press in that window would have been
   * refused the same way. ⚠ So everything that names a card, a group or the
   * open panel names the rack's own track (`RackView.track`, Rust's answer
   * with the cards); only the read that FETCHES a rack follows the selection.
   */
  const rackTrack = view.track ?? track;
  const collapsed = useRack((state) => state.collapsed);
  const refusal = useRack((state) => state.refusal);
  const picked = useRack((state) => state.picked);
  const panel = useRack((state) => state.panel);
  const panelFor = useRack((state) => state.panelFor);
  // ⛔ **The device's own line, fetched by the recipe only while it is OPEN** —
  // TASK-084.
  //
  // ⚠ **Not derived in this file from the panel's values.** The format, the
  // version and the encoding all live in `wavelyne_dsp::preset`, and a second
  // writer here would produce lines the reader there stopped accepting the
  // first time either changed.
  //
  // ⛔ **`panel` is what makes it a new function.** Every `setDeviceParam`
  // reply replaces the panel, and a new `load` is how an open recipe learns its
  // line moved. ▶ This used to be an effect here that asked `device_recipe` on
  // every one of those replies — once per knob move, for a line that is only on
  // screen while the recipe is expanded, which it is not until somebody asks.
  const loadRecipe = useCallback(
    (): Promise<string | undefined> =>
      // ⚠ No panel, or no track selected, is an ordinary state rather than an
      // error — there is nothing to make a line out of.
      panel === undefined || panelFor === undefined || rackTrack === null
        ? Promise.resolve(undefined)
        : deviceRecipe(rackTrack, panelFor),
    [rackTrack, panelFor, panel],
  );
  const openEditors = useRack((store) => store.openEditors);
  // ⛔ TASK-361H — the tracks a side chain can come from: every other track.
  // ⛔⛔ Their ids and names, never the strips (M2's `/simplify`): the strips
  // change on every fader frame, and the rack re-drew every card and knob with
  // them. See `mixer/trackSources.ts`.
  const keySources = useOtherTracks(rackTrack);
  const [dragging, setDragging] = useState<string | null>(null);
  // ⚠ Which group's header is being renamed, or `null`. One at a time: two
  // open fields would be two places a producer could be typing a name.
  const [renamingGroup, setRenamingGroup] = useState<number | null>(null);
  const [over, setOver] = useState<string | null>(null);

  useEffect(() => {
    void refreshRack(track);
    // ⚠ A panel belongs to a device on a track, so changing track closes it.
    // Leaving it open would draw one track's device over another's rack.
    closeDevicePanel();
  }, [track]);

  /**
   * ⛔ **An opened panel is brought into view** — TASK-679C, the owner's note on the look's
   * samples (*"the face is about 1,450 px wide, so the Editor rack scrolls"*). A panel opens
   * beside its card, after every card before it, in a row that scrolls: opened, it was wherever
   * the row stood, a face half off the edge. ⚠ To the nearest edge, so a panel already whole on
   * screen does not move; once per panel opened, never as its knobs turn.
   */
  const list = useRef<HTMLOListElement>(null);
  const opened = panel === undefined ? undefined : panelFor;
  useEffect(() => {
    if (opened === undefined) return;
    const shown = list.current?.querySelector('.wavelyne-device');
    // ⚠ A test's document has no layout and may have no `scrollIntoView` at all.
    if (shown instanceof HTMLElement && typeof shown.scrollIntoView === 'function') {
      shown.scrollIntoView({ block: 'nearest', inline: 'nearest' });
    }
  }, [opened]);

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

  /** ⚠ `rackTrack`, narrowed: past the `track === null` return there is one. */
  const on = rackTrack ?? track;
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
    void moveDevice(on, from, fromAt < toAt ? toAt + 1 : toAt);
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
            onSave={(name) => saveChainPreset(on, name)}
            onRecall={() => recallChainPreset(on)}
          />
        )}
        {/* ⛔⛔ **MAKE A GROUP OF WHAT IS TICKED** — TASK-102.
            ⚠ **Only once two are ticked**, because a group of one is not a
            group — `wavelyne_project::groups` refuses it, and a button that can
            only fail is one this project does not draw. */}
        {/* ⛔⛔ THE LAYOUT PASS (TASK-437I): Group and Collapse are small icons
            at the header's end, after a rule — Collapse an icon toggle, lit
            while the rack is folded. */}
        {picking.length > 1 || view.cards.length > 0 ? <VRule /> : null}
        {picking.length > 1 ? (
          <IconButton
            glyph="group"
            label={t('devices.group')}
            testId="rack-group"
            onClick={() => {
              void groupDevices(on, picking, t('devices.newGroup'));
              setPicking([]);
            }}
          />
        ) : null}
        {view.cards.length > 0 ? (
          <IconToggle
            glyph={collapsed ? 'expand' : 'collapse'}
            label={collapsed ? t('devices.expand') : t('devices.collapse')}
            on={collapsed}
            testId="rack-collapse"
            onChange={(next) => setRackCollapsed(next)}
          />
        ) : null}
      </header>

      {refusal !== undefined && refusal !== '' ? (
        <p className="wavelyne-device-refusal" role="status" data-testid="rack-refusal">
          {refusal}
        </p>
      ) : null}

      {/* ⛔⛔ TASK-420: **the strip's knobs, suggested** — the selected
          track's Low, High and compressor, by the cards' own rules. */}
      <StripSuggestion key={on} track={on} />

      {view.cards.length === 0 ? (
        <p className="wavelyne-region-empty" data-testid="rack-empty">
          {t('devices.empty')}
        </p>
      ) : null}

      {/* ⛔ **A gap before every card and one after the last**, so a plugin
          dragged out of the Plugins tab can land anywhere § 2.4a allows — and
          the ones it does not allow say why, before the drop rather than after
          it (§ F-34). */}
      <ol className="wavelyne-device-list" ref={list}>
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
                          device inside it the producer had bypassed. ⚠ The
                          light, as on each card (2026-11-17: the set's lamp,
                          clicked, Ableton's way). */}
                      <LampToggle
                        on={group.enabled}
                        label={group.enabled ? t('devices.switchOff') : t('devices.switchOn')}
                        data-testid={`group-power-${group.id}`}
                        data-on={group.enabled ? 'true' : 'false'}
                        title={group.enabled ? t('devices.switchOff') : t('devices.switchOn')}
                        onClick={() => void setGroupEnabled(on, group.id, !group.enabled)}
                      />
                      <IconButton
                        glyph={group.collapsed ? 'expand' : 'collapse'}
                        size="sm"
                        label={t('devices.groupCollapse')}
                        testId={`group-fold-${group.id}`}
                        aria-expanded={!group.collapsed}
                        onClick={() => void setGroupCollapsed(on, group.id, !group.collapsed)}
                      />
                      {/* ⛔⛔ **A GROUP COULD NEVER BE RENAMED, AND IT WAS
                          CREATED WITH A LITERAL TRANSLATION KEY'S VALUE.**

                          ▶ Wiring review, 2026-09-17. `renameGroup` exists in
                          `state/plugins.ts`, reaches `device_group_rename`,
                          which is registered and handled — and **nothing called
                          it**. `DeviceRack` imported `groupDevices`,
                          `ungroupDevices`, `setGroupEnabled` and
                          `setGroupCollapsed`, and not this one. So every group
                          a producer made was called *New group* for ever, and a
                          rack with three of them had three identical headers.

                          ⚠ **Double-click to a field, commit on blur or
                          Enter, Escape puts it back** — the same idiom
                          `TrackHeader` uses for a track name, because a producer
                          who learns it once should not have to learn it twice.
                          ⚠ `stopPropagation` on the keys, or the shortcut
                          dispatcher takes `B` and `Space` out of the name. */}
                      {renamingGroup === group.id ? (
                        <input
                          className="wavelyne-device-groupname-field"
                          autoFocus
                          defaultValue={group.name}
                          maxLength={MAX_TRACK_NAME_LEN}
                          aria-label={t('devices.renameGroup')}
                          data-testid={`group-rename-${group.id}`}
                          onBlur={(event) => {
                            setRenamingGroup(null);
                            const wanted = event.target.value.trim();
                            if (wanted !== '' && wanted !== group.name) {
                              void renameGroup(on, group.id, wanted);
                            }
                          }}
                          onKeyDown={(event) => {
                            event.stopPropagation();
                            if (event.key === 'Enter') event.currentTarget.blur();
                            if (event.key === 'Escape') {
                              event.currentTarget.value = group.name;
                              event.currentTarget.blur();
                            }
                          }}
                        />
                      ) : (
                        <span
                          className="wavelyne-device-groupname"
                          data-testid={`group-name-${group.id}`}
                          title={t('devices.renameGroup')}
                          onDoubleClick={() => {
                            setRenamingGroup(group.id);
                          }}
                        >
                          {group.name}
                        </span>
                      )}
                      {/* ⛔⛔ **ADD WHAT IS TICKED TO THIS GROUP** — TASK-102.
                          ▶ A group could be made and never grown: `addToGroup`
                          and `device_group_add` behind it had no caller, so the
                          only way to put one more device in was to ungroup and
                          group again, losing the name and the switch. ⚠ Offered
                          only while a device OUTSIDE this group is ticked —
                          a button that can only do nothing is not drawn. */}
                      {picking.some(
                        (id) => view.cards.find((held) => held.id === id)?.group !== group.id,
                      ) ? (
                        <IconButton
                          glyph="add"
                          size="sm"
                          label={t('devices.addToGroup')}
                          description={t('devices.addToGroupHint')}
                          testId={`group-add-${group.id}`}
                          onClick={() => {
                            const joining = picking.filter(
                              (id) => view.cards.find((held) => held.id === id)?.group !== group.id,
                            );
                            setPicking([]);
                            void (async () => {
                              for (const device of joining) {
                                await addToGroup(on, device, group.id);
                              }
                            })();
                          }}
                        />
                      ) : null}
                      <IconButton
                        glyph="ungroup"
                        size="sm"
                        label={t('devices.ungroup')}
                        testId={`group-ungroup-${group.id}`}
                        onClick={() => void ungroupDevices(on, group.id)}
                      />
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
                  onBypass={(id, enabled) => void setDeviceEnabled(on, id, enabled)}
                  onRemove={(id) => void removeDevice(on, id)}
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
                        void openDevicePanel(on, id);
                      }
                    } else if (openEditors.includes(id)) {
                      // ⛔⛔ **AND IT CLOSES AGAIN**, which it could not.
                      // ▶ `device_close_editor` was registered and called by
                      // nothing, so a vendor's window could be opened from here
                      // and only ever closed from the vendor's own chrome — and
                      // closing the rack does not take it with it, because the
                      // window belongs to the sandbox process. See
                      // `RackStore.openEditors` for what the flag can and cannot
                      // know.
                      void closeDeviceEditor(id);
                    } else {
                      void openDeviceEditor(on, id);
                    }
                  }}
                  onReload={(id) => void reloadDevice(on, id)}
                  onLocate={(id) => void locateDevice(on, id)}
                  // ⚠ **The same call the open panel makes.** A knob on the card and
                  // the same knob on the panel move one value through one door —
                  // `setDeviceParam` — rather than two paths that could clamp or
                  // undo differently.
                  onParam={(id, at, value) => void setDeviceParam(on, id, at, value)}
                  // ⛔ TASK-361H — the track's key, on every card that can hear
                  // one; the card decides whether to draw it.
                  // ⛔ TASK-679C: the card's picture in small and its preset menu are this
                  // track's device's; its picture is asked again as the open panel moves.
                  track={on}
                  // ⛔ Expanded: its face open under it, or a hosted plugin's own window
                  // open — its head's arrow points down (2026-11-17).
                  opened={
                    card.badge === 'STOCK'
                      ? panel !== undefined && panelFor === card.id
                      : openEditors.includes(card.id)
                  }
                  {...(panel !== undefined && panelFor === card.id
                    ? { revision: revisionOf(panel.params) }
                    : {})}
                  sidechain={{
                    from: view.keyFrom ?? null,
                    sources: keySources,
                    onChange: (source) => void setKeyFrom(on, source),
                    // ⛔ TASK-416 — the key's track was deleted; the card says so.
                    gone: view.keyGone === true,
                  }}
                />
              </>
            )}
            {/* ⛔ **The panel, under the card it belongs to.** One at a time —
                see `RackStore.panel` for why. */}
            {panel !== undefined && panelFor === card.id ? (
              <>
                <DevicePanel
                  panel={panel}
                  enabled={card.enabled}
                  onBypass={(enabled) => void setDeviceEnabled(on, card.id, enabled)}
                  onParam={(at, value) => void setDeviceParam(on, card.id, at, value)}
                  recipe={{
                    load: loadRecipe,
                    onPreview: (text) => previewDeviceRecipe(on, card.id, text),
                    onApply: (text) => applyDeviceRecipe(on, card.id, text),
                  }}
                  // ⛔ TASK-378, stage 2 — an instrument's envelope drawn by hand:
                  // the block and its `Shape` control, one undo step.
                  onDraw={(envelope, side, shape) =>
                    drawDeviceEnvelope(on, card.id, envelope, side, shape)
                  }
                  // ⛔⛔ TASK-420 — a suggestion on every effect card of ours:
                  // measured from what arrives at it, applied as one undo step.
                  suggest={
                    card.domain === 'audio' && card.badge === 'STOCK' && !card.missing
                      ? {
                          measure: () => suggestDevice(on, card.id),
                          apply: (suggestion) => applyDeviceSuggestion(on, card.id, suggestion),
                        }
                      : undefined
                  }
                  // ⛔⛔ TASK-679C, TASK-992: the look face IS the panel's body, for every
                  // stock device that draws no face of its own (`ownControls.ts`): no device
                  // draws the plain grid. ⚠ One with no controls has nothing to lay out.
                  {...(wearsTheLook(panel.typeId) && panel.params.length > 0
                    ? {
                        own: (
                          <LookPanelFace
                            typeId={panel.typeId}
                            headline={panel.face.headline}
                            domain={card.domain}
                            visual={panel.face.visual}
                            track={on}
                            device={card.id}
                            name={panel.name}
                            params={panel.params}
                            onParam={(at, value) => void setDeviceParam(on, card.id, at, value)}
                          />
                        ),
                      }
                    : inTheFrame(panel.typeId)
                      ? {
                          // ⛔⛔ TASK-679C: an older face of its own is the panel's body too,
                          // in the look's frame: under the look's display, on its chassis.
                          own: (
                            <OwnFrame
                              typeId={panel.typeId}
                              domain={card.domain}
                              visual={panel.face.visual}
                              track={on}
                              device={card.id}
                              params={panel.params}
                            >
                              <DeviceFace track={on} device={card.id} panel={panel} />
                            </OwnFrame>
                          ),
                        }
                      : {})}
                />
                {/* ⚠ What of a look device is not a knob (a sampler's files, a drum machine's
                    pads) is drawn under its panel; an older face is in its panel's frame. */}
                {LOOK_FACES[panel.typeId] === undefined && !inTheFrame(panel.typeId) && (
                  <DeviceFace track={on} device={card.id} panel={panel} />
                )}
              </>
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

/**
 * ⛔ **A device's own face, under its panel** — what of a device is not a knob, drawn by the
 * device that has it; nothing for one that has none. ⚠ Each face turns a control through the
 * same door the panel's knobs do (`setDeviceParam`).
 */
function DeviceFace({
  track,
  device,
  panel,
}: {
  readonly track: string;
  readonly device: string;
  readonly panel: DevicePanelView;
}) {
  const onParam = (at: number, value: number) => void setDeviceParam(track, device, at, value);
  /** A control's value by its id, or `fallback` for one the panel does not hold. */
  const valueOf = (id: string, fallback: number) =>
    panel.params.find((param) => param.id === id)?.value ?? fallback;
  // ⛔ TASK-380D — a sampler's files: *Add samples…* and each slot's file.
  if (SAMPLERS.has(panel.typeId)) return <SampleSlots track={track} device={device} />;
  switch (panel.typeId) {
    // ⛔ TASK-380 — the drum machine's pads, kit and one-shots (`drum_machine`'s controls are the
    // panel's knobs).
    case 'drum_machine':
      return (
        <DrumMachineFace
          track={track}
          device={device}
          root={Math.round(panel.params[0]?.value ?? 36)}
        />
      );
    // ⛔ TASK-447 — Wavelyne Groove's library, a feel of your own, the print.
    case 'groove':
    case 'groove_kit':
      return (
        <GrooveFace
          track={track}
          device={device}
          kit={panel.typeId === 'groove_kit'}
          lookahead={Math.round(panel.params[5]?.value ?? 3)}
        />
      );
    // ⛔ TASK-448 — Wavelyne Chord Trigger's pads, keys, scan and the user's chords.
    case 'chord_trigger':
      return (
        <ChordTriggerFace track={track} device={device} params={panel.params} onParam={onParam} />
      );
    // ⛔ TASK-449 — Wavelyne Glide's Slide / Hold / Skip lane.
    case 'glide':
      return <GlideFace track={track} device={device} params={panel.params} onParam={onParam} />;
    // ⛔ TASK-465–466 — Wavelyne Grain Layers' cross-section, its layers' files, its presets and
    // every one of its controls (the panel's grid stands aside).
    case 'grain_layers':
      return (
        <GrainLayersFace track={track} device={device} params={panel.params} onParam={onParam} />
      );
    // ⛔ TASK-674 — Wavelyne Wavetable: every one of its controls, its tables drawn our way, its
    // modulation dragged onto any knob, its racks as cards, its wavetable editor (the panel's grid
    // stands aside).
    case 'wavetable':
      return (
        <WavetableFace track={track} device={device} params={panel.params} onParam={onParam} />
      );
    // ⛔ TASK-654 — Wavelyne Echo Reverb: every control drawn by the face (the panel's grid stands
    // aside), its readings and its network live, and a hold-to-freeze that writes nothing.
    case 'echo_reverb':
      return (
        <EchoReverbFace track={track} device={device} params={panel.params} onParam={onParam} />
      );
    // ⛔ TASK-461, TASK-463 — Wavelyne Siren's sounds, alarm pattern, sequence and matrix.
    case 'siren':
      return (
        <SirenFace
          track={track}
          device={device}
          steps={Math.round(valueOf('steps', 16))}
          pattern={valueOf('pattern', 0) >= 1}
        />
      );
    // ⛔ TASK-654 — Wavelyne Pitch Delay, Lo-Fi and Stutter (`m13c/`): every control drawn by the
    // face (the panel's grid stands aside), their readings live, Stutter's bank and its editor.
    case 'pitch_delay':
      return (
        <PitchDelayFace track={track} device={device} params={panel.params} onParam={onParam} />
      );
    case 'lo_fi':
      return <LoFiFace track={track} device={device} params={panel.params} onParam={onParam} />;
    case 'stutter':
      return <StutterFace track={track} device={device} params={panel.params} onParam={onParam} />;
    // ⛔ TASK-462 — Wavelyne Dispersion Delay's curve, asked again as any control moves.
    case 'dispersion_delay':
      return (
        <DispersionFace
          track={track}
          device={device}
          stages={Math.round(valueOf('stages', 64))}
          revision={panel.params.map((param) => param.value).join(',')}
        />
      );
    // ⛔ TASK-607, TASK-610–611 — the low-end pair: Sub's analyser and readings, Width's bands
    // and link, both libraries.
    case 'sub':
    case 'width': {
      const Face = panel.typeId === 'sub' ? SubFace : WidthFace;
      return <Face track={track} device={device} params={panel.params} />;
    }
    // ⛔ TASK-635 — the flagship faces: each draws its picture and every control (the panel's
    // grid and picture stand aside, `OWN_CONTROLS`, `OWN_PICTURE`).
    case 'eq':
      return (
        <EqFace
          track={track}
          device={device}
          params={panel.params}
          onParam={onParam}
          curve={panel.curve}
        />
      );
    case 'resonance':
      return (
        <ResonanceFace track={track} device={device} params={panel.params} onParam={onParam} />
      );
    case 'compressor':
      return (
        <CompressorFace track={track} device={device} params={panel.params} onParam={onParam} />
      );
    case 'bus_compressor':
      return (
        <BusCompressorFace track={track} device={device} params={panel.params} onParam={onParam} />
      );
    case 'limiter':
      return <LimiterFace track={track} device={device} params={panel.params} onParam={onParam} />;
    // ⛔ TASK-467–469 — Wavelyne Storm's map, presets and three layers (its Split is control 20).
    case 'storm':
      return (
        <StormFace
          track={track}
          device={device}
          split={Math.round(panel.params[20]?.value ?? 48)}
        />
      );
    // ⛔ TASK-635 — Phase M12's band and gate devices, each its device now and every control
    // (the panel's grid stands aside: `OWN_CONTROLS`).
    case 'multiband':
      return <MultibandFace device={device} params={panel.params} onParam={onParam} />;
    case 'de_esser':
      return <DeEsserFace device={device} params={panel.params} onParam={onParam} />;
    case 'gate':
      return <GateFace device={device} params={panel.params} onParam={onParam} />;
    case 'smart_gate':
      return <SmartGateFace device={device} params={panel.params} onParam={onParam} />;
    case 'transient_shaper':
      return <TransientShaperFace device={device} params={panel.params} onParam={onParam} />;
    // ⛔ TASK-654 — Wavelyne Voice Changer, Reverb, Plate and Room: every control drawn by the
    // face (the panel's grid stands aside), their readings and curves live.
    case 'voice_changer':
    case 'reverb':
    case 'plate':
    case 'room': {
      const Face = M13B_FACES[panel.typeId];
      return Face === undefined ? null : (
        <Face track={track} device={device} params={panel.params} onParam={onParam} />
      );
    }
    // ⛔ TASK-654 — Wavelyne Shaper's stack, curve editor, bank and every one of its controls (the
    // panel's grid stands aside).
    case 'shaper':
      return <ShaperFace track={track} device={device} params={panel.params} onParam={onParam} />;
    default: {
      // ⛔ TASK-654 — Phase M13's six (Tape, Clipper, Chorus, Phaser, Flanger, Filter): every
      // control drawn by the face (the panel's grid stands aside), its readings live.
      const Flagship = FLAGSHIP_FACES[panel.typeId];
      return Flagship === undefined ? null : (
        <Flagship track={track} device={device} params={panel.params} onParam={onParam} />
      );
    }
  }
}
