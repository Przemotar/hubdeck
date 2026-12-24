; A stand-in for Tauri's installer: its own check for a running program and our hooks.nsh round a dummy file (race.py).
Unicode true
!addplugindir "${PLUGINS}"
!include LogicLib.nsh
!include FileFunc.nsh
!include x64.nsh
!include "Win\RestartManager.nsh"
!include utils.nsh
Name "race"
OutFile "${KIND}.exe"
InstallDir "$EXEDIR\app"
RequestExecutionLevel user
Var PassiveMode
LangString appRunning 1033 "running"
LangString appRunningOkKill 1033 "kill?"
LangString failedToKillApp 1033 "failed"
!define MAINBINARYNAME hubdeck
!define PRODUCTNAME HubDeck
!ifdef FIXED
!define UNINSTKEY "Software\HubDeckInstallerRace"
!define SHCTX_ HKCU
!define UpdateMode 0
!include "${HOOKS}"
!endif
Section Install
  SetOutPath $INSTDIR
  !ifmacrodef NSIS_HOOK_PREINSTALL
    !insertmacro NSIS_HOOK_PREINSTALL
  !endif
  !insertmacro CheckIfAppIsRunning "$INSTDIR\${MAINBINARYNAME}.exe" "${PRODUCTNAME}"
  File "/oname=hubdeck.exe" "new.exe"
  !ifmacrodef NSIS_HOOK_POSTINSTALL
    !insertmacro NSIS_HOOK_POSTINSTALL
  !endif
SectionEnd
