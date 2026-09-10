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
    <figure className="ronin-tile" data-testid={testid} style={{ borderColor: peerColour(colour) }}>
      <video
        ref={element}
        autoPlay
        playsInline
        // ⛔ See the header: this is about autoplay, not about losing the sound.
        muted
        className="ronin-tile-video"
        data-fit={contain ? 'contain' : 'cover'}
      />
      <figcaption className="ronin-tile-name">{label}</figcaption>
    </figure>
  );
}

export function Tiles({ members }: { readonly members: readonly Member[] }) {
  const { t } = useTranslation();
  const media = useRoom((state) => state.media);

  // ⚠ One helper: the two differed only in which slot they read, and a pair of
  // near-identical `flatMap`s is where a fix to one silently misses the other.
  const sending = (slot: 'camera' | 'screen') =>
    members.flatMap((member) => {
      const track = media.get(member.id)?.[slot];
      return track == null ? [] : [{ member, track }];
    });
  const faces = sending('camera');
  const presenting = sending('screen');

  // ⚠ Nothing at all rather than an empty frame: a room where nobody has turned
  // a camera on should look like a room, not like a broken video call.
  if (faces.length === 0 && presenting.length === 0) return null;

  return (
    <section className="ronin-tiles" data-testid="room-tiles">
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

      <div className="ronin-tiles-faces">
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
