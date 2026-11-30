; SPDX-License-Identifier: GPL-3.0-or-later
;
; The Windows installer of LightFXP, made with NSIS by
; `cargo xtask package windows`, which passes:
;   /DVERSION=...  the version of the workspace
;   /DBINARIES=... the folder with lightfxp-gui.exe and lightfxp.exe
;   /DSOURCE=...   the root of the sources (licence, icon)
;   /DOUTPUT=...   the installer to write
;
; It installs for the current user only, so it asks for no administrator
; rights. It is not signed: Windows will say so the first time it is run.

Unicode true
!include "MUI2.nsh"

Name "LightFXP"
OutFile "${OUTPUT}"
InstallDir "$LOCALAPPDATA\Programs\LightFXP"
InstallDirRegKey HKCU "Software\LightFXP" "InstallDir"
RequestExecutionLevel user
SetCompressor /SOLID lzma

VIProductVersion "${VERSION}.0"
VIAddVersionKey "ProductName" "LightFXP"
VIAddVersionKey "FileDescription" "LightFXP installer"
VIAddVersionKey "FileVersion" "${VERSION}"
VIAddVersionKey "ProductVersion" "${VERSION}"
VIAddVersionKey "LegalCopyright" "GPL-3.0-or-later"

!define MUI_ICON "${SOURCE}/assets/icon.ico"
!define MUI_UNICON "${SOURCE}/assets/icon.ico"
!define MUI_ABORTWARNING
!define MUI_FINISHPAGE_RUN "$INSTDIR\lightfxp-gui.exe"

!insertmacro MUI_PAGE_LICENSE "${SOURCE}/LICENSE"
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES

; The six languages of the program itself.
!insertmacro MUI_LANGUAGE "English"
!insertmacro MUI_LANGUAGE "Italian"
!insertmacro MUI_LANGUAGE "Spanish"
!insertmacro MUI_LANGUAGE "Russian"
!insertmacro MUI_LANGUAGE "German"
!insertmacro MUI_LANGUAGE "French"

!define UNINSTALL_KEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\LightFXP"

Section "LightFXP" SecMain
  SectionIn RO
  SetOutPath "$INSTDIR"
  File "${BINARIES}/lightfxp-gui.exe"
  File "${BINARIES}/lightfxp.exe"
  File "${SOURCE}/LICENSE"
  WriteUninstaller "$INSTDIR\uninstall.exe"

  CreateDirectory "$SMPROGRAMS\LightFXP"
  CreateShortcut "$SMPROGRAMS\LightFXP\LightFXP.lnk" "$INSTDIR\lightfxp-gui.exe"
  CreateShortcut "$SMPROGRAMS\LightFXP\Uninstall LightFXP.lnk" "$INSTDIR\uninstall.exe"

  WriteRegStr HKCU "Software\LightFXP" "InstallDir" "$INSTDIR"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "DisplayName" "LightFXP"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "DisplayVersion" "${VERSION}"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "Publisher" "LightFXP contributors"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "DisplayIcon" "$INSTDIR\lightfxp-gui.exe"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "InstallLocation" "$INSTDIR"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "UninstallString" '"$INSTDIR\uninstall.exe"'
  WriteRegStr HKCU "${UNINSTALL_KEY}" "QuietUninstallString" '"$INSTDIR\uninstall.exe" /S'
  WriteRegDWORD HKCU "${UNINSTALL_KEY}" "NoModify" 1
  WriteRegDWORD HKCU "${UNINSTALL_KEY}" "NoRepair" 1
SectionEnd

; What the program installed goes; what the person made with it stays:
; sites, settings and the vault live in %APPDATA%\LightFXP and are not
; touched by installing or removing the program.
Section "Uninstall"
  Delete "$INSTDIR\lightfxp-gui.exe"
  Delete "$INSTDIR\lightfxp.exe"
  Delete "$INSTDIR\LICENSE"
  Delete "$INSTDIR\uninstall.exe"
  RMDir "$INSTDIR"
  Delete "$SMPROGRAMS\LightFXP\LightFXP.lnk"
  Delete "$SMPROGRAMS\LightFXP\Uninstall LightFXP.lnk"
  RMDir "$SMPROGRAMS\LightFXP"
  DeleteRegKey HKCU "${UNINSTALL_KEY}"
  DeleteRegKey HKCU "Software\LightFXP"
SectionEnd
