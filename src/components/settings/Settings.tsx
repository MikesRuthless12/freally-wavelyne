/**
 * The Settings modal — FR-004 and `prd.md` § 8.8.
 *
 * ⛔ **Same layout, spacing, typography and keyboard behaviour as Freally MIDI
 * Master's**: a list of sections down the side, one panel beside it.
 *
 * ⛔⛔ **RESTORE DEFAULTS, OK, CANCEL, APPLY** — the owner, 2026-11-17: *"there should be an
 * "OK", "Apply" and "Cancel" button for the settings just like Sourcerer, so it doesn't apply
 * any settings unless you actually mean to change them"*; *"all my apps should have the
 * "Restore Defaults" and "OK", "Apply" and "Cancel" buttons"*. ⚠ It said here that nothing had an
 * Apply because a dialog with one can be wrong about what is in effect; the owner's word
 * replaces that. Every panel stages its changes (`state/settingsDraft.ts`) and shows them; Apply
 * writes them and stays open (lit only while something is staged), OK writes and closes, Cancel
 * throws them away. ⛔ Every other way out (the close button, `Esc`, a press on the ground) is
 * Cancel, and puts back every look shown while choosing. A panel with a staged change wears a dot.
 *
 * ⛔ **It opens and closes with the cut** (§ F-22).
 *
 * ⚠ **Focus is trapped and returned.** A modal a keyboard user can tab out of
 * is a modal they cannot get back into, and one that drops focus on close
 * leaves them at the top of the document with no idea where they were.
 */

import { useCallback, useState } from 'react';
import { useTranslation } from 'react-i18next';

import { formatChord } from '../../lib/shortcuts';
import { useSettingsOpen } from '../../state/layout';
import {
  applySettings,
  cancelSettings,
  restoreDefaults,
  useSettingsDraft,
} from '../../state/settingsDraft';

import type { SettingsSectionId } from '../../state/layout';
import { useModalKeys, useModalSound } from '../motion/useModal';
import { useCut } from '../motion/useCut';
import { IconButton } from '../kit/IconButton';
import { Tabs } from '../kit/Tabs';

import { AboutSection } from './AboutSection';
import { AudioSection } from './AudioSection';
import { AccessibilitySection } from './AccessibilitySection';
import { AppearanceSection } from './AppearanceSection';
import { CreditsSection } from './CreditsSection';
import { GeneralSection } from './GeneralSection';
import { LanguageSection } from './LanguageSection';
import { CollaborationSection } from './CollaborationSection';
import { MidiSection } from './MidiSection';
import { PluginsSection } from './PluginsSection';
import { ExportSection } from './ExportSection';
import { RecordingSection } from './RecordingSection';
import { ShortcutsSection } from './ShortcutsSection';
import { UpdatesSection } from './UpdatesSection';

/**
 * The sections, in `prd.md` § 8.8's order.
 *
 * ⛔ **Every one of them has a panel now.** MIDI was the last with no subsystem
 * behind it, and said so through a `PendingSection` rather than drawing a port
 * picker for a device Wavelyne could not open. TASK-034 gave it one, so the
 * pending path went with it — a component with nothing to render is the
 * mechanism-with-no-caller this project keeps finding.
 */
interface SectionEntry {
  // ⛔ The store's union, not `string`. A page added here without a name in
  // `SettingsSectionId` is a compile error rather than a menu item that opens
  // the wrong screen.
  readonly id: SettingsSectionId;
  readonly labelKey: string;
  /**
   * What to draw for it.
   *
   * ⛔ **Required.** Carrying it in the table rather than in a ladder of
   * `section === 'x' &&` beside the table means a section cannot be listed in
   * the tab strip and forgotten in the panel — which drew a blank body under a
   * selected tab, with nothing to fail.
   */
  readonly Panel: () => React.JSX.Element;
}

const SECTIONS = [
  // ⚠ General is first because it is where a crash notice appears, and a
  // notice nobody sees is a notice that does not exist. F-28 names this section
  // explicitly.
  { id: 'general', labelKey: 'settings.general', Panel: GeneralSection },
  // ⛔ **The thirteenth section — TASK-097B.** ⚠ It was a tab with no panel,
  // which drew an empty body, and `device::enumerate` had no caller anywhere.
  { id: 'audio', labelKey: 'settings.audio', Panel: AudioSection },
  // ⛔⛔ **The hardware MIDI input — TASK-034.** ⚠ It said "nothing to set
  // here yet" because nothing in the product opened a port.
  { id: 'midi', labelKey: 'settings.midi', Panel: MidiSection },
  // ⛔ Where a scan looks — TASK-070A. The devices themselves live in the
  // File Explorer's Plugins tab; this section is only the folders.
  { id: 'plugins', labelKey: 'settings.plugins', Panel: PluginsSection },
  { id: 'recording', labelKey: 'settings.recording', Panel: RecordingSection },
  // ⛔ **The twelfth section — TASK-097A.** ⚠ Beside Recording rather than
  // beside Audio: both are about files leaving this machine, and a producer
  // looking for "where do my bounces go" looks near "where do my takes go".
  { id: 'export', labelKey: 'settings.export', Panel: ExportSection },
  { id: 'appearance', labelKey: 'settings.appearance', Panel: AppearanceSection },
  // ⛔⛔ **Accessibility — TASK-1343** (the owner, 2026-12-04: *"REALLY GOOD" accessibility …
  // for the blind, color blind, etc.*). Beside Appearance: both are about how the interface is
  // drawn, and someone looking for a larger text looks there first.
  { id: 'accessibility', labelKey: 'settings.accessibility', Panel: AccessibilitySection },
  { id: 'language', labelKey: 'settings.language', Panel: LanguageSection },
  // ⛔ **The room's network settings — TASK-103.** ⚠ It was a tab with no panel,
  // and § F-07 requires this exact screen: the STUN list is substitutable here
  // and *which server was contacted* is shown here. A product that advertises
  // offline cannot make a silent network request.
  { id: 'collaboration', labelKey: 'settings.collaboration', Panel: CollaborationSection },
  { id: 'shortcuts', labelKey: 'settings.shortcuts', Panel: ShortcutsSection },
  // ⛔⛔ **The auto-updater — TASK-128, § F-32.** ⚠ Beside Credits and About
  // rather than beside Collaboration, because all three answer *"what is this
  // build and what does it do on the network?"* — and a producer checking the
  // no-telemetry claim reads them together.
  { id: 'updates', labelKey: 'settings.updates', Panel: UpdatesSection },
  { id: 'credits', labelKey: 'settings.credits', Panel: CreditsSection },
  { id: 'about', labelKey: 'settings.about', Panel: AboutSection },
] as const satisfies readonly SectionEntry[];

export function Settings() {
  // ⚠ Read here rather than taken as props: the button that opens this lives
  // in the titlebar and there is no component above both.
  const open = useSettingsOpen((state) => state.open);
  const setOpen = useSettingsOpen((state) => state.setOpen);
  // ⛔ Every way out that is not OK is Cancel: nothing staged is written, every preview put back.
  const onClose = useCallback(() => {
    cancelSettings();
    setOpen(false);
  }, [setOpen]);
  const { t } = useTranslation();
  const staged = useSettingsDraft((state) => state.staged);
  const restorers = useSettingsDraft((state) => state.restorers);
  const dirty = new Set([...staged.values()].map((each) => each.panel));
  // ⚠ A write that failed stays staged, and the bar says so until the next press.
  const [failed, setFailed] = useState(false);
  const apply = useCallback(async () => {
    const left = await applySettings();
    setFailed(left.length > 0);
    return left.length === 0;
  }, []);
  // ⚠ From the store, so the Help menu can open Settings AT a page.
  // See `useSettingsOpen` — this was `useState` and the tab strip was its
  // only writer.
  const section = useSettingsOpen((state) => state.section);
  const setSection = useSettingsOpen((state) => state.setSection);
  // ⚠ Falls back to the first entry rather than rendering nothing: `section`
  // comes from state this component owns, so it cannot normally miss — but a
  // blank body under a lit tab is the one failure that looks like a hang.
  const active = SECTIONS.find((entry) => entry.id === section) ?? SECTIONS[0];
  const Panel = active.Panel;
  const { ref: dialog, onKeyDown } = useModalKeys<HTMLDivElement>(open, onClose);
  // ⛔ Its sounds, and a cut exactly as long as each of them — the timing
  // table's `modal.open` and `modal.close` (`data-modal-cut` below).
  useModalSound(open);

  const cut = useCut(open, 'modal');
  if (!cut.rendered) return null;

  const dialogNode = (
    <div
      ref={dialog}
      role="dialog"
      aria-modal="true"
      aria-label={t('settings.title')}
      data-testid="settings"
      className="wavelyne-modal"
      onMouseDown={(event) => {
        event.stopPropagation();
      }}
      onKeyDown={onKeyDown}
    >
      <header data-fluid-row className="wavelyne-modal-header">
        <h2 className="wavelyne-modal-title">{t('settings.title')}</h2>
        <span className="wavelyne-region-fill" aria-hidden="true" />
        {/* ⛔ A small icon, its name and its shortcut its tooltip (THE LAYOUT PASS). */}
        <IconButton
          glyph="cancel"
          label={t('settings.close')}
          shortcut={formatChord('Escape')}
          testId="settings-close"
          onClick={onClose}
        />
      </header>

      <div className="wavelyne-modal-body">
        {/* ⚠ `tablist`, so a screen reader announces "5 of 10" rather than
                reading ten unrelated buttons. ⛔⛔ THE LAYOUT PASS (TASK-437I): the
                kit's recessed rail, the chosen section a raised cap with a lit
                LED — shape as well as colour — laid down the side
                (`orientation="vertical"`: one tab stop, Up and Down moving AND
                choosing, Home and End to its ends), because thirteen sections in
                eighteen languages would not fit across. ⚠ Only its place is
                Settings' own (`.wavelyne-settings-nav`). */}
        <div className="wavelyne-settings-nav">
          <Tabs
            label={t('settings.title')}
            orientation="vertical"
            value={section}
            testId="settings-tab"
            tabs={SECTIONS.map((entry) => ({
              value: entry.id,
              label: t(entry.labelKey),
              panelId: 'settings-tabpanel',
              id: `settings-tab-${entry.id}`,
              // ⛔ A dot on a panel with a change staged on it.
              ...(dirty.has(entry.id) ? { mark: t('settings.unsaved') } : {}),
            }))}
            onChange={setSection}
          />
        </div>

        {/*
          ⛔⛔ **`tabIndex={0}` BECAUSE THIS SCROLLS** — WCAG 2.1.1, TASK-143.

          ▶ The panel is `overflow-y: auto`. A scrollable region that cannot take
          focus can be scrolled with a mouse wheel and **not at all** from a
          keyboard — so Settings ▸ Credits, which is a list hundreds of entries
          long, was a surface a keyboard-only producer could read the first
          screenful of and no more.

          ⚠ Found by axe (`scrollable-region-focusable`) in a rendered window.
          No unit test could see it: it is a fact about the computed overflow of
          an element, not about the markup.
        */}
        <div
          role="tabpanel"
          id="settings-tabpanel"
          tabIndex={0}
          aria-label={t(active.labelKey)}
          data-testid={`settings-panel-${section}`}
          className="wavelyne-settings-panel"
        >
          <Panel />
        </div>
      </div>

      {/* ⛔ Freally Sourcerer's bar: Restore Defaults at the start; OK, Cancel, Apply at the end.
          ⚠ Text buttons, as every press in Settings is since THE LAYOUT PASS: no rendered key. */}
      <footer className="wavelyne-settings-bar" data-testid="settings-bar">
        <button
          type="button"
          className="wavelyne-textbutton"
          data-testid="settings-restore"
          disabled={!restorers.has(section)}
          onClick={() => {
            restoreDefaults(section);
          }}
        >
          {t('settings.restoreDefaults')}
        </button>
        {failed ? (
          <p className="wavelyne-settings-bar-note" role="status" data-testid="settings-failed">
            {t('settings.applyFailed')}
          </p>
        ) : (
          <span className="wavelyne-region-fill" aria-hidden="true" />
        )}
        <button
          type="button"
          className="wavelyne-textbutton"
          data-primary="true"
          data-testid="settings-ok"
          onClick={() => {
            void apply().then((done) => {
              if (done) setOpen(false);
            });
          }}
        >
          {t('settings.ok')}
        </button>
        <button
          type="button"
          className="wavelyne-textbutton"
          data-testid="settings-cancel"
          onClick={onClose}
        >
          {t('settings.cancel')}
        </button>
        <button
          type="button"
          className="wavelyne-textbutton"
          data-testid="settings-apply"
          disabled={staged.size === 0}
          onClick={() => {
            void apply();
          }}
        >
          {t('settings.apply')}
        </button>
      </footer>
    </div>
  );

  // ⚠ Two branches so `classes.defined.test.ts` sees both motion classes as
  // literals — a class assembled in a ternary is invisible to it — and so
  // § F-22's reduced-motion path is a genuinely different tree.
  //
  // ⚠ A click on the ground closes it, which is what every user tries first.
  // The dialog stops the event, so a click inside does not.
  if (cut.className === 'wavelyne-fade') {
    return (
      <div
        className="wavelyne-modal-scrim wavelyne-fade"
        data-cut={cut.direction}
        data-testid="settings-scrim"
        onMouseDown={onClose}
      >
        {dialogNode}
      </div>
    );
  }

  return (
    <div
      className="wavelyne-modal-scrim wavelyne-cut"
      data-cut={cut.direction}
      data-modal-cut="true"
      data-testid="settings-scrim"
      onMouseDown={onClose}
    >
      {dialogNode}
    </div>
  );
}
