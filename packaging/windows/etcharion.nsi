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

!ifndef VERSION
  !define VERSION "0.0.1"
!endif
!ifndef FILE_VERSION
  !define FILE_VERSION "0.0.1"
!endif

!define APP "Etcharion"
!define PUBLISHER "Etcharion contributors"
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

VIProductVersion "${FILE_VERSION}.0"
VIAddVersionKey "ProductName" "${APP}"
VIAddVersionKey "ProductVersion" "${VERSION}"
VIAddVersionKey "FileDescription" "${APP} CAM/DFM workstation"
VIAddVersionKey "FileVersion" "${VERSION}"
VIAddVersionKey "LegalCopyright" "Copyright (C) 2026 Etcharion contributors. GPL-3.0-or-later."

!define MUI_ABORTWARNING
!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_LICENSE "..\..\dist\windows\staging\LICENSE"
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_INSTFILES
!define MUI_FINISHPAGE_RUN "$INSTDIR\Etcharion.exe"
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_LANGUAGE "English"

; An upgrade, not a second copy: the previous installation's own uninstaller
; removes exactly the files it wrote, and it is written to leave the settings in
; %APPDATA%\etcharion and the projects in Documents alone. Running it first also
; clears the shortcuts and the registry entry, so the sections below rebuild one
; installation instead of two.
Section "-Previous version"
  ReadRegStr $R0 HKCU "${REGAPP}" "InstallDir"
  StrCmp $R0 "" previous_done
  IfFileExists "$R0\uninstall.exe" 0 previous_done
  DetailPrint "Removing the previous installation in $R0"
  ExecWait '"$R0\uninstall.exe" /S _?=$R0'
  Delete "$R0\uninstall.exe"
  RMDir "$R0"
previous_done:
SectionEnd

Section "Etcharion" SecMain
  SectionIn RO
  SetOutPath "$INSTDIR"
  File /oname=Etcharion.exe "..\..\dist\windows\staging\Etcharion.exe"
  File /oname=README.txt "..\..\dist\windows\staging\README.txt"
  File /oname=LICENSE "..\..\dist\windows\staging\LICENSE"
  File /oname=THIRD-PARTY.md "..\..\dist\windows\staging\THIRD-PARTY.md"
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
SectionEnd

Section "Uninstall"
  Delete "$SMPROGRAMS\Etcharion.lnk"
  Delete "$DESKTOP\Etcharion.lnk"
  Delete "$INSTDIR\Etcharion.exe"
  Delete "$INSTDIR\README.txt"
  Delete "$INSTDIR\LICENSE"
  Delete "$INSTDIR\THIRD-PARTY.md"
  Delete "$INSTDIR\uninstall.exe"
  RMDir "$INSTDIR"

  DeleteRegKey HKCU "${REGKEY}"
  DeleteRegKey HKCU "${REGAPP}"
  ; Settings in %APPDATA%\etcharion are left alone on purpose.
SectionEnd
