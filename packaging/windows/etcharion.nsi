; NSIS script for the Windows x64 installer.
;
; Build on Windows with NSIS 3.x installed:
;   makensis /DVERSION=<version> packaging\windows\etcharion.nsi
; or on the Linux host with the portable compiler under wine:
;   (cd packaging/windows && WINEDEBUG=-all wine .../makensis.exe /DVERSION=<version> etcharion.nsi)
;
; The payload is dist/windows/staging: Etcharion.exe, README.txt, LICENSE and
; THIRD-PARTY.md. Paths are
; relative to this script and use backslashes, so the same script compiles with
; a native makensis and with the portable one under wine. build.sh stages the
; payload and picks whichever compiler is available.

Unicode true
!include "MUI2.nsh"
!include "LogicLib.nsh"
!include "StrFunc.nsh"
${Using:StrFunc} StrStr

!ifndef VERSION
  !define VERSION "0.1.2-2812"
!endif
!ifndef FILE_VERSION
  !define FILE_VERSION "0.1.2.2812"
!endif

!define APP "Etcharion"
!define PUBLISHER "Etcharion"
!define REGKEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\Etcharion"
!define REGAPP "Software\Etcharion"

Name "${APP} ${VERSION}"
OutFile "..\..\dist\windows\${APP}-${VERSION}-x64-setup.exe"
InstallDir "$LOCALAPPDATA\Programs\Etcharion"
InstallDirRegKey HKCU "${REGAPP}" "InstallDir"
RequestExecutionLevel user
SetCompressor /SOLID lzma
BrandingText "${APP} ${VERSION}"

Icon "..\..\design\logo\icons\etcharion.ico"
UninstallIcon "..\..\design\logo\icons\etcharion.ico"

VIProductVersion "${FILE_VERSION}"
VIAddVersionKey "ProductName" "${APP}"
VIAddVersionKey "ProductVersion" "${VERSION}"
VIAddVersionKey "FileDescription" "${APP} CAM/DFM workstation"
VIAddVersionKey "FileVersion" "${VERSION}"
VIAddVersionKey "LegalCopyright" "Copyright (C) 2026 Etcharion. GPL-3.0-or-later."

!define MUI_ABORTWARNING
!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_LICENSE "..\..\dist\windows\staging\LICENSE"
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_INSTFILES
!define MUI_FINISHPAGE_RUN "$INSTDIR\Etcharion.exe"
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_LANGUAGE "English"

; An upgrade is a clean replacement, not a second copy. Stop a running copy
; first because Windows locks its executable, then remove every previous
; installation tree completely, together with its shortcuts and registry rows.
; Settings in %APPDATA%\etcharion stay for the compatibility pass after the new
; executable is unpacked: compatible settings are kept, incompatible or damaged
; ones are replaced by this build's defaults there. Projects in Documents are
; never touched.
Section "-Previous version"
  nsExec::ExecToStack 'tasklist /FI "IMAGENAME eq Etcharion.exe" /NH'
  Pop $0
  Pop $1
  ${StrStr} $2 $1 "Etcharion.exe"
  StrCmp $2 "" previous_inactive
    MessageBox MB_OKCANCEL|MB_ICONEXCLAMATION "Etcharion is running and will be closed before installing the new version. Continue?" IDOK previous_kill
    Abort
  previous_kill:
    nsExec::Exec 'taskkill /IM Etcharion.exe /F'
    Sleep 500
  previous_inactive:

  ReadRegStr $R0 HKCU "${REGAPP}" "InstallDir"
  ReadRegStr $R1 HKCU "${REGKEY}" "InstallLocation"
  StrCmp $R0 "" 0 previous_have_app_dir
    StrCpy $R0 "$LOCALAPPDATA\Programs\Etcharion"
  previous_have_app_dir:

  StrCmp $R0 "" previous_first_done
    DetailPrint "Removing the previous installation in $R0"
    IfFileExists "$R0\uninstall.exe" 0 previous_tree_first
      ExecWait '"$R0\uninstall.exe" /S _?=$R0'
      Sleep 300
    previous_tree_first:
    RMDir /r "$R0"
  previous_first_done:

  StrCmp $R1 "" previous_second_done
  StrCmp $R1 $R0 previous_second_done
    DetailPrint "Removing the previous installation in $R1"
    IfFileExists "$R1\uninstall.exe" 0 previous_tree_second
      ExecWait '"$R1\uninstall.exe" /S _?=$R1'
      Sleep 300
    previous_tree_second:
    RMDir /r "$R1"
  previous_second_done:

  Delete "$SMPROGRAMS\Etcharion.lnk"
  Delete "$DESKTOP\Etcharion.lnk"
  DeleteRegKey HKCU "Software\Classes\.etchio"
  DeleteRegKey HKCU "Software\Classes\Etcharion.Project"
  DeleteRegKey HKCU "${REGKEY}"
  DeleteRegKey HKCU "${REGAPP}"
SectionEnd

Section "Etcharion" SecMain
  SectionIn RO
  SetOutPath "$INSTDIR"
  File /oname=Etcharion.exe "..\..\dist\windows\staging\Etcharion.exe"
  File /oname=etcharion-update-check.exe "..\..\dist\windows\staging\etcharion-update-check.exe"
  File /oname=README.txt "..\..\dist\windows\staging\README.txt"
  File /oname=LICENSE "..\..\dist\windows\staging\LICENSE"
  File /oname=THIRD-PARTY.md "..\..\dist\windows\staging\THIRD-PARTY.md"
  ; Match the saved settings to this build: keep a compatible layout.json,
  ; overwrite an incompatible or damaged one (and stale previous copy) with
  ; the defaults this executable ships.
  DetailPrint "Checking saved settings against this version"
  ExecWait '"$INSTDIR\Etcharion.exe" settings-install' $0
  WriteUninstaller "$INSTDIR\uninstall.exe"

  CreateShortCut "$SMPROGRAMS\Etcharion.lnk" "$INSTDIR\Etcharion.exe" "" \
    "$INSTDIR\Etcharion.exe" 0 SW_SHOWNORMAL "" "Etcharion CAM/DFM workstation"
  CreateShortCut "$DESKTOP\Etcharion.lnk" "$INSTDIR\Etcharion.exe" "" \
    "$INSTDIR\Etcharion.exe" 0 SW_SHOWNORMAL "" "Etcharion CAM/DFM workstation"

  WriteRegStr HKCU "${REGAPP}" "InstallDir" "$INSTDIR"
  WriteRegStr HKCU "${REGKEY}" "DisplayName" "${APP} ${VERSION}"
  WriteRegStr HKCU "${REGKEY}" "DisplayVersion" "${VERSION}"
  WriteRegStr HKCU "${REGKEY}" "Publisher" "${PUBLISHER}"
  WriteRegStr HKCU "${REGKEY}" "InstallLocation" "$INSTDIR"
  WriteRegStr HKCU "${REGKEY}" "DisplayIcon" "$INSTDIR\Etcharion.exe,0"
  WriteRegStr HKCU "${REGKEY}" "UninstallString" '"$INSTDIR\uninstall.exe"'
  WriteRegDWORD HKCU "${REGKEY}" "NoModify" 1
  WriteRegDWORD HKCU "${REGKEY}" "NoRepair" 1

  ; Per-user .etchio association: double-clicking a project starts Etcharion
  ; with the archive path, which the executable opens like `view <path>`.
  WriteRegStr HKCU "Software\Classes\.etchio" "" "Etcharion.Project"
  WriteRegStr HKCU "Software\Classes\.etchio" "Content Type" "application/x-etcharion-project"
  WriteRegStr HKCU "Software\Classes\Etcharion.Project" "" "Etcharion project"
  WriteRegStr HKCU "Software\Classes\Etcharion.Project\DefaultIcon" "" "$INSTDIR\Etcharion.exe,0"
  WriteRegStr HKCU "Software\Classes\Etcharion.Project\shell\open\command" "" '"$INSTDIR\Etcharion.exe" "%1"'
  System::Call 'shell32::SHChangeNotify(i 0x08000000, i 0, i 0, i 0)'
SectionEnd

Section "Uninstall"
  Delete "$SMPROGRAMS\Etcharion.lnk"
  Delete "$DESKTOP\Etcharion.lnk"
  Delete "$INSTDIR\Etcharion.exe"
  Delete "$INSTDIR\etcharion-update-check.exe"
  Delete "$INSTDIR\README.txt"
  Delete "$INSTDIR\LICENSE"
  Delete "$INSTDIR\THIRD-PARTY.md"
  Delete "$INSTDIR\uninstall.exe"
  RMDir /r "$INSTDIR"

  DeleteRegKey HKCU "Software\Classes\.etchio"
  DeleteRegKey HKCU "Software\Classes\Etcharion.Project"
  System::Call 'shell32::SHChangeNotify(i 0x08000000, i 0, i 0, i 0)'
  DeleteRegKey HKCU "${REGKEY}"
  DeleteRegKey HKCU "${REGAPP}"
  ; Settings in %APPDATA%\etcharion are left alone on purpose; the installer of
  ; the next version checks them for compatibility.
SectionEnd
