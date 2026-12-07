; ⛔⛔ THE THREE BUNDLED PLUGINS, PUT DOWN FOR EVERY DAW, NEVER DOWNGRADED,
; NEVER TAKEN BACK — TASK-361A.
;
; ▶ Owner, 2026-10-27/28: Freally MIDI Master, Freally Flipcopy and Freally
; Takelight ship inside Wavelyne's installer, are installed for every DAW, and
; stay when Wavelyne is uninstalled. ▶ Owner, 2026-10-29: a per-machine
; installer with one UAC (`bundle.windows.nsis.installMode: "perMachine"`), so
; this runs elevated and writes `C:\Program Files\Common Files\VST3` and `…\CLAP`.
;
; ⚠ Not named in `tauri.conf.json`. `release:local` writes a hooks file into
; `target/bundled-plugins/` from `bundled-plugins.lock` — the `File` lines for
; the staged, hash-checked copies, the `Delete` lines for the same names, and
; `FREALLY_BUNDLED_PLUGINS` — which `!include`s this one, and hands it to Tauri
; with `--config`. ⛔ So a plain `tauri build` carries no plugin, and none it
; has not checked: a stage some earlier run left behind is never picked up by a
; build that did not check it.
;
; ⛔⛔ WHEN A COPY IS ALREADY THERE. The plugins carry no version resource
; (verified 2026-10-29: `FileVersion` is empty on all six binaries), so
; `GetDLLVersion` has nothing to read and nothing in the file says which build
; it is. ▶ What Wavelyne knows is what it put there itself: on every install it
; records, under `HKLM\SOFTWARE\Freally\Bundled Plugins\<name>`, the version and
; each binary's size and last-write time. So:
;
;   a link in its way (below)                  -> keep    (never followed)
;   no binary there                            -> install
;   there, and no record                       -> keep    (it might be newer)
;   there, and not what the record says        -> keep    (something replaced it)
;   there, ours, and older than this build     -> upgrade
;   there, ours, and this build or newer       -> keep
;   an upgrade whose files a DAW holds open    -> keep, and the next run tries again
;
; ⚠ "There" is a BINARY — the `.clap`, or the bundle's `x86_64-win` binary —
; never a folder (369.2, D-7): a bundle left with only its icon in it was
; `keep-changed` for good, since the identity of no binary never matches.
;
; ⛔⛔ A LINK IS NEVER FOLLOWED (369.2, D-1). This runs elevated, and a third
; party's installer can leave `Common Files\VST3` writable by every user. A
; user's junction or symbolic link as the `.clap`, as the `.vst3` bundle, or
; anywhere inside it, could steer this installer's writes into a folder the user
; cannot write, or — as `RMDir /r` did — make it delete one: `RMDir /r` follows
; a junction into whatever it points at (2026-10-30, a probe and the test). So
; a plugin whose `.clap`, bundle, or ANY entry inside the bundle is a reparse
; point (`FILE_ATTRIBUTE_REPARSE_POINT`, 0x400, read without following it) is
; `keep-linked`: nothing of it is read, deleted or written. A dangling one is
; not "nothing there". And nothing is ever removed recursively: putting a
; plugin down first deletes the files the lock names, then the bundle's own
; folders deepest first, each only if it is empty (the generated
; `FREALLY_BUNDLED_REMOVE_<n>`). ⚠ The price, written down: a file only an
; older build had is left in the bundle. ⚠ What a check cannot close: a link
; swapped in between the check and the writes. NSIS has no handle-relative
; file calls; such a race reaches only these fixed names, never a wildcard.
; ⚠ `Common Files\VST3` and `\CLAP` themselves are followed: replacing either
; takes write access to `Common Files`, which only an administrator has, and
; one who moved their VST3 folder with a junction meant it.
;
; ⛔⛔ WHAT THE MSI PUT DOWN IS OURS TOO (369.2, D-2). The MSI cannot know the
; last-write time a file will have, so it records each binary's size and its
; MD5 as Windows Installer's `MsiGetFileHash` gives it, marked `msi:` — and an
; identity so marked is computed the same way here. ⚠ Not the size alone: a PE
; binary's size moves in 512-byte steps, so a different build of the same size
; is ordinary, and taking one for ours could downgrade it. Once this installer
; puts a plugin down, the record is its own form again.
;
; ⚠ `scripts/bundled-plugins.test.mjs` holds this table in JavaScript
; (`installDecision`, its oracle), compiles this file with the makensis Tauri
; uses, runs it over a scratch folder, and holds the two to each other row by
; row.
;
; ⛔⛔ AND NOTHING ON UNINSTALL. No `NSIS_HOOK_PREUNINSTALL`, no
; `NSIS_HOOK_POSTUNINSTALL`: the uninstaller removes `$INSTDIR` and Wavelyne's
; own keys, and the plugins and their record stay for the other DAWs (owner,
; 2026-10-28). The record stays true because the files stay.
;
; ⛔⛔ THE NOTICES TRAVEL WITH THEM (owner, 2026-10-29/30). Each plugin's
; third-party notices — and MIDI Master's ATTRIBUTION.md, its CC BY corpora —
; go into Wavelyne's own install folder, `$INSTDIR\licenses\<name>\`, where a
; user looks for what a program is made of. ⚠ In the same generated
; FREALLY_BUNDLED_COPY_<n> as the plugin's files, so they are put down exactly
; when the plugin is: a copy this installer keeps is not this build, and these
; notices would name the wrong one. ⛔ And that folder is emptied first (369.2,
; D-4): a notice an older build carried and this one does not must not stay
; beside this build's. ⚠ Tauri's uninstaller deletes only the files it put
; there and then `RMDir`s `$INSTDIR` without `/r`, so the notices stay with the
; plugins they describe.
;
; ⚠ The defines below are what the test points at a scratch folder and a
; scratch key; the real installer takes their defaults.

!ifndef FREALLY_BUNDLED_PLUGINS_NSH
!define FREALLY_BUNDLED_PLUGINS_NSH

!include LogicLib.nsh

!ifndef FREALLY_PLUGINS_ROOT
  !define FREALLY_PLUGINS_ROOT "$COMMONFILES64"
!endif
!ifndef FREALLY_NOTICES_ROOT
  !define FREALLY_NOTICES_ROOT "$INSTDIR\licenses"
!endif
!ifndef FREALLY_RECORD_ROOT
  !define FREALLY_RECORD_ROOT HKLM
!endif
!ifndef FREALLY_RECORD_KEY
  !define FREALLY_RECORD_KEY "SOFTWARE\Freally\Bundled Plugins"
!endif
; ⚠ `FREALLY_INSTALLED_BY`, when defined, names the installer in the record;
; otherwise `NSIS_HOOK_POSTINSTALL` names it, from Tauri's `VERSION` (below).

Var FreallyOutDir
Var FreallyClap
Var FreallyVst3
Var FreallyVst3Binary
Var FreallyNotices
Var FreallyVersion
Var FreallyRecorded
Var FreallyFrom
Var FreallyIdentity
Var FreallyPart
Var FreallyHandle
Var FreallySize
Var FreallyHigh
Var FreallyLow
Var FreallyHash
Var FreallyWord
Var FreallyOrder
Var FreallyVerdict
Var FreallyBusy
Var FreallyKey
Var FreallyLinked
Var FreallyAttr
Var FreallyWalk

; ⛔ Sets $FreallyLinked to "1" when PATH is a reparse point — a junction, a
; symbolic link, a mount point. ⚠ `GetFileAttributesW` answers for the path
; itself and never follows it, so a dangling link is seen too; -1 is "not
; there". (WOF-compressed files hide their reparse point from it: a plugin
; `compact /exe` squeezed is not mistaken for a link.)
!macro FREALLY_LINK_CHECK FB_PATH
  Push "${FB_PATH}"
  System::Call 'kernel32::GetFileAttributesW(w s) i .s'
  Pop $FreallyAttr
  ${If} $FreallyAttr != -1
    IntOp $FreallyAttr $FreallyAttr & 0x400
    ${If} $FreallyAttr <> 0
      StrCpy $FreallyLinked "1"
    ${EndIf}
  ${EndIf}
!macroend

; ⛔ Every entry inside the folder $FreallyWalk, at any depth: $FreallyLinked
; is set at the first that is a reparse point, and the walk never goes into
; one. ⚠ Its registers are saved on the stack, so it can call itself.
Function FreallyWalk
  Push $R0
  Push $R1
  Push $R2
  StrCpy $R0 $FreallyWalk
  ClearErrors
  FindFirst $R1 $R2 "$R0\*"
  ${Do}
    ${If} $R2 == ""
    ${OrIf} $FreallyLinked == "1"
      ${ExitDo}
    ${EndIf}
    ${If} $R2 != "."
    ${AndIf} $R2 != ".."
      !insertmacro FREALLY_LINK_CHECK "$R0\$R2"
      ${If} $FreallyLinked == ""
      ${AndIf} ${FileExists} "$R0\$R2\*.*"
        StrCpy $FreallyWalk "$R0\$R2"
        Call FreallyWalk
      ${EndIf}
    ${EndIf}
    FindNext $R1 $R2
  ${Loop}
  FindClose $R1
  Pop $R2
  Pop $R1
  Pop $R0
FunctionEnd

; ⚠ One binary's identity, "size:high:low" of its last-write time, into
; $FreallyPart — "" when it is not there. Read with a shared read, which a DAW
; that has the plugin loaded still allows.
!macro FREALLY_IDENTITY_OF FILE
  StrCpy $FreallyPart ""
  ClearErrors
  FileOpen $FreallyHandle "${FILE}" r
  ${IfNot} ${Errors}
    FileSeek $FreallyHandle 0 END $FreallySize
    FileClose $FreallyHandle
    GetFileTime "${FILE}" $FreallyHigh $FreallyLow
    StrCpy $FreallyPart "$FreallySize:$FreallyHigh:$FreallyLow"
  ${EndIf}
!macroend

; ⚠ The MSI's form of one binary's identity (see the header):
; "msi:size:w0:w1:w2:w3", the four words of `MSIFILEHASHINFO.dwData` — the
; file's MD5 — as signed decimals, which `scripts/lib/bundled-plugins.mjs`
; writes the same way. "" when it is not there; one that cannot be hashed
; never matches.
!macro FREALLY_MSI_IDENTITY_OF FILE
  StrCpy $FreallyPart ""
  ClearErrors
  FileOpen $FreallyHandle "${FILE}" r
  ${IfNot} ${Errors}
    FileSeek $FreallyHandle 0 END $FreallySize
    FileClose $FreallyHandle
    StrCpy $FreallyPart "msi:$FreallySize:unhashed"
    ; MSIFILEHASHINFO: dwFileHashInfoSize (20), then dwData[4].
    System::Call '*(i 20, i 0, i 0, i 0, i 0) p .s'
    Pop $FreallyHash
    Push "${FILE}"
    System::Call 'msi::MsiGetFileHashW(w s, i 0, p $FreallyHash) i .s'
    Pop $FreallyWord
    ${If} $FreallyWord == 0
      ; ⚠ Popped in order: dwData[0] first.
      System::Call '*$FreallyHash(i, i .s, i .s, i .s, i .s)'
      StrCpy $FreallyPart "msi:$FreallySize"
      Pop $FreallyWord
      StrCpy $FreallyPart "$FreallyPart:$FreallyWord"
      Pop $FreallyWord
      StrCpy $FreallyPart "$FreallyPart:$FreallyWord"
      Pop $FreallyWord
      StrCpy $FreallyPart "$FreallyPart:$FreallyWord"
      Pop $FreallyWord
      StrCpy $FreallyPart "$FreallyPart:$FreallyWord"
    ${EndIf}
    System::Free $FreallyHash
  ${EndIf}
!macroend

; ⚠ Both binaries, the CLAP's first: "clap|vst3", in the form FB_OF makes.
!macro FREALLY_IDENTITY FB_OF
  !insertmacro ${FB_OF} "$FreallyClap"
  StrCpy $FreallyIdentity "$FreallyPart"
  !insertmacro ${FB_OF} "$FreallyVst3Binary"
  StrCpy $FreallyIdentity "$FreallyIdentity|$FreallyPart"
!macroend

; ⛔ Sets $FreallyBusy when a binary that is there cannot be opened for
; writing — which is what a DAW holding it loaded looks like. Checked before
; anything is removed, so an upgrade never leaves half a plugin behind.
; ⚠ A variable, not the error flag: LogicLib's ${Errors} is `IfErrors`, which
; CLEARS the flag it tests, so a caller testing it again saw nothing (found by
; the test that holds a binary open, 2026-10-29).
!macro FREALLY_WRITABLE FILE
  ${If} ${FileExists} "${FILE}"
    ClearErrors
    FileOpen $FreallyHandle "${FILE}" a
    ${If} ${Errors}
      StrCpy $FreallyBusy "1"
    ${Else}
      FileClose $FreallyHandle
    ${EndIf}
  ${EndIf}
!macroend

; ⛔⛔ One plugin: decide, then put it down (or not), then record what is there.
; FB_INDEX names the generated FREALLY_BUNDLED_COPY_<n> that holds its `File`s
; and FREALLY_BUNDLED_REMOVE_<n> that holds its `Delete`s.
!macro FREALLY_BUNDLED_PLUGIN FB_NAME FB_VERSION FB_INDEX
  StrCpy $FreallyClap "${FREALLY_PLUGINS_ROOT}\CLAP\${FB_NAME}.clap"
  StrCpy $FreallyVst3 "${FREALLY_PLUGINS_ROOT}\VST3\${FB_NAME}.vst3"
  StrCpy $FreallyVst3Binary "$FreallyVst3\Contents\x86_64-win\${FB_NAME}.vst3"
  ; ⚠ This plugin's record, named once for every read and write below.
  StrCpy $FreallyKey "${FREALLY_RECORD_KEY}\${FB_NAME}"
  ReadRegStr $FreallyVersion ${FREALLY_RECORD_ROOT} "$FreallyKey" "Version"
  ReadRegStr $FreallyRecorded ${FREALLY_RECORD_ROOT} "$FreallyKey" "Identity"

  ; ⛔⛔ A link anywhere in its way, first: before anything of it is opened.
  StrCpy $FreallyLinked ""
  !insertmacro FREALLY_LINK_CHECK "$FreallyClap"
  !insertmacro FREALLY_LINK_CHECK "$FreallyVst3"
  ${If} $FreallyLinked == ""
  ${AndIf} ${FileExists} "$FreallyVst3\*.*"
    StrCpy $FreallyWalk "$FreallyVst3"
    Call FreallyWalk
  ${EndIf}

  ${If} $FreallyLinked == "1"
    StrCpy $FreallyVerdict "keep-linked"
  ${ElseIf} ${FileExists} "$FreallyClap"
  ${OrIf} ${FileExists} "$FreallyVst3Binary"
    ${If} $FreallyVersion == ""
    ${OrIf} $FreallyRecorded == ""
      StrCpy $FreallyVerdict "keep-unknown"
    ${Else}
      ; ⚠ The record says which form it was written in: the MSI's, or ours.
      StrCpy $FreallyFrom $FreallyRecorded 4
      ${If} $FreallyFrom == "msi:"
        !insertmacro FREALLY_IDENTITY FREALLY_MSI_IDENTITY_OF
      ${Else}
        !insertmacro FREALLY_IDENTITY FREALLY_IDENTITY_OF
      ${EndIf}
      ${If} $FreallyRecorded != $FreallyIdentity
        StrCpy $FreallyVerdict "keep-changed"
      ${Else}
        ; ⚠ Tauri's own plugin, the one its template compares app versions with:
        ; 1 when this build is newer than the recorded one, 0 equal, -1 older.
        nsis_tauri_utils::SemverCompare "${FB_VERSION}" "$FreallyVersion"
        Pop $FreallyOrder
        ${If} $FreallyOrder == 1
          StrCpy $FreallyVerdict "upgrade"
        ${ElseIf} $FreallyOrder == 0
          StrCpy $FreallyVerdict "keep-same"
        ${Else}
          StrCpy $FreallyVerdict "keep-newer"
        ${EndIf}
      ${EndIf}
    ${EndIf}
  ${Else}
    StrCpy $FreallyVerdict "install"
  ${EndIf}

  ${If} $FreallyVerdict == "upgrade"
    StrCpy $FreallyBusy ""
    !insertmacro FREALLY_WRITABLE "$FreallyClap"
    !insertmacro FREALLY_WRITABLE "$FreallyVst3Binary"
    ${If} $FreallyBusy == "1"
      StrCpy $FreallyVerdict "keep-in-use"
    ${EndIf}
  ${EndIf}

  ${If} $FreallyVerdict == "install"
  ${OrIf} $FreallyVerdict == "upgrade"
    ; ⛔ The files the lock names, by name, then the bundle's folders deepest
    ; first, each only when empty — never a wildcard, never `/r` (see the
    ; header). On an install it clears what a removed copy left, and a hidden
    ; desktop.ini that `File` could not write over.
    !insertmacro FREALLY_BUNDLED_REMOVE_${FB_INDEX}
    ; ⛔ This build's notices and no other's (369.2, D-4): their folder is
    ; emptied of files — never through a link, which is taken away instead
    ; (`RMDir` on one removes the link, never what it points at).
    StrCpy $FreallyNotices "${FREALLY_NOTICES_ROOT}\${FB_NAME}"
    StrCpy $FreallyLinked ""
    !insertmacro FREALLY_LINK_CHECK "$FreallyNotices"
    ${If} $FreallyLinked == "1"
      RMDir "$FreallyNotices"
    ${Else}
      Delete "$FreallyNotices\*.*"
    ${EndIf}
    StrCpy $FreallyOutDir $OUTDIR
    SetOverwrite try
    ClearErrors
    !insertmacro FREALLY_BUNDLED_COPY_${FB_INDEX}
    ${If} ${Errors}
      StrCpy $FreallyVerdict "failed"
    ${EndIf}
    SetOverwrite lastused
    ${If} $FreallyOutDir != ""
      SetOutPath $FreallyOutDir
    ${EndIf}
    ${If} ${FileExists} "$FreallyVst3\desktop.ini"
      SetFileAttributes "$FreallyVst3\desktop.ini" HIDDEN|SYSTEM
    ${EndIf}
    !insertmacro FREALLY_IDENTITY FREALLY_IDENTITY_OF
    ${If} $FreallyVerdict == "failed"
      ; ⛔ Recorded as older than every build, with what is there now, so the
      ; next install sees its own half-written copy and finishes it.
      WriteRegStr ${FREALLY_RECORD_ROOT} "$FreallyKey" "Version" "0.0.0"
    ${Else}
      WriteRegStr ${FREALLY_RECORD_ROOT} "$FreallyKey" "Version" "${FB_VERSION}"
    ${EndIf}
    WriteRegStr ${FREALLY_RECORD_ROOT} "$FreallyKey" "Identity" "$FreallyIdentity"
    WriteRegStr ${FREALLY_RECORD_ROOT} "$FreallyKey" "InstalledBy" "${FREALLY_BY}"
  ${EndIf}

  DetailPrint "${FB_NAME} ${FB_VERSION}: $FreallyVerdict"
  !ifdef FREALLY_VERDICT_LOG
    ; ⚠ The test's window onto the verdict; the real installer has none.
    FileOpen $FreallyHandle "${FREALLY_VERDICT_LOG}" a
    FileSeek $FreallyHandle 0 END
    FileWrite $FreallyHandle "${FB_NAME}=$FreallyVerdict$\r$\n"
    FileClose $FreallyHandle
  !endif
!macroend

; ▶ Tauri's hook: after Wavelyne's own files, keys and shortcuts are in place.
; ⚠ The record is HKLM's 64-bit view, wherever the installer's own view stands.
;
; ⛔ Who put them down is named HERE, not at the top of this file (369.2,
; D-5): Tauri's `installer.nsi` `!include`s the hooks before it defines
; `VERSION`, so an `!ifdef VERSION` at the top was never true and every record
; said "Freally Wavelyne" with no version. A macro's body is read where it is
; inserted, and this one is inserted after `VERSION` is defined.
!macro NSIS_HOOK_POSTINSTALL
  !ifdef FREALLY_INSTALLED_BY
    !define FREALLY_BY "${FREALLY_INSTALLED_BY}"
  !else ifdef VERSION
    !define FREALLY_BY "Freally Wavelyne ${VERSION}"
  !else
    !define FREALLY_BY "Freally Wavelyne"
  !endif
  SetRegView 64
  !insertmacro FREALLY_BUNDLED_PLUGINS
  SetRegView lastused
  !undef FREALLY_BY
!macroend

!endif
