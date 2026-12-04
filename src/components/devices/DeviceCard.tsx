/**
 * ⛔ **One card per device** — TASK-071A, the owner's question of 2026-08-25:
 * *"are you going to have individual cards for the VST3/CLAP plugins … per the
 * lane, like what Ableton has, so you can actually see what plugins you have
 * added and edit them or delete them?"*
 *
 * ## What is on it, and why each part is there
 *
 * - **The name, and what it IS** — a `STOCK`, `CLAP` or `VST3` badge, so a
 *   producer can tell at a glance which of their devices survive moving the
 *   project to a machine that does not have that plugin.
 * - ⛔ **The dot, which is bypass and is not remove.** It keeps the device
 *   *loaded* and keeps its latency in the compensation graph, because a bypass
 *   that changed the track's delay would move every other track relative to it.
 *   That is the difference users notice. ▶ Owner, 2026-09-05: *"i do not need a
 *   'Bypass' button or label, and i just need the one dot on the top left"* —
 *   so the dot is the whole switch and the word is gone; the sentence that used
 *   to be the button's tooltip is now the dot's.
 * - ⛔ **Remove, as ONE undo step that restores the device with its state.**
 *   Losing an hour of tweaking to a mis-click is not acceptable, and
 *   `Device.state` was in the model from Phase 0 to make it unnecessary.
 * - ⛔ **The reported latency, in samples AND milliseconds.** A producer
 *   tracking vocals needs to see which device is costing them 40 ms, and no
 *   host shows this well.
 * - ⛔ **The crashed and missing states** (FR-042, § 12): the card greys, keeps
 *   its name and its state, and offers *Reload* or *Locate…*. It never
 *   disappears — a device that vanishes takes its automation's meaning with it.
 */

import { useMemo } from 'react';
import { useTranslation } from 'react-i18next';

import type { DeviceCard as DeviceCardData } from '../../bindings/DeviceCard';
import type { SelectHow } from '../../state/plugins';
import { dragMember, startPointerDrag, type PointerDrag } from '../../lib/pointerDrag';

import { Glyph } from '../glyphs/Glyph';
import { LampToggle } from '../hardware/LampToggle';
import { IconButton } from '../kit/IconButton';
import { TrackSourcePicker } from '../mixer/TrackSourcePicker';
import type { TrackSource } from '../mixer/trackSources';
import { CardPicture } from './look/CardParts';
import { Cell } from './look/Cell';
import { familyOf } from './look/families';
import { LOOKS } from './look/layouts';
import { MainRow } from './look/LookFace';
import { PresetMenu } from './look/PresetMenu';
import { useCardPresetMark, usePresetRefusal } from './look/presetMark';
import { cardIsPictured } from './look/pictureRule';
import type { Found } from './m13b/controls';

/**
 * ⛔⛔ **WHETHER OPENING THIS DEVICE SHOWS MORE THAN THE CARD ALREADY DOES.**
 *
 * ▶ **Owner, 2026-09-05:** *"why is there an 'Open' label on the midi effects if
 * you cannot make some of them bigger than they appear as the UI card that is
 * already there, it should only have the 'Open' there if you can expand it to a
 * bigger view, not if there is only the same view with the UI card that you can
 * already see"* — and, on follow-up, *"and on the audio effects too."*
 *
 * ## ⛔ Derived from the device's own declaration, never from a list of ids
 *
 * A hardcoded roster of type_ids on this page would be a second opinion about
 * seventy-five devices, kept in a file that has no way to notice when the
 * seventy-sixth arrives. Everything below is read off `DeviceCard` — the badge,
 * `hasEditor`, and the controls the backend put on the card.
 *
 * ## ⛔⛔ THE ROSTER WAS COUNTED BEFORE THIS RULE WAS WRITTEN
 *
 * The owner's question deserves a measurement rather than an opinion, so
 * `registry.rs` was parsed: every `DeviceSpec`, its `Face`, and the length of
 * its `*_PARAMS`, against `card_knobs`' rule (*non-choice* controls, capped at
 * `CARD_KNOBS` = 4). What came back:
 *
 * - **69 devices are `Status::Built`, and NOT ONE of them has a card that is the
 *   whole view.** The narrowest margin is `Wavelyne Modelled Synth` — 3 controls, 2 on the card
 *   — then `Wavelyne Fill Builder`, `Wavelyne Strummer`, `Wavelyne Randomizer` and `Wavelyne Note Echo` at 5 against 3. `Wavelyne MPE Shaper`
 *   declares twenty and shows three; `Wavelyne Range Avoid` seventeen and three.
 * - So on the sixteen note effects and the forty-two audio effects the owner was
 *   looking at, **opening genuinely does show more**, and taking `Open` off them
 *   would put real controls out of reach. A spurious label is a nuisance; an
 *   unreachable control is a defect, and this file will not trade the second for
 *   the first.
 * - **6 devices are `Status::Declared`** — `Wavelyne Frequency Carve`, `Wavelyne Reverse Reverb`, `Wavelyne Chain Morph`,
 *   `Wavelyne Hardware`, `Wavelyne Track Replay`, `Wavelyne Folder Kit`. Their `params` is `&[]`, and
 *   `panel::device_panel` answers `None` for an empty one *by an explicit
 *   guard*. `Open` on one of those opened **nothing at all**.
 *
 * ⚠ **Why the picture is NOT the deciding signal, though it looks like it.**
 * Only three of the seven visuals draw anything in this build — `eqCurve`,
 * `gainReduction`, `stereoField`. `transferCurve`, `spectrum` and `scope` are
 * *declared and draw nothing* (`StockDevice` has no `transfer_at`, no live FFT
 * tap, no sample tap), so a picture cannot be evidence that opening shows more.
 * And deciding on it *negatively* would be worse: it would take `Open` off the
 * forty-nine devices that declare no drawable visual, `Wavelyne MPE Shaper` and `Wavelyne Range Avoid` among
 * them. The picture is read here for neither purpose.
 *
 * ## ⛔ So the signal is THE CONTROLS THE CARD ITSELF WAS GIVEN
 *
 * `card.knobs` is what `card_knobs` produced from the very spec
 * `device_panel` will be asked for. It is empty in exactly the three cases where
 * there is nothing behind `Open`: no spec for this type_id at all, a spec whose
 * `params` is empty, or a device that is not stock. One non-empty knob proves
 * the spec exists and has controls — which is precisely the condition
 * `device_panel` refuses on.
 *
 * ⚠ **What it does NOT prove is that the panel is BIGGER**, only that it exists.
 * Nothing on this card carries the device's control count, so the last step is
 * not computable here. It is true of all 69 today and it is not enforced.
 * ▶ The field that would make it exact is `DeviceCard::panel_adds`, computed in
 * `plugins::card` where `spec.params.len()` and the visual are both in hand;
 * this round does not own Rust, so it is written down rather than added.
 * ⚠ And one more shape this cannot see: a device whose controls were *all*
 * choices would get an empty `knobs` and lose its `Open` wrongly. There is no
 * such device (the fewest knobs any built one puts on its card is one, `Wavelyne Scale`
 * and `Wavelyne Chord Builder`), and `panel_adds` is what would settle that too.
 */
function opensToMore(card: DeviceCardData): boolean {
  // ⛔ A missing plugin offers *Locate…*; there is nothing on this machine to
  //    open. FR-042 § 12 — and the card still keeps its name and its state.
  if (card.missing) return false;
  // ⛔ **A hosted plugin's bigger view is its OWN window**, not a panel of ours,
  //    which is why `DeviceRack` sends it to `openDeviceEditor` instead.
  //    ⚠ `hasEditor` is already the whole question — `descriptor.has_editor &&
  //    Embedding::can_show_editors()`. ✅ TASK-100 built the missing halves, so
  //    the second is `cfg!(windows)`: true on the owner's machine, false on
  //    macOS and Linux, where a plugin's window cannot be shown at all and the
  //    card says so in words instead (see `devices.noEditor` below).
  if (card.badge !== 'STOCK') return card.hasEditor;
  // ⛔ **The controls the backend put on this card** — see the note above. Empty
  //    means `device_panel` will answer `None`, and a button that opens nothing
  //    is the control-that-can-only-fail this project refuses everywhere.
  return card.knobs.length > 0;
}

interface DeviceCardProps {
  readonly card: DeviceCardData;
  /** Where it sits in the chain, so a reorder knows what moved. */
  readonly index: number;
  readonly onBypass: (id: string, enabled: boolean) => void;
  readonly onRemove: (id: string) => void;
  readonly onOpenEditor: (id: string) => void;
  readonly onReload: (id: string) => void;
  readonly onLocate: (id: string) => void;
  /**
   * ⛔ **Moves one of the device's own controls, from the card.**
   *
   * ▶ Owner instruction, 2026-09-02: *"ensure that they have any 'knobs' that
   * they need for the plugin itself on the cards"*.
   *
   * ⚠ **The same index the panel uses** — `device_set_param` addresses a
   * control by its position in the device's own list, so a knob on the card and
   * the same knob on the open panel move one value, not two.
   */
  readonly onParam: (id: string, at: number, value: number) => void;
  /** ⛔ Pointer-event reorder — see `lib/pointerDrag.ts`. */
  readonly reorder: PointerDrag;
  /** True while this card is the one being dragged. */
  readonly dragging: boolean;
  /**
   * ⛔⛔ **Where this track's side chain comes from, and the tracks it could
   * come from** — TASK-361H. Drawn only on a running hosted plugin that has a
   * side-chain input (`card.sidechain`); absent, the card draws no picker.
   */
  readonly sidechain?: SidechainChoice;
  /**
   * ⛔ **The track the card is on** — TASK-679C: its picture in small and its preset menu ask the
   * engine about this device on this track. ⚠ Optional: a card drawn alone (a test, a story) draws
   * neither, rather than asking about a device nobody can find.
   */
  readonly track?: string;
  /**
   * ⚠ What the device's controls read now, where the rack knows more of them than the card
   * carries (its open panel): the card's picture is asked again when it moves.
   */
  readonly revision?: string;
  /**
   * ⛔ **Whether the card is expanded to its face** (a stock device's panel open under it, a hosted
   * plugin's own window open), so its head's arrow points down and is lit. The owner, 2026-11-17,
   * with Ableton's EQ Eight: up on the small card, down on the expanded one.
   */
  readonly opened?: boolean;
  /** ⛔ Whether the card is selected (Ableton's way: its head pressed, then Ctrl+G groups). */
  readonly selected?: boolean;
  /** A press on the card's head: alone, Ctrl (add or take out), Shift (the run). */
  readonly onSelect?: (id: string, how: SelectHow) => void;
}

/** ⛔ What the card's *Sidechain from* picker reads and writes — TASK-361H. */
export interface SidechainChoice {
  /** The track keying this one now, or `null`. */
  readonly from: string | null;
  /** Every other track it could key from, by id and name (`mixer/trackSources.ts`). */
  readonly sources: readonly TrackSource[];
  /** A pick — a track's id, or `null` for none. */
  readonly onChange: (source: string | null) => void;
  /**
   * ⛔ **The track that keyed this one has been deleted** — TASK-416 (`RackView.keyGone`).
   * The card says so, rather than showing *None* as though nobody had chosen one.
   */
  readonly gone?: boolean;
}

export function DeviceCardView({
  card,
  index,
  onBypass,
  onRemove,
  onOpenEditor,
  onReload,
  onLocate,
  onParam,
  reorder,
  dragging,
  sidechain,
  track,
  revision,
  opened = false,
  selected = false,
  onSelect,
}: DeviceCardProps) {
  const { t } = useTranslation();
  const stock = card.badge === 'STOCK';
  const typeId = stock ? card.typeId : undefined;
  // ⛔ TASK-679C: the family's accent on the card's top edge; its face's layout and picture.
  const family = familyOf(typeId, card.domain);
  const look = typeId === undefined ? undefined : LOOKS[typeId];
  // ⛔ Every stock instrument and audio effect draws its picture, by the one rule
  // (`look/pictureRule.ts`): its note, the picture it declares, or its answer to a hit.
  const pictured = cardIsPictured(typeId, card.domain, card.face.visual);
  /** The card's controls by id, at the index each addresses on the device. */
  const found = useMemo(
    () =>
      new Map<string, Found>(card.knobs.map(({ at, param }) => [param.id, { param, index: at }])),
    [card.knobs],
  );
  // ⚠ A card knob's move answers with whether its preset is edited now (`landParamChanged`).
  const onCardParam = (at: number, value: number) => {
    onParam(card.id, at, value);
  };
  /**
   * The preset this device wears and whether it has moved since — the project's own record
   * (`look/presetMark.ts`) — or a refusal's sentence.
   */
  const mark = useCardPresetMark(card);
  const refused = usePresetRefusal(card.id);
  const knobRevision =
    revision ?? card.knobs.map(({ param }) => `${param.id}=${String(param.value)}`).join(',');

  return (
    // ⚠ **An `<article>`, not an `<li>`.** The rack already wraps each card in
    // an `<li className="wavelyne-chain-slot">` that also holds the card's drop
    // gap — and since Phase 7 its panel — so a card that was itself an `<li>`
    // made an `<li>` inside an `<li>`. That is invalid, React said so on every
    // render, and a screen reader announces the list length wrong because of
    // it. The list item is the SLOT; the card is what is in it.
    <article
      className="wavelyne-device-card"
      data-testid={`device-card-${card.id}`}
      data-index={index}
      data-enabled={card.enabled ? 'true' : 'false'}
      data-missing={card.missing ? 'true' : 'false'}
      data-hosted={card.badge === 'STOCK' ? 'false' : 'true'}
      data-selected={selected ? 'true' : 'false'}
      data-family={family}
      data-look={look === undefined ? 'false' : 'true'}
      /* ⛔⛔ **THE WIDTH THIS DEVICE DECLARED** — TASK-101.
        ▶ Owner, 2026-09-04: *"you cannot have the same type of UI card for
        every Audio Effect/MIDI effect."* An analyser and a note effect are not
        the same size, and this is the half of it a CARD can honour: the picture
        belongs on the panel, where the measurement actually flows.
        ⚠ **Which knobs reach the card is the other half**, and it is decided in
        Rust by `Face::headline` — a Limiter's threshold rather than whatever
        happened to be third in its list. */
      data-width={card.face.width}
      data-dragging={dragging ? 'true' : 'false'}
      {...dragMember(reorder.group, card.id)}
      onPointerDown={(event) => startPointerDrag(event, card.id, reorder)}
    >
      <div className="wavelyne-device-card-head">
        {/* ⛔⛔ **THE ON/OFF DOT** — owner instruction, 2026-09-04: *"a purple
            dot that is filled in when it is on and if you click it, that it
            turns it off and is a hollow purple circle."*

          ⛔⛔ **AND IT IS NOW THE WHOLE SWITCH.** ▶ Owner, 2026-09-05: *"for
          the audio/midi effects...i do not need a 'Bypass' button or label, and
          i just need the one dot on the top left which enables it to turn on
          and off when you click the dot for the bypass"*. There used to be a
          `Bypass` button in the actions row calling this same handler — two
          controls for one act, which is two answers to one question. ▶ Build
          Philosophy § 5.

          ⛔ **A real `<button>` with `aria-pressed`, never a styled `<span>`.**
          The state is filled-against-hollow, which is a shape a screen reader
          cannot see; the pressed state and the label are what say it out loud —
          and now that this is the ONLY affordance for the act, it is the only
          thing standing between a keyboard user and a bypass they cannot reach.
          ⚠ And it is drawn for a hosted plugin too — a VST 3 is switched off the
          same way Wavelyne's own devices are.

          ⚠ **The tooltip is the sentence the removed button carried**, because
          *why bypass is not remove* is the thing a producer actually needs told:
          the device stays loaded and its delay stays compensated, so nothing
          else on the track moves. `aria-label` is what a screen reader reads;
          `title` is the explanation beside it (§ F-34).

          ⛔⛔ **AND THE DOT IS THE LIGHT ITSELF NOW** (the owner, 2026-11-17: *"you
          should just have to click the light to turn on and off the plugin … just
          like Ableton's"*). The hardware set's rendered lamp, lit green when the
          device is on — still the one control, top left, with no legend of its own.
          It was the playbook's square key with an LED window (2026-10-06). */}
        <LampToggle
          on={card.enabled}
          label={card.enabled ? t('devices.switchOff') : t('devices.switchOn')}
          data-testid={`device-power-${card.id}`}
          data-on={card.enabled ? 'true' : 'false'}
          title={t('devices.bypassWhy')}
          onClick={() => onBypass(card.id, !card.enabled)}
        />
        {/* ⛔⛔ **THE ARROW THAT EXPANDS THE CARD, BESIDE ITS LIGHT** (the owner,
            2026-11-17, with Ableton's EQ Eight: *"mine should be like that so that
            you can expand and retract them"*). Up on the small card, down and lit
            once its face is open under it; the same press retracts it. ⚠ Only
            where opening shows more (`opensToMore`), and only on Wavelyne's own:
            a hosted plugin's way into its own window stays the worded Open on its
            foot, the card's width. It was an Open icon on the foot. */}
        {/* ⚠ As small as the light (2026-11-17): a ring the lamp's size, not a key. */}
        {stock && opensToMore(card) ? (
          <button
            type="button"
            className="wavelyne-card-arrow"
            aria-pressed={opened}
            aria-label={opened ? t('devices.collapse') : t('devices.expand')}
            title={opened ? t('devices.collapse') : t('devices.expand')}
            data-testid={`device-open-${card.id}`}
            onClick={() => onOpenEditor(card.id)}
          >
            <span className="wavelyne-card-arrow-ring" aria-hidden="true">
              <Glyph name={opened ? 'retractCard' : 'expandCard'} size={10} />
            </span>
          </button>
        ) : null}
        {/* ⛔ Untranslated: "VST3" and "CLAP" are names of formats, not English
            words. A localised badge would be a different name for one thing in
            eighteen catalogues. ⚠ TASK-679C: a stock card's badge sits on its foot,
            so its head is the switch, the name and the preset menu. */}
        {stock ? null : (
          <span className="wavelyne-device-badge" data-format={card.badge}>
            {card.badge}
          </span>
        )}
        {/* ⛔⛔ **THE HEAD SELECTS THE CARD, ABLETON'S WAY** (the owner, 2026-11-17: *"i need to
            group the same way as Ableton"*): pressed, the card is selected alone; Ctrl adds or
            takes it out, Shift selects the run; Ctrl+G groups what is selected. A real button
            with `aria-pressed`, the fleet's toggle looks (gray, white under the pointer, green
            selected). ⚠ A drag handle too (`data-drag-handle`): a press that moves reorders the
            chain, one that does not selects. It replaces the tick that sat between the cards. */}
        <button
          type="button"
          className="wavelyne-device-titles wavelyne-device-select"
          aria-pressed={selected}
          aria-label={t('devices.select', { name: card.name })}
          data-testid={`device-select-${card.id}`}
          data-drag-handle="true"
          onClick={(event) => {
            onSelect?.(
              card.id,
              event.ctrlKey || event.metaKey ? 'toggle' : event.shiftKey ? 'range' : 'only',
            );
          }}
        >
          <span
            className="wavelyne-device-name"
            title={card.vendor === '' ? card.name : card.vendor}
          >
            {card.name}
          </span>
          {/* ⚠ **The preset under the name** — the one the project says this device wears (a
              factory preset, an instrument's variant, a plugin's own), or a refusal's sentence
              (TASK-679C). */}
          {refused !== undefined || mark !== undefined ? (
            <span
              className="wavelyne-device-preset"
              data-refused={refused === undefined ? 'false' : 'true'}
              data-edited={mark?.edited === true ? 'true' : 'false'}
              data-testid={`device-preset-said-${card.id}`}
            >
              {refused ?? mark?.name}
              {refused === undefined && mark?.edited === true ? ` · ${t('look.edited')}` : ''}
            </span>
          ) : null}
        </button>
        {/* ⚠ **The maker, quietly.** It is what tells two plugins both called
            "Compressor" apart, and a hosted card has little else of its own. */}
        {card.vendor === '' ? null : <span className="wavelyne-device-vendor">{card.vendor}</span>}
        {/* ⛔⛔ TASK-679C: **the preset menu**, a stock device's factory library on its head. */}
        {typeId !== undefined && !card.missing ? (
          <PresetMenu
            typeId={typeId}
            track={track}
            device={card.id}
            deviceName={card.name}
            size="card"
            testId={`device-presets-${card.id}`}
          />
        ) : null}
      </div>

      {/* ⛔ **The face.** Everything below the title bar lives in one element so
          the head can be tinted and bordered as a real header — see
          `.wavelyne-device-card-body`. */}
      <div className="wavelyne-device-card-body">
        {card.missing ? (
          <p className="wavelyne-device-missing" data-testid={`device-missing-${card.id}`}>
            {t('devices.missing', { name: card.name })}
          </p>
        ) : null}

        {card.foundByName ? (
          <p className="wavelyne-device-guess" data-testid={`device-guess-${card.id}`}>
            {t('devices.foundByName')}
          </p>
        ) : null}

        {/* ⛔⛔ **THE SENTENCE OUTLIVES THE BUTTON IT USED TO BE ON.**
          ▶ § F-34: a thing a producer cannot do explains itself. The card used
          to say this by drawing `Open` **disabled** with the sentence as its
          tooltip — and the owner's rule kills the button: *"it should only have
          the 'Open' there if you can expand it to a bigger view"*. ⚠ Deleting
          the button and the explanation together would have been a silent
          removal: a VST 3 with a real interface, sitting on a card that never
          mentions the interface exists. So the button goes and the sentence
          stays, as text, beside the other two things a card says about itself
          (`missing`, `foundByName`).
          ⚠ **Only ever hosted.** `hasEditor` is `false` for every stock device —
          Wavelyne's own open a panel in the rack, not a window — so testing it
          without the badge would print this under all sixty-nine of them.
          ⚠ Where this actually shows: a hosted plugin that declares no editor,
          and every hosted plugin on macOS and Linux, where
          `Embedding::can_show_editors()` is `cfg!(windows)` and therefore
          false.

          ⚠ **Two classes, and the first one is deliberate.**
          `.wavelyne-device-guess` is the *quiet note a card makes about itself* —
          `--color-text-3` at `--text-small` — and it is one of the two the rack
          already hides when it is collapsed. Wearing it means this sentence
          looks right and collapses right the day it ships, rather than
          rendering at body size and staying visible in a collapsed rack.
          `.wavelyne-device-no-editor` is the hook for its own rule. ▶ `devices.css`
          is not this round's file; the rule to add is a copy of
          `.wavelyne-device-guess` plus this class in the collapsed-rack selector,
          after which the first class comes off. */}
        {card.badge !== 'STOCK' && !card.missing && !card.hasEditor ? (
          <p
            className="wavelyne-device-guess wavelyne-device-no-editor"
            data-testid={`device-no-editor-${card.id}`}
          >
            {t('devices.noEditor')}
          </p>
        ) : null}

        {/* ⛔⛔ **THE DEVICE'S OWN KNOBS, ON THE CARD.**

          ▶ Owner instruction, 2026-09-02: *"ensure that they have any 'knobs'
          that they need for the plugin itself on the cards"*.

          ⚠ **A few, not all of them.** A card holding a compressor's twenty
          controls IS the panel, and the panel is one click away — the point of a
          knob here is the tweak a producer makes without stopping to open
          anything. The backend picks which few and says why; see `CARD_KNOBS`.

          ⚠ **Nothing at all for a hosted plugin**, and that is an answer rather
          than a gap: a VST3's parameters and its window are the vendor's, and
          our own knobs drawn over them would be a second opinion about the
          plugin's state — the same reason `Open` sends it to its own window.

          ⛔ **And nothing while the device is missing.** A knob that moves a
          parameter on a plugin that is not on this machine is a control that can
          only fail, which is what this project refuses everywhere. */}
        {/* ⛔⛔ **A HOSTED PLUGIN GETS A FACE, NOT A GAP.**
          ▶ Owner: *"i don't want them to just be text either"*. ⚠ What it does
          NOT get is a drawn spectrum or knobs over the vendor's parameters —
          decoration that looks like data is the same lie as a control that
          cannot move anything. It names the maker and the format, and the way
          into the real interface is the widest thing on the card. */}
        {card.badge !== 'STOCK' && !card.missing ? (
          <div className="wavelyne-device-plate" data-testid={`device-plate-${card.id}`}>
            {card.vendor === '' ? card.badge : card.vendor}
          </div>
        ) : null}

        {/* ⛔⛔ **SIDECHAIN FROM** — TASK-361H. ▶ Freally Takelight hears the
            key for its *Auto Key* from the beat on its side-chain input, and
            nothing could name the beat. ⚠ **Only on a running plugin that HAS
            a side-chain input** — `card.sidechain` is the plugin's own answer,
            as it loaded: a picker on a reverb that cannot hear a key would be a
            control that can only fail. ⚠ The TRACK's key (the mixer's *MIDI
            From* beside it is the same shape): every plugin on the track with a
            side chain hears it. *None* is always offered, so a key can be
            undone — a picker you cannot back out of is a trap.
            ⚠ `card.sidechain` alone decides: Rust fills it for a running
            plugin, and for one of Wavelyne's own only where it has a
            side-chain input (TASK-416: Wavelyne Ducker) — a missing plugin and
            every other stock device never carry it.

            ⛔ TASK-416: **a key whose track was deleted is said, not hidden.**
            The track still names it (an undo of the deletion brings it back);
            nothing keys the device, so it passes the sound untouched, and the
            note says so beside the picker. ⚠ In the card's quiet voice
            (`.wavelyne-device-guess`, which a collapsed rack hides): it looks
            like the other notes a card makes about itself, so it wears no class
            of its own for a rule nobody wrote. */}
        {card.sidechain === true && sidechain?.gone === true ? (
          <p
            className="wavelyne-device-guess"
            data-testid={`device-key-gone-${card.id}`}
            role="status"
          >
            {t('devices.sidechainGone')}
          </p>
        ) : null}
        {card.sidechain === true && sidechain !== undefined ? (
          <SidechainPicker card={card} sidechain={sidechain} />
        ) : null}

        {/* ⛔⛔ TASK-679C: **the picture in small** — the face's own drawing, from the
            same engine answer, on a device that has one. */}
        {pictured && typeId !== undefined && track !== undefined && !card.missing ? (
          <CardPicture
            typeId={typeId}
            domain={card.domain}
            visual={card.face.visual}
            track={track}
            device={card.id}
            found={found}
            revision={knobRevision}
          />
        ) : null}

        {card.knobs.length > 0 && !card.missing ? (
          <div className="wavelyne-device-card-knobs" data-testid={`device-knobs-${card.id}`}>
            {look === undefined ? (
              card.knobs.map(({ at, param }) => (
                // ⛔⛔ **The same knob `DevicePanel` draws** — in travel, with the backend's
                //     readouts (`ParamKnob`) — named, its value in its window (TASK-679C).
                //     ⛔⛔ **`at`, WHICH IS THE DEVICE'S OWN INDEX** — not this knob's position
                //     on the card: on any device whose panel opens with a mode selector every
                //     knob moved the parameter above it. See `CardKnob`.
                <Cell
                  key={param.id}
                  found={{ param, index: at }}
                  onParam={onCardParam}
                  size="card"
                  testId={`device-knob-${card.id}-${param.id}`}
                />
              ))
            ) : (
              // ⛔ A look device's card carries its face's main knobs (the backend's
              //   `CARD_CONTROLS`), a delay's Sync riding with its Time as on the face.
              <MainRow
                look={look}
                found={found}
                onParam={onCardParam}
                size="card"
                readings={null}
                ids={card.knobs.map(({ param }) => param.id)}
                testIdOf={(id) => `device-knob-${card.id}-${id}`}
              />
            )}
          </div>
        ) : null}

        {/* ⛔ **The delay this device costs, and nobody else shows it well.**
          Both numbers, because samples is what the graph compensates and
          milliseconds is what a producer feels. */}
        <div className="wavelyne-device-card-foot">
          {/* ⚠ A stock card's badge is said, not drawn: its family's edge and its preset menu
              already show it is Wavelyne's own, and the foot keeps its room for the latency in
              samples and milliseconds. */}
          {stock ? (
            <span
              className="wavelyne-device-badge wavelyne-visually-hidden"
              data-format={card.badge}
            >
              {card.badge}
            </span>
          ) : null}
          <p className="wavelyne-device-latency" data-testid={`device-latency-${card.id}`}>
            {t('devices.latency', {
              samples: card.latencySamples,
              ms: card.latencyMs.toFixed(1),
            })}
          </p>

          {/* ⛔ **No `Bypass` here any more** — the dot in the head is the whole
            switch; see its note. What is left in this row are the three acts
            that are NOT the switch: open it, start it again, take it off. */}
          {/* ⛔⛔ THE LAYOUT PASS (TASK-437I): the acts are small icons, each
            named and with its tooltip, the sentence that was its \`title\` its
            description. ⚠ A hosted plugin's *Open* stays a worded button the
            width of the card: on a VST 3's card it is the way into the real
            interface, and the owner asked for it to look like one. */}
          <div className="wavelyne-device-card-actions">
            {card.missing ? (
              <IconButton
                glyph="folder"
                size="sm"
                label={t('devices.locate')}
                testId={`device-locate-${card.id}`}
                onClick={() => onLocate(card.id)}
              />
            ) : (
              <>
                {/* ⛔⛔ **ONLY WHERE OPENING SHOWS MORE THAN THIS CARD** — see
                  `opensToMore`. ⚠ **Not drawn disabled**: § F-34 asks a disabled
                  control to explain itself, and the owner's answer is that a
                  device you cannot expand should not carry the label at all —
                  *"it should only have the 'Open' there if you can expand it to
                  a bigger view"*. A greyed button is still a label. */}
                {/* ⚠ A stock device's Open is the arrow on its head now (2026-11-17). */}
                {opensToMore(card) && !stock ? (
                  <button
                    type="button"
                    className="wavelyne-textbutton"
                    data-testid={`device-open-${card.id}`}
                    onClick={() => onOpenEditor(card.id)}
                  >
                    <Glyph name="open" size={16} />
                    {t('devices.open')}
                  </button>
                ) : null}
                <IconButton
                  glyph="refresh"
                  size="sm"
                  label={t('devices.reload')}
                  description={t('devices.reloadWhy')}
                  testId={`device-reload-${card.id}`}
                  onClick={() => onReload(card.id)}
                />
              </>
            )}

            <IconButton
              glyph="trash"
              size="sm"
              data-role="remove"
              label={t('devices.remove')}
              description={t('devices.removeWhy')}
              testId={`device-remove-${card.id}`}
              onClick={() => onRemove(card.id)}
            />
          </div>
        </div>
      </div>
    </article>
  );
}

/**
 * ⛔ **What the picker's deleted-track entry is** — a value no track id can be (an id is a UUID).
 */
const KEY_GONE = '(deleted)';

/**
 * ⛔ **The card's *Sidechain from* picker** — TASK-361H, the track's key; *None* always offered.
 *
 * ⛔⛔ **A key whose track was deleted is an entry of its own, shown chosen** — 425.2 (F2R9).
 * ▶ Rust sends no `keyFrom` for it (`RackView.keyGone`), so the picker showed *None* — and
 * choosing *None*, already shown, fired no change: the track went on naming a track the project
 * no longer has, and only another track could replace it. ⚠ Now *A deleted track* is shown
 * chosen, *None* clears the key (one undoable change, `setKeyFrom`), and the deleted track itself
 * is no choice: picking it sends nothing. ⚠ Drawn with no other track left too, so the key can
 * still be cleared.
 */
function SidechainPicker({
  card,
  sidechain,
}: {
  readonly card: DeviceCardData;
  readonly sidechain: SidechainChoice;
}) {
  const { t } = useTranslation();
  const gone = sidechain.gone === true && sidechain.from === null;
  if (!gone && sidechain.sources.length === 0 && sidechain.from === null) return null;
  return (
    <TrackSourcePicker
      className="wavelyne-device-sidechain"
      title={t('devices.sidechainWhy')}
      label={t('devices.sidechainFrom')}
      ariaLabel={t('devices.sidechainFromFor', { name: card.name })}
      none={t('devices.sidechainNone')}
      value={gone ? KEY_GONE : sidechain.from}
      sources={
        gone
          ? [{ trackId: KEY_GONE, name: t('devices.sidechainDeleted') }, ...sidechain.sources]
          : sidechain.sources
      }
      onChange={(source) => {
        if (source !== KEY_GONE) sidechain.onChange(source);
      }}
      testId={`device-sidechain-${card.id}`}
    />
  );
}
