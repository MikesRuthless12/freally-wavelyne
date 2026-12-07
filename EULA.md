# Freally Wavelyne — End User License Agreement (EULA)

**Software:** Freally Wavelyne ("the Software")
**Author:** Mike Weaver ("the Author") — freallyproducts@gmail.com
**Effective date:** 2026-12-04

Freally Wavelyne is free and open-source software. This agreement is shown
before first use so you know what the Software is, what it does on your
computer and over the network, and that it comes with no warranty. It takes no
right away from you: your rights to use, copy, change and share the Software
come from its licence, below.

> **The Software asks you to read this once before it opens.** It presents this
> text the first time it starts, and again whenever its wording changes.
> Choosing **Agree** records that you have read it; choosing **Decline** closes
> the Software and costs you nothing already saved. You may reopen this text at
> any time from the Software's About page.

## 1. Licence: the GNU Affero General Public License, version 3
The Software is free software: you can redistribute it and/or modify it under
the terms of the **GNU Affero General Public License, version 3 only**, as
published by the Free Software Foundation. You may run it for any purpose, study
and change its source, and share or sell copies, changed or not, as long as you
pass on the same freedoms and the source code with them; if you let others use
a changed version over a network, you offer them its source too. The full
licence is in `LICENSE`, beside this file and in the installer.

The Author also offers a closed-source commercial licence, on request, to anyone
who wants to keep their own changes closed. It changes nothing for you: this
copy, and every copy under the licence above, stays free.

The Software is provided **free of charge, in full** — every feature, for
everyone. There is no paid tier, no license key, no in-app purchase, and no
advertising, and there never will be.

The name **Freally**, the Freally logo and the product names are not covered by
the licence: a changed version you share must use another name (see
`TRADEMARKS.md`).

## 2. Your output, and your responsibility
The Software is a general-purpose digital audio workstation. It records, edits,
arranges, synthesises and renders audio and MIDI, hosts third-party audio
plugins, and plays back audio files you choose to import ("User Content").

**The projects, MIDI, audio, stems, renders and video you create with the Software
are yours.** The Author claims no ownership of them and asserts no licence over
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
- **Trademark, publicity, defamation, privacy and anti-harassment** laws —
  including in your use of the Software's collaboration features, which carry
  live voice, video, screen share, chat and file transfer between people you have
  chosen to connect to.

**The Author is not responsible for, and assumes no liability for, any User
Content you create, import, export, share, transfer, or distribute, or for any
use you make of the Software, or for the conduct of any other person in a
collaboration session.**

## 3. Network use, and third-party components
The Software requires **no account**, collects **no telemetry**, and never sends
your projects, your audio, or any information about you or your machine anywhere.
Recording, editing, playback, mixing and export are entirely local.

**The Software makes no outbound connection you did not ask for.** There are
exactly three occasions on which it uses the network, and every one of them is
something you started — by an action, or by switching an option on:

1. **A collaboration session that you open or join.** The Software connects
   directly to the other people in that session, peer to peer. There is no server
   in the middle, no account, and nothing is stored anywhere central. ⚠ A room
   code contains your public IP address; the Software tells you so at the point
   you copy one, and you should treat it like a password.
2. **An address lookup (STUN)**, used only while establishing a collaboration
   session, to discover your public address. By default the Software asks
   **Google's public STUN servers** (`stun.l.google.com`, `stun1.l.google.com`,
   `stun2.l.google.com`), so Google learns your public IP address when you open or
   join a session. Settings ▸ Collaboration shows the servers, lets you replace
   them with your own, or contact none at all (rooms then work only between
   computers on the same network).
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
   made with a key held only by the Author; one that does not verify is refused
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
of any kind**. It downloads no models and performs no inference.

The Software incorporates third-party open-source components and data under their
own licences, listed in `THIRD-PARTY-NOTICES.md` and shown in the Software's own
Credits page, which is generated from the build rather than maintained by hand.
The Software bundles no text fonts; it uses your operating system's own typefaces.
Crash and error reports are **never transmitted automatically**: a report is
written locally, shown to you in full, and sent only if you choose to send it —
as a public GitHub issue or an e-mail, by you.

## 4. No warranty
THE SOFTWARE IS PROVIDED "AS IS" AND "AS AVAILABLE", WITHOUT WARRANTY OF ANY KIND,
EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE IMPLIED WARRANTIES OF
MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE, AND NON-INFRINGEMENT, AS
SECTIONS 15 AND 16 OF THE GNU AFFERO GENERAL PUBLIC LICENSE ALSO STATE. THE
AUTHOR DOES NOT WARRANT THAT THE SOFTWARE WILL BE ERROR-FREE OR UNINTERRUPTED,
THAT ANY COLLABORATION SESSION WILL CONNECT OR REMAIN CONNECTED, THAT ANY
THIRD-PARTY PLUGIN WILL LOAD OR BEHAVE CORRECTLY, OR THAT AUDIO PLAYBACK AND
RECORDING WILL BE FREE OF DROPOUTS OR LATENCY, WHICH MAY DEPEND ON YOUR HARDWARE,
DRIVERS, NETWORK, AND AUDIO DEVICE CONFIGURATION.

## 5. Limitation of liability
TO THE MAXIMUM EXTENT PERMITTED BY LAW, AND AS SECTION 16 OF THE GNU AFFERO
GENERAL PUBLIC LICENSE ALSO STATES, THE AUTHOR WILL NOT BE LIABLE FOR ANY
INDIRECT, INCIDENTAL, SPECIAL, CONSEQUENTIAL, OR PUNITIVE DAMAGES, OR FOR ANY LOSS
OF DATA, PROJECTS, SESSIONS, RECORDINGS, PROFITS, OR GOODWILL, ARISING OUT OF OR
RELATED TO THE SOFTWARE, EVEN IF ADVISED OF THE POSSIBILITY OF SUCH DAMAGES.

## 6. Collaboration sessions
Collaboration is peer to peer and unmoderated. The Author operates no server,
sees no session, stores no message, and cannot recover, moderate, or intervene in
anything that happens in one. You choose who you connect to, and you are
responsible for what you send and receive. Sessions are limited to four
participants for technical reasons stated in the documentation, and a proportion
of connections will fail for network reasons outside anyone's control. Sample
packs stay with whoever owns them: only a take someone recorded travels.

## 7. Third-party plugins
The Software can host third-party VST3 and CLAP plugins. Those plugins are not part
of the Software, are governed by their own licences, and run as separate processes.
The Author is not responsible for their behaviour, their licensing, or any damage
they cause.

## 8. Changes to this text
A new version of this text is shown in the Software for you to read before you
continue. Your rights under the licence in section 1 do not depend on it.

## 9. The whole of it
This text, `LICENSE` (the GNU Affero General Public License, version 3),
`TRADEMARKS.md` and `THIRD-PARTY-NOTICES.md` are everything that applies to the
Software. Where they differ, the GNU Affero General Public License governs your
rights in the Software.

## 10. Contact
freallyproducts@gmail.com

Copyright (C) 2026 Mike Weaver. Free software under the GNU Affero General
Public License, version 3 only; a commercial licence on request.
