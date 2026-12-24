; Installer of the Rust version, for this Windows user only, without administrator rights. It lives next to the older
; Musi-Co and changes nothing of it. Build: makensis -DVERSION=0.8.0 -DEXE=path\musico.exe -DOUT=path\setup.exe musico.nsi
Unicode true
!include "MUI2.nsh"
!include "LogicLib.nsh"
!define NAME "Musi-Co Rust"
!define UNINST "Software\Microsoft\Windows\CurrentVersion\Uninstall\${NAME}"
!define ICO "..\crates\app\assets\musico.ico"

Name "${NAME}"
OutFile "${OUT}"
InstallDir "$LOCALAPPDATA\Programs\${NAME}"
InstallDirRegKey HKCU "Software\${NAME}" "InstallDir"
RequestExecutionLevel user
SetCompressor /SOLID lzma
BrandingText "Musi-Co ${VERSION}"

!define MUI_ICON "${ICO}"
!define MUI_UNICON "${ICO}"
!define MUI_ABORTWARNING
!define MUI_WELCOMEPAGE_TITLE "Welcome to Musi-Co"
!define MUI_WELCOMEPAGE_TEXT "This is Musi-Co ${VERSION}, the new version written in Rust: one small program, with nothing else to download.$\r$\n$\r$\nIf you have an older Musi-Co, it stays as it is, and so do its songs. The new one shows them in its list and opens copies of them."
!define MUI_FINISHPAGE_RUN "$INSTDIR\Musi-Co.exe"
!define MUI_FINISHPAGE_RUN_TEXT "Open Musi-Co now"
!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_LICENSE "..\..\LICENSE"
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "English"

Section
  SetOutPath "$INSTDIR"
  File "/oname=Musi-Co.exe" "${EXE}"
  File "..\..\LICENSE"
  WriteUninstaller "$INSTDIR\Uninstall.exe"
  CreateShortcut "$SMPROGRAMS\${NAME}.lnk" "$INSTDIR\Musi-Co.exe"
  CreateShortcut "$DESKTOP\${NAME}.lnk" "$INSTDIR\Musi-Co.exe"
  ; offered under "Open with" for .musico files; the older Musi-Co keeps opening them by itself
  WriteRegStr HKCU "Software\Classes\MusiCoRust.Song" "" "Musi-Co song"
  WriteRegStr HKCU "Software\Classes\MusiCoRust.Song\DefaultIcon" "" "$INSTDIR\Musi-Co.exe,0"
  WriteRegStr HKCU "Software\Classes\MusiCoRust.Song\shell\open\command" "" '"$INSTDIR\Musi-Co.exe" "%1"'
  WriteRegStr HKCU "Software\Classes\.musico\OpenWithProgids" "MusiCoRust.Song" ""
  System::Call 'shell32::SHChangeNotify(i 0x08000000, i 0, p 0, p 0)'
  WriteRegStr HKCU "Software\${NAME}" "InstallDir" "$INSTDIR"
  ; no version here: Musi-Co updates itself, and Windows would go on showing the old one
  WriteRegStr HKCU "${UNINST}" "DisplayName" "${NAME}"
  WriteRegStr HKCU "${UNINST}" "Publisher" "Musi-Co contributors"
  WriteRegStr HKCU "${UNINST}" "DisplayIcon" "$INSTDIR\Musi-Co.exe"
  WriteRegStr HKCU "${UNINST}" "UninstallString" '"$INSTDIR\Uninstall.exe"'
  WriteRegStr HKCU "${UNINST}" "QuietUninstallString" '"$INSTDIR\Uninstall.exe" /S'
  WriteRegDWORD HKCU "${UNINST}" "NoModify" 1
  WriteRegDWORD HKCU "${UNINST}" "NoRepair" 1
SectionEnd

Section "Uninstall"
  ; songs, recordings and settings in %LOCALAPPDATA%\Musi-Co Rust are kept
  ClearErrors
  Delete "$INSTDIR\Musi-Co.exe"
  ${If} ${Errors}
    MessageBox MB_OK|MB_ICONEXCLAMATION "Musi-Co is still open. Close it, then uninstall it again." /SD IDOK
    Abort
  ${EndIf}
  Delete "$INSTDIR\Musi-Co.exe.new"
  Delete "$INSTDIR\Musi-Co.exe.old-*"
  Delete "$INSTDIR\LICENSE"
  Delete "$INSTDIR\Uninstall.exe"
  RMDir "$INSTDIR"
  Delete "$SMPROGRAMS\${NAME}.lnk"
  Delete "$DESKTOP\${NAME}.lnk"
  DeleteRegKey HKCU "${UNINST}"
  DeleteRegKey HKCU "Software\${NAME}"
  DeleteRegKey HKCU "Software\Classes\MusiCoRust.Song"
  DeleteRegValue HKCU "Software\Classes\.musico\OpenWithProgids" "MusiCoRust.Song"
  System::Call 'shell32::SHChangeNotify(i 0x08000000, i 0, p 0, p 0)'
SectionEnd
