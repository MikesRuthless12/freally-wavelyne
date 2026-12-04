/**
 * ⛔⛔ **SETTINGS → COLLABORATION — TASK-103 and TASK-104.**
 *
 * ▶ `build-prompts-guide.md` § F-07: *"A rotating list of public servers so one
 * operator's outage does not break the feature, user-substitutable in Settings,
 * and ⛔ **which server was contacted is displayed in Settings.** For a product
 * that advertises offline, a silent network request is a broken promise."*
 *
 * ## ⛔⛔ THE DISCLOSURE IS THE POINT OF THIS SCREEN
 *
 * ⚠ **Wavelyne's own Settings say `No account, no telemetry, no automatic
 * connections of any kind`** — that string is in this very dialog, in eighteen
 * languages. ▶ Opening a room *does* make a network request, and the only way
 * both sentences can be true is if the second one is never automatic and the
 * request is shown. So this section says what will be contacted, what **was**
 * contacted, and offers a switch that contacts nobody at all.
 *
 * ⚠ **"Was contacted" is read off the candidates that came back**, not off the
 * list that was configured — see `peer.ts`'s `contactedIn`. A panel that echoed
 * its own settings back would be a promise kept by coincidence.
 *
 * ## ⚠ The relay field, and why it is not always offered
 *
 * ▶ § F-07: TURN is *"not shipped — a relay costs bandwidth forever, scaling
 * with users, and that bill would be Mike's"*, and *"roughly one pair in ten
 * will fail to connect"*. ⛔ So this is where a producer puts **their own**, and
 * `room.oneInTen` says up front that some pairs need it — because a field with
 * no explanation reads as something everybody was supposed to fill in.
 */

import { useState } from 'react';
import { useTranslation } from 'react-i18next';

import { mediaSupport } from '../../lib/room/media';
import { STUN_SERVERS, effectiveStun } from '../../lib/room/peer';
import { MAX_HANDLE_CHARS } from '../../state/preferences';
import { usePreferenceDraft, useRestoreDefaults } from '../../state/settingsDraft';
import { useRoom } from '../../state/room';

import { Toggle } from '../controls/Toggle';
import { Glyph } from '../glyphs/Glyph';

/** ⚠ One server per line is the shape a person edits; the store keeps a list. */
function asLines(servers: readonly string[]): string {
  return servers.join('\n');
}

function asList(text: string): string[] {
  return text
    .split('\n')
    .map((line) => line.trim())
    .filter((line) => line !== '');
}

export function CollaborationSection() {
  const { t } = useTranslation();
  // ⚠ Not memoised: three `typeof` checks, once per render of a settings
  // page, and a cached answer about the environment is a stale answer.
  const support = mediaSupport();
  // ⛔ Staged, written by Apply or OK (the owner, 2026-11-17).
  const [settings, setSettings] = usePreferenceDraft('collaboration', 'collaboration');
  useRestoreDefaults('collaboration', ['collaboration']);
  const contacted = useRoom((state) => state.contacted);
  const relayed = useRoom((state) => state.relayed);
  // ⚠ The STUN box's text while it has focus, `null` otherwise — see the box.
  const [draft, setDraft] = useState<string | null>(null);

  const patch = (change: Partial<typeof settings>) => {
    setSettings({ ...settings, ...change });
  };

  // ⛔ **The same function the room itself uses**, so this line cannot say one
  // thing while the connection does another. ⚠ It was a third copy of the rule,
  // and a differently shaped one: it left the *disabled* case out and handled it
  // in the markup below, so anything reading `effective` as "the list" got the
  // wrong answer.
  const effective = effectiveStun(settings);
  // ⚠ **Captured, not read through `settings` inside the callbacks.**
  // `tsconfig` sets `exactOptionalPropertyTypes`, and a narrowing done in JSX
  // does not survive into a closure — so spreading `settings.turn` there gives
  // every field an optional type and the object stops being a `TurnCredentials`.
  const turn = settings.turn;

  return (
    <div className="wavelyne-settings-group">
      <div className="wavelyne-field-row">
        <span className="wavelyne-field-text">
          <label className="wavelyne-field-label" htmlFor="room-handle">
            {t('collab.handle')}
          </label>
          {/*
            ⛔ **TASK-105's rule, said on the screen where the name is typed.**
            Handles are user-typed and unverified, and the interface never
            implies otherwise — there is no account, so there is nothing that
            could verify one.
          */}
          <span className="wavelyne-field-description">{t('collab.handleHint')}</span>
        </span>
        <input
          id="room-handle"
          type="text"
          maxLength={MAX_HANDLE_CHARS}
          value={settings.handle}
          data-testid="room-handle"
          onChange={(event) => {
            patch({ handle: event.target.value });
          }}
        />
      </div>

      <div className="wavelyne-field-row">
        <span className="wavelyne-field-text">
          <label className="wavelyne-field-label" htmlFor="stun-servers">
            {t('collab.stun')}
          </label>
          <span className="wavelyne-field-description">{t('collab.stunHint')}</span>
          {/* ⛔ TASK-LEGAL1 (2026-12-04): whose the defaults are, and what asking one tells them. */}
          <span className="wavelyne-field-description" data-testid="stun-whose">
            {t('collab.stunWhose')}
          </span>
        </span>
        <textarea
          id="stun-servers"
          rows={3}
          spellCheck={false}
          disabled={settings.stunDisabled}
          // ⛔⛔ **THE RAW TEXT WHILE IT IS BEING TYPED.** This was
          // `asLines(settings.stun)` — the stored list, re-joined — and the
          // list drops empty lines, so the empty second line `Enter` makes was
          // normalised away on the same keystroke: the caret jumped back to the
          // end of the first server and a second one could not be started. ▶
          // The draft is what is shown until the box is left; the list is still
          // saved on every keystroke, so the "would be used" line stays live.
          value={draft ?? asLines(settings.stun)}
          placeholder={asLines(STUN_SERVERS)}
          data-testid="stun-servers"
          onFocus={() => {
            setDraft(asLines(settings.stun));
          }}
          onChange={(event) => {
            setDraft(event.target.value);
            patch({ stun: asList(event.target.value) });
          }}
          onBlur={() => {
            // ⚠ Normalised on the way out: trimmed, one server per line.
            setDraft(null);
          }}
        />
      </div>

      {/* ⚠ What would actually be used, including when the box is empty. */}
      <p className="wavelyne-field-description" data-testid="stun-effective">
        {effective.length === 0
          ? t('collab.stunNone')
          : t('room.servers', { servers: effective.join(', ') })}
      </p>

      {/*
        ⛔ **A real choice, and it mostly will not connect.** It exists so
        that "advertises offline" can be *proved* rather than believed: with
        this on, opening a room contacts nobody at all. ⚠ The rendered switch,
        as every other on/off setting is (owner, 2026-10-06).
      */}
      <Toggle
        label={t('collab.stunDisable')}
        description={t('collab.stunDisableHint')}
        checked={settings.stunDisabled}
        testId="stun-disabled"
        onChange={(on) => {
          patch({ stunDisabled: on });
        }}
      />

      {/*
        ⛔⛔ **WHICH SERVER WAS ACTUALLY CONTACTED.** § F-07 asks for exactly
        this, in exactly this place. ⚠ Empty until a room has been opened, and
        saying so is the honest half: a line that showed the configured list
        before anything happened would be reporting a request nobody made.
      */}
      <p className="wavelyne-field-description" data-testid="stun-contacted">
        {contacted.length === 0
          ? t('room.contactedNone')
          : t('room.contacted', { servers: contacted.join(', ') })}
      </p>

      {/*
        ⛔⛔ **WHAT THIS MACHINE CAN ACTUALLY DO** — PRE-9.5-PROBE.

        ▶ Phase 9.5's media rides the webview's own WebRTC stack, and whether
        that stack is reachable **depends on the scheme the installed build
        loads from**. ⚠ `tauri dev` serves over `http://127.0.0.1:1420`, a secure
        origin everywhere; the shipped application loads from
        `http://tauri.localhost` on Windows and `tauri://localhost` elsewhere —
        a custom scheme WebKit does not automatically treat as secure.

        ⛔⛔ **So this can be true on the machine that built it and false in the
        installer, and only the installed build can say.** That is why it is
        drawn here rather than asserted in a test: `scripts/probe-webview.mjs`
        answers Windows over CDP, and a person reads these three lines out of
        the real macOS and Linux builds, which no harness here can reach.

        ⚠ Read at render rather than held in state: nothing about it changes
        while the window is open, and a stale cached answer about what the
        machine can do would be worse than no answer.
      */}
      <div className="wavelyne-field-text" data-testid="media-support">
        <span className="wavelyne-field-label">{t('collab.canDo')}</span>
        <span className="wavelyne-field-description">{t('collab.canDoWhy')}</span>
        <ul className="wavelyne-can-list">
          {(
            [
              // ⛔ Ordered so the fact that EXPLAINS the others comes first. A
              // missing secure context is why the camera row is ❌, and reading
              // them the other way round sends a producer hunting for the wrong
              // thing entirely.
              ['secure-context', 'collab.canSecure', support.secureContext],
              ['media-devices', 'collab.canCamera', support.mediaDevices],
              ['webrtc', 'collab.canWebrtc', support.webrtc],
            ] as const
          ).map(([id, key, ok]) => (
            <li
              key={id}
              className="wavelyne-can-row"
              data-testid={`can-${id}`}
              data-ok={String(ok)}
            >
              {/* ⚠ The glyph is decorative — `data-ok` is what a probe reads,
                  and the label says which fact it is in the producer's own
                  language. A tick with no name is not an answer. \u26d4 THE LAYOUT
                  PASS (TASK-437I): the family's tick and cross, never an emoji \u2014
                  told apart by shape as well as colour. */}
              <Glyph name={ok ? 'confirm' : 'cancel'} size={14} /> {t(key)}
            </li>
          ))}
        </ul>
      </div>

      <div className="wavelyne-field-row">
        <span className="wavelyne-field-text">
          <label className="wavelyne-field-label" htmlFor="turn-url">
            {t('collab.turn')}
          </label>
          <span className="wavelyne-field-description">{t('collab.turnHint')}</span>
          {/* ⚠ § F-07's own estimate, said before anybody needs it. */}
          <span className="wavelyne-field-description">{t('collab.oneInTen')}</span>
        </span>
        <input
          id="turn-url"
          type="text"
          spellCheck={false}
          placeholder="turn:example.org:3478"
          value={settings.turn?.url ?? ''}
          data-testid="turn-url"
          onChange={(event) => {
            const url = event.target.value;
            // ⛔ **All three fields or none** — a URL with no credentials is not
            // a relay ICE can use, and a half-filled entry makes every gathering
            // wait out that server's timeout for nothing.
            patch({
              turn:
                url.trim() === ''
                  ? null
                  : {
                      url,
                      username: settings.turn?.username ?? '',
                      credential: settings.turn?.credential ?? '',
                    },
            });
          }}
        />
      </div>

      {turn !== null ? (
        <>
          <div className="wavelyne-field-row">
            <span className="wavelyne-field-text">
              <label className="wavelyne-field-label" htmlFor="turn-user">
                {t('collab.turnUser')}
              </label>
            </span>
            <input
              id="turn-user"
              type="text"
              spellCheck={false}
              value={turn.username}
              data-testid="turn-user"
              onChange={(event) => {
                patch({ turn: { ...turn, username: event.target.value } });
              }}
            />
          </div>
          <div className="wavelyne-field-row">
            <span className="wavelyne-field-text">
              <label className="wavelyne-field-label" htmlFor="turn-password">
                {t('collab.turnPassword')}
              </label>
              {/*
                ⛔⛔ **SAID OUT LOUD: THIS IS STORED IN PLAIN TEXT.** Wavelyne has
                no keychain, and inventing one for a single field would be a
                security mechanism nobody reviewed. ▶ A producer who knows where
                their credential lives can decide whether to put it there.
              */}
              <span className="wavelyne-field-description">{t('collab.turnPasswordHint')}</span>
            </span>
            <input
              id="turn-password"
              type="password"
              autoComplete="off"
              value={turn.credential}
              data-testid="turn-password"
              onChange={(event) => {
                patch({ turn: { ...turn, credential: event.target.value } });
              }}
            />
          </div>
          {/* ⚠ Whether the relay is actually being used, not whether it is configured. */}
          <p className="wavelyne-field-description" data-testid="turn-working">
            {relayed ? t('collab.turnWorking') : t('collab.turnUntested')}
          </p>
        </>
      ) : null}
    </div>
  );
}
