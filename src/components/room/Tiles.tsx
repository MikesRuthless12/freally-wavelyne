/**
 * ⛔⛔ **THE FACES, AND WHOEVER IS PRESENTING** — TASK-110 (FR-C07) and
 * TASK-111 (FR-C08).
 *
 * ▶ `prd.md` § 2.5: camera tiles are 320 × 180 at 15 fps; a shared screen is
 * 1440 × 900 at 6–8 fps and there is one presenter.
 *
 * # ⛔⛔ A `<video>` NEEDS ITS `srcObject` SET IN JAVASCRIPT
 *
 * ⚠ **There is no `src` attribute for a `MediaStream`.** React cannot express it
 * as a prop, so every tile sets it through a ref — and a tile that forgot would
 * render a correctly sized black rectangle with no error anywhere, which is
 * exactly the shape this project keeps recording.
 *
 * # ⚠ `playsInline` AND `muted` ARE NOT DECORATION
 *
 * ⛔ `muted` on a **remote** video element is what stops the browser refusing to
 * autoplay it — and the audio is not lost, because voice arrives on its own
 * transceiver and is played by the room's audio path, not by this element. ▶ A
 * tile that carried the sound would play it twice.
 */

import { useEffect, useRef } from 'react';
import { useTranslation } from 'react-i18next';

import { displayName, peerColour } from '../../lib/room/cursor';

import type { PeerColour } from '../../lib/room/cursor';
import { useRoom } from '../../state/room';
import { listenFor } from '../../lib/room/talking';

import type { MediaSlot } from '../../lib/room/peer';
import type { Member } from '../../state/room';

/** One `<video>`, wired to a track that can arrive and leave at any moment. */
function Tile({
  track,
  label,
  testid,
  contain,
  colour,
}: {
  readonly track: MediaStreamTrack;
  readonly label: string;
  readonly testid: string;
  readonly contain: boolean;
  /** ⛔ TASK-105: *"a peer's colour is identical in every surface"* — cursor,
   *  camera ring, chat, Split Sheet row. ⚠ Through `peerColour`, so a tile and
   *  its owner's chat row cannot drift apart. */
  readonly colour: PeerColour;
}) {
  const element = useRef<HTMLVideoElement | null>(null);

  useEffect(() => {
    const video = element.current;
    if (video === null) return;
    // ⚠ A fresh `MediaStream` per track rather than the one it arrived in: a
    // peer's camera and screen come on separate transceivers and putting both
    // in one stream would make each tile show whichever the browser picked.
    video.srcObject = new MediaStream([track]);
    return () => {
      video.srcObject = null;
    };
  }, [track]);

  return (
    <figure
      className="wavelyne-tile"
      data-testid={testid}
      style={{ borderColor: peerColour(colour) }}
    >
      <video
        ref={element}
        autoPlay
        playsInline
        // ⛔ See the header: this is about autoplay, not about losing the sound.
        muted
        className="wavelyne-tile-video"
        data-fit={contain ? 'contain' : 'cover'}
      />
      <figcaption className="wavelyne-tile-name">{label}</figcaption>
    </figure>
  );
}

/**
 * ⛔⛔ **THE THING THAT ACTUALLY MAKES A VOICE AUDIBLE.**
 *
 * ▶ **A received `MediaStreamTrack` is not played by existing.** It has to be
 * attached to a media element. ⚠ Chromium has historically rendered remote audio
 * tracks that were never attached, which is why this was missed — but **WKWebView
 * and WebKitGTK do not**, so on macOS and Linux the room would have been
 * completely silent with every meter and roster row working perfectly.
 *
 * ⛔ **Not `muted`, unlike the video tiles.** Their `muted` is an autoplay
 * concession and costs nothing because voice arrives on its own transceiver;
 * this element is that transceiver's only sink, so muting it would silence the
 * room.
 *
 * ⚠ **Hidden, not absent.** There is nothing to look at — the roster row is
 * where a producer sees who is talking — but the element has to be in the
 * document to play.
 */
function VoiceOf({ track, peer }: { readonly track: MediaStreamTrack; readonly peer: string }) {
  const element = useRef<HTMLAudioElement | null>(null);

  useEffect(() => {
    const audio = element.current;
    if (audio === null) return;
    audio.srcObject = new MediaStream([track]);
    // ⚠ `play()` rejects on some engines until the page has been interacted
    // with. Swallowed: the producer pressed a button to be in this room at all,
    // and an unhandled rejection here would reach the console on every join.
    void audio.play().catch(() => undefined);
    return () => {
      audio.srcObject = null;
    };
  }, [track]);

  // ⛔ TASK-1343 (4): the same voice watched, so the roster can show who is talking.
  useEffect(() => listenFor(peer, track), [peer, track]);

  return <audio ref={element} autoPlay data-testid={`room-voice-${peer}`} hidden />;
}

/** One member and the track they are sending on one slot. */
interface Sending {
  readonly member: Member;
  readonly track: MediaStreamTrack;
}

export function Tiles({ members }: { readonly members: readonly Member[] }) {
  const media = useRoom((state) => state.media);

  // ⚠ One helper: the two differed only in which slot they read, and a pair of
  // near-identical `flatMap`s is where a fix to one silently misses the other.
  const sending = (slot: MediaSlot): Sending[] =>
    members.flatMap((member) => {
      const track = media.get(member.id)?.[slot];
      return track == null ? [] : [{ member, track }];
    });
  const faces = sending('camera');
  const presenting = sending('screen');
  const voices = sending('voice');

  // ⚠ Nothing at all rather than an empty frame: a room where nobody has turned
  // a camera on should look like a room, not like a broken video call.
  //
  // ⛔⛔ **BUT THE VOICES STILL HAVE TO BE MOUNTED.** ▶ Returning `null` when
  // only microphones are on would mean a room where everybody can talk and
  // nobody is heard — which is exactly the state this component was in before
  // `VoiceOf` existed.
  //
  // ⛔⛔ **ONE ROOT, AND THE VOICES ARE ALWAYS ITS FIRST CHILD.** ▶ This returned
  // a fragment of `<audio>`s with no camera on and a `<section>` holding them
  // with one on — a different root type, so React tore down and rebuilt every
  // voice element in the room whenever anybody pressed Camera: `srcObject`
  // cleared, `play()` asked again, and on an engine that wants a fresh gesture
  // for that, the room went silent. ⚠ The voices now sit outside the section,
  // which comes and goes on its own.
  const pictures = faces.length > 0 || presenting.length > 0;

  return (
    <>
      {voices.map(({ member, track }) => (
        <VoiceOf key={`voice-${member.id}`} track={track} peer={member.id} />
      ))}
      {pictures ? <Pictures faces={faces} presenting={presenting} /> : null}
    </>
  );
}

/** The drawn half: whoever is presenting, then the faces. */
function Pictures({
  faces,
  presenting,
}: {
  readonly faces: readonly Sending[];
  readonly presenting: readonly Sending[];
}) {
  const { t } = useTranslation();
  return (
    <section className="wavelyne-tiles" data-testid="room-tiles">
      {/*
        ⛔⛔ **THE SHARED SCREEN COMES FIRST AND IS BIGGER.** ▶ § 2.5:
        *"sharing a DAW is sharing text and grid lines. Legibility matters."*
        A presentation shown at tile size is a presentation nobody can read.

        ⚠ **`contain`, never `cover`.** Cropping a shared piano roll to fill a
        box removes exactly the edges somebody is pointing at.
      */}
      {presenting.map(({ member, track }) => (
        <Tile
          key={`screen-${member.id}`}
          track={track}
          label={t('room.presenting', { who: displayName(member) })}
          testid={`room-screen-${member.id}`}
          contain
          colour={member.colour}
        />
      ))}

      <div className="wavelyne-tiles-faces">
        {faces.map(({ member, track }) => (
          <Tile
            key={`camera-${member.id}`}
            track={track}
            label={displayName(member)}
            testid={`room-camera-${member.id}`}
            contain={false}
            colour={member.colour}
          />
        ))}
      </div>
    </section>
  );
}
