# Freally Wavelyne — End User License Agreement (EULA)

**Software:** Freally Wavelyne ("the Software")
**Licensor:** Mike Weaver <freallyproducts@gmail.com> ("the Licensor")
**Effective date:** ______ *(to be set on release)*

By installing, copying, or using the Software, you ("the User") agree to this
Agreement. If you do not agree, do not install or use the Software.

> **You cannot use Freally Wavelyne until you have read this Agreement and accepted
> its terms.** The Software presents this text the first time it opens and will
> not play, record, generate, export, or save anything until you choose
> **Agree**. Choosing **Decline** is not a penalty and costs you nothing that was
> already saved — it simply leaves the Software inert. You may reopen this
> Agreement and accept it at any time, and the Software becomes usable
> immediately. If this Agreement changes in a way that materially affects your
> rights, you will be asked to read and accept it again.

## 1. License grant
The Software is **proprietary** and **All Rights Reserved**. Subject to this
Agreement, the Licensor grants you a personal, non-exclusive, non-transferable,
revocable license to install and use the Software for your own lawful purposes.
No ownership rights are transferred. You may not sell, sublicense, rent, lease, or
redistribute the Software.

The Software is provided **free of charge, in full** — every feature, for
everyone. There is no paid tier, no license key, no in-app purchase, and no
advertising.

## 2. Restrictions
Except to the extent applicable law expressly permits, or as expressly permitted by
the contribution terms in `LICENSE`, you may not: (a) reverse engineer, decompile, or
disassemble the Software; (b) remove or alter any proprietary notices; (c) copy the
Software to develop a competing product; or (d) use the Software in violation of any
law.

## 3. Your output, and your responsibility
The Software is a general-purpose digital audio workstation. It records, edits,
arranges, synthesises and renders audio and MIDI; it procedurally generates
original MIDI patterns and arrangements; it hosts third-party audio plugins; and
it plays back audio files you choose to import ("User Content").

**The projects, MIDI, audio, stems, renders and video you create with the Software
are yours.** The Licensor claims no ownership of them and asserts no license over
them. You may use them for any lawful purpose, including commercial release, with
no royalty and no attribution requirement.

**You are solely responsible for your User Content and for how you use the
Software,** including ensuring that you have all necessary rights and permissions
and that your use complies with all applicable laws — including, without
limitation:

- **Copyright and intellectual-property** laws — in particular, you are
  responsible for the samples, one-shots, loops, stems and audio files you import
  into the Software, and for anything you or a collaborator transfers through a
  collaboration session. Do not import or distribute audio you do not have the
  right to use.
- **Trademark and publicity** laws — artist and producer names appear in the
  Software's style dataset solely as descriptive references to a musical style.
  They do not imply endorsement, affiliation, or authorship, and you should not
  market your output as being *by* an artist, or as an official or authorised work
  of theirs. See `docs/legal/disclaimer.md`.
- **Defamation, privacy, and anti-harassment** laws — including in your use of
  the Software's collaboration features, which carry live voice, video, screen
  share, chat and file transfer between people you have chosen to connect to.

The Software's style dataset encodes **research-derived stylistic parameters**
(tempo ranges, swing values, note-density and contour rules, arrangement
conventions). It contains no copied MIDI, no sampled audio, and no reproduction of
any specific recording, and the Software has no feature that recreates a specific
song. Musical style, as distinct from a specific fixed recording or composition, is
not itself protected by copyright — but you remain responsible for the finished work
you release.

**The Licensor is not responsible for, and assumes no liability for, any User
Content you create, generate, import, export, share, transfer, or distribute, or
for any use you make of the Software, or for the conduct of any other person in a
collaboration session.**

## 4. Indemnification
You agree to indemnify, defend, and hold harmless the Licensor from and against
any claims, damages, liabilities, losses, and expenses (including reasonable legal
fees) arising out of or related to your User Content, your use of the Software, or
your breach of this Agreement.

## 5. Architecture, network use, and third-party components
The Software requires **no account**, collects **no telemetry**, and never sends
your projects, your audio, your generated output, or any information about you or
your machine anywhere. Recording, editing, generation, playback, mixing and export
are entirely local.

**The Software makes no outbound connection you did not ask for.** There are
exactly three occasions on which it uses the network, and every one of them is
something you started — by an action, or by switching an option on:

1. **A collaboration session that you open or join.** The Software connects
   directly to the other people in that session, peer to peer. There is no server
   in the middle, no account, and nothing is stored anywhere central. ⚠ A room
   code contains your public IP address; the Software tells you so at the point
   you copy one, and you should treat it like a password.
2. **A STUN lookup**, used only while establishing a collaboration session, to
   discover your public address. The server contacted is shown in Settings and can
   be changed or replaced with your own.
3. **An update check**, which runs only when you press *Check for updates*, or at
   launch if you have switched that on — it is **off by default**. It requests a
   static file describing the latest version and sends nothing about you or your
   machine. No update is ever installed without your explicit choice.
   ⚠ **Switching on the launch check is the one thing that makes the Software
   use the network without you doing anything on the day**, which is why it is
   said here as well as in Settings: after that, one request is made each time
   the Software opens, until you switch it off again. Settings shows the exact
   address that would be contacted and the last time one actually was.
   ⛔ Every update the Software will install carries a cryptographic signature
   made with a key held only by the author; one that does not verify is refused
   with an error rather than installed, and the Software will not fall back to
   an unencrypted connection to fetch one.

This can be reviewed in the source, and is enforced by a build gate
(`scripts/check-denylist.mjs`) rather than left as a promise: **no part of the
Software can reach an HTTP client except the collaboration and update components
named above**, and the gate proves it by walking the dependency graph rather
than by searching for names.

⚠ **Said precisely, because it will be checked.** The Software is built on the
Tauri application framework, which links an HTTP library into every application
made with it for its own internal asset handling. That library is not reachable
from any part of the Software, is not used to contact anything, and is listed in
the generated `THIRD-PARTY-NOTICES.md` like every other component. The claim
above is about what the Software *does*, and it is verifiable from the outside:
capture the network traffic of a whole session with the update check off and no
collaboration session open, and there is none.

The Software contains **no machine-learning or artificial-intelligence components
of any kind**. It downloads no models and performs no inference. All generation is
deterministic, rule-based, procedural code operating on hand-authored style data;
the same seed and settings reproduce the same output.

The Software incorporates third-party open-source components under their own
licenses, listed in `THIRD-PARTY-NOTICES.md` and shown in the Software's own
Credits page, which is generated from the build rather than maintained by hand.
The Software bundles no fonts; it uses your operating system's own typefaces.
Crash and error reports are **never transmitted automatically**: a report is
written locally, shown to you in full, and sent only if you choose to send it.

## 6. No warranty
THE SOFTWARE IS PROVIDED "AS IS" AND "AS AVAILABLE", WITHOUT WARRANTY OF ANY KIND,
EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE IMPLIED WARRANTIES OF
MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE, AND NON-INFRINGEMENT. THE
LICENSOR DOES NOT WARRANT THAT THE SOFTWARE WILL BE ERROR-FREE OR UNINTERRUPTED,
THAT ANY COLLABORATION SESSION WILL CONNECT OR REMAIN CONNECTED, THAT ANY
THIRD-PARTY PLUGIN WILL LOAD OR BEHAVE CORRECTLY, OR THAT AUDIO PLAYBACK AND
RECORDING WILL BE FREE OF DROPOUTS OR LATENCY, WHICH MAY DEPEND ON YOUR HARDWARE,
DRIVERS, NETWORK, AND AUDIO DEVICE CONFIGURATION.

## 7. Limitation of liability
TO THE MAXIMUM EXTENT PERMITTED BY LAW, THE LICENSOR WILL NOT BE LIABLE FOR ANY
INDIRECT, INCIDENTAL, SPECIAL, CONSEQUENTIAL, OR PUNITIVE DAMAGES, OR FOR ANY LOSS
OF DATA, PROJECTS, SESSIONS, RECORDINGS, PROFITS, OR GOODWILL, ARISING OUT OF OR
RELATED TO THE SOFTWARE OR THIS AGREEMENT, EVEN IF ADVISED OF THE POSSIBILITY OF
SUCH DAMAGES. THE LICENSOR'S TOTAL LIABILITY WILL NOT EXCEED THE AMOUNT YOU PAID
FOR THE SOFTWARE, WHICH IS ZERO.

## 8. Collaboration sessions
Collaboration is peer to peer and unmoderated. The Licensor operates no server,
sees no session, stores no message, and cannot recover, moderate, or intervene in
anything that happens in one. You choose who you connect to, and you are
responsible for what you send and receive. Sessions are limited to four
participants for technical reasons stated in the documentation, and a proportion
of connections will fail for network reasons outside anyone's control.

## 9. Third-party plugins
The Software can host third-party VST3 and CLAP plugins. Those plugins are not part
of the Software, are governed by their own licenses, and run as separate processes.
The Licensor is not responsible for their behaviour, their licensing, or any damage
they cause.

## 10. Termination
This Agreement terminates automatically if you breach it. On termination you must
stop using and delete the Software. Sections 3, 4, 6, 7, 8 and 9 survive.

## 11. Changes to this Agreement
The Licensor may update this Agreement. A change that materially affects your
rights is presented in the Software for you to read and accept before you continue
using it.

## 12. Governing law
This Agreement is governed by the laws of the jurisdiction in which the Licensor
resides, without regard to conflict-of-law rules.

## 13. Entire agreement
This Agreement, together with `LICENSE`, is the entire agreement between you and
the Licensor concerning the Software.

## 14. Contact
freallyproducts@gmail.com
