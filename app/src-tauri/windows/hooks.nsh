; HubDeck's additions to Tauri's NSIS installer (bundle > windows > nsis > installerHooks).

; HubDeck lists itself under Open with for .streamDeckPlugin and .streamDeckIconPack files at each
; start (src/assoc.rs);
; the uninstaller takes that out again, and the file's app only when it was HubDeck.
; An update runs the uninstaller too ($UpdateMode 1): the keys stay for the new version.
!macro NSIS_HOOK_POSTUNINSTALL
  ${If} $UpdateMode <> 1
    DeleteRegKey HKCU "Software\Classes\HubDeck.streamDeckPlugin"
    DeleteRegValue HKCU "Software\Classes\.streamDeckPlugin\OpenWithProgids" "HubDeck.streamDeckPlugin"
    ReadRegStr $0 HKCU "Software\Classes\.streamDeckPlugin" ""
    ${If} $0 == "HubDeck.streamDeckPlugin"
      DeleteRegValue HKCU "Software\Classes\.streamDeckPlugin" ""
    ${EndIf}
    DeleteRegKey HKCU "Software\Classes\HubDeck.streamDeckIconPack"
    DeleteRegValue HKCU "Software\Classes\.streamDeckIconPack\OpenWithProgids" "HubDeck.streamDeckIconPack"
    ReadRegStr $0 HKCU "Software\Classes\.streamDeckIconPack" ""
    ${If} $0 == "HubDeck.streamDeckIconPack"
      DeleteRegValue HKCU "Software\Classes\.streamDeckIconPack" ""
    ${EndIf}
  ${EndIf}
!macroend

; How to remove HubDeck without a window: without it `winget uninstall --silent` shows the uninstaller's and waits.
!macro NSIS_HOOK_POSTINSTALL
  Delete /REBOOTOK "$INSTDIR\hubdeck.old.exe"
  WriteRegStr SHCTX "${UNINSTKEY}" "QuietUninstallString" "$\"$INSTDIR\uninstall.exe$\" /S"
!macroend

; An install beside a working Claude Code: each of its steps starts hubdeck.exe for a moment (--claude-hook). Such a start in
; the middle of Tauri's CheckIfAppIsRunning ended the install with 2, or, worse, with 0 and the old program still there
; (scripts/installer-race: 2 and 4 of 8 tries). So the program steps aside first: nothing can start it any more, what runs is
; closed, and the new one is written to a free place.
!macro NSIS_HOOK_PREINSTALL
  Delete "$INSTDIR\hubdeck.old.exe"
  ClearErrors
  Rename "$INSTDIR\hubdeck.exe" "$INSTDIR\hubdeck.old.exe"
  ${IfNot} ${Errors}
    ; the hooks under way end by themselves
    Sleep 1200
    !insertmacro CheckIfAppIsRunning "$INSTDIR\hubdeck.old.exe" "HubDeck"
  ${EndIf}
!macroend

; Given up on the way (the user kept HubDeck running): the program is back in its place.
Function .onInstFailed
  ${IfNot} ${FileExists} "$INSTDIR\hubdeck.exe"
    Rename "$INSTDIR\hubdeck.old.exe" "$INSTDIR\hubdeck.exe"
  ${EndIf}
FunctionEnd
