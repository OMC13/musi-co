; Installer of Musi-Co, for this Windows user only, without administrator rights. It takes the place of the older Musi-Co
; (0.7 and before, in Python and JavaScript) and of the test versions "Musi-Co Rust". Songs and settings are never touched.
; Build: makensis -DVERSION=0.8.0 -DEXE=path\musico.exe -DOUT=path\setup.exe musico.nsi
Unicode true
!include "MUI2.nsh"
!include "LogicLib.nsh"
!include "FileFunc.nsh"
!define NAME "Musi-Co"
!define UNINST "Software\Microsoft\Windows\CurrentVersion\Uninstall\${NAME}"
!define TEST "Musi-Co Rust"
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
!define MUI_WELCOMEPAGE_TEXT "This is Musi-Co ${VERSION}, written in Rust: one small program, with nothing else to download.$\r$\n$\r$\nIf you have an older Musi-Co, this one takes its place. Your songs stay: they show in the project library, and open as copies.$\r$\n$\r$\nPlease close Musi-Co before you go on."
!define MUI_FINISHPAGE_RUN "$INSTDIR\Musi-Co.exe"
!define MUI_FINISHPAGE_RUN_TEXT "Open Musi-Co now"
!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_LICENSE "..\LICENSE"
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "English"

Var UPDATING

; Musi-Co 0.7 updates itself by starting this file with /UPDATE, or before 0.7.5 only from its downloads folder.
; Then nothing is asked: it works in the folder Musi-Co is in, and opens Musi-Co again.
Function .onInit
  StrCpy $UPDATING "0"
  ${GetParameters} $0
  ClearErrors
  ${GetOptions} $0 "/UPDATE" $1
  ${IfNot} ${Errors}
    StrCpy $UPDATING "1"
  ${EndIf}
  ${If} $EXEDIR == "$LOCALAPPDATA\Musi-Co\downloads"
    StrCpy $UPDATING "1"
  ${EndIf}
  ReadRegStr $2 HKCU "Software\${NAME}" "InstallDir"
  ${If} $UPDATING == "1"
  ${AndIf} $2 != ""
  ${AndIf} ${FileExists} "$2\Musi-Co.exe"
    StrCpy $INSTDIR $2
    SetSilent silent
  ${Else}
    StrCpy $UPDATING "0"
  ${EndIf}
FunctionEnd

Section
  ${If} $UPDATING == "1"
    Sleep 2500 ; let Musi-Co finish closing
  ${EndIf}
  ; the new program is written beside the old one, which goes only when the new one is there
  SetOutPath "$INSTDIR"
  ClearErrors
  File "/oname=Musi-Co.exe.new" "${EXE}"
  ${If} ${Errors}
    MessageBox MB_OK|MB_ICONSTOP "Musi-Co could not be written to $INSTDIR. Nothing was changed." /SD IDOK
    Abort
  ${EndIf}
  ${If} ${FileExists} "$INSTDIR\Musi-Co.exe"
    StrCpy $3 0
    ${Do}
      ClearErrors
      Delete "$INSTDIR\Musi-Co.exe"
      ${IfNot} ${Errors}
        ${ExitDo}
      ${EndIf}
      Sleep 500
      IntOp $3 $3 + 1
    ${LoopUntil} $3 >= 40
    ${If} ${FileExists} "$INSTDIR\Musi-Co.exe"
      Delete "$INSTDIR\Musi-Co.exe.new"
      MessageBox MB_OK|MB_ICONEXCLAMATION "Musi-Co is still open. Close it, then run this again. Nothing was changed." /SD IDOK
      Abort
    ${EndIf}
  ${EndIf}
  Rename "$INSTDIR\Musi-Co.exe.new" "$INSTDIR\Musi-Co.exe"
  File "..\LICENSE"
  File "musico-file.ico"

  ; the program files of the older Musi-Co. Its songs, sounds and models are in %LOCALAPPDATA%\Musi-Co and stay there
  ${If} ${FileExists} "$INSTDIR\musico\app.py"
    RMDir /r "$INSTDIR\musico"
    RMDir /r "$INSTDIR\.venv"
    Delete "$INSTDIR\bin\uv.exe"
    RMDir "$INSTDIR\bin"
    Delete "$INSTDIR\pyproject.toml"
    Delete "$INSTDIR\uv.lock"
    Delete "$INSTDIR\README.md"
    Delete "$INSTDIR\setup.cmd"
    Delete "$INSTDIR\components.log"
    Delete "$INSTDIR\Musi-Co (debug).cmd"
    Delete "$INSTDIR\.launcher-id"
  ${EndIf}

  ; a test version, "Musi-Co Rust", unless it is open. It kept its songs where this version keeps them
  ReadRegStr $4 HKCU "Software\${TEST}" "InstallDir"
  ${If} $4 != ""
  ${AndIf} $4 != $INSTDIR
    ClearErrors
    Delete "$4\Musi-Co.exe"
    ${IfNot} ${Errors}
      Delete "$4\Musi-Co.exe.new"
      Delete "$4\Musi-Co.exe.old-*"
      Delete "$4\LICENSE"
      Delete "$4\Uninstall.exe"
      RMDir "$4"
      Delete "$SMPROGRAMS\${TEST}.lnk"
      Delete "$DESKTOP\${TEST}.lnk"
      DeleteRegKey HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\${TEST}"
      DeleteRegKey HKCU "Software\${TEST}"
      DeleteRegKey HKCU "Software\Classes\MusiCoRust.Song"
      DeleteRegValue HKCU "Software\Classes\.musico\OpenWithProgids" "MusiCoRust.Song"
    ${EndIf}
  ${EndIf}

  WriteUninstaller "$INSTDIR\Uninstall.exe"
  CreateDirectory "$SMPROGRAMS\${NAME}"
  CreateShortcut "$SMPROGRAMS\${NAME}\${NAME}.lnk" "$INSTDIR\Musi-Co.exe"
  CreateShortcut "$SMPROGRAMS\${NAME}\Uninstall ${NAME}.lnk" "$INSTDIR\Uninstall.exe"
  ${If} $UPDATING == "0" ; an update keeps the desktop as the person left it
    CreateShortcut "$DESKTOP\${NAME}.lnk" "$INSTDIR\Musi-Co.exe"
  ${EndIf}

  ; .musico song files open in Musi-Co and show their own icon
  WriteRegStr HKCU "Software\Classes\.musico" "" "MusiCo.Song"
  WriteRegStr HKCU "Software\Classes\.musico" "Content Type" "application/x-musico"
  WriteRegStr HKCU "Software\Classes\MusiCo.Song" "" "Musi-Co song"
  WriteRegStr HKCU "Software\Classes\MusiCo.Song\DefaultIcon" "" "$INSTDIR\musico-file.ico"
  WriteRegStr HKCU "Software\Classes\MusiCo.Song\shell\open\command" "" '"$INSTDIR\Musi-Co.exe" "%1"'
  System::Call 'shell32::SHChangeNotify(i 0x08000000, i 0, p 0, p 0)'

  WriteRegStr HKCU "Software\${NAME}" "InstallDir" "$INSTDIR"
  ; no version here: Musi-Co updates itself, and Windows would go on showing the old one
  DeleteRegValue HKCU "${UNINST}" "DisplayVersion"
  WriteRegStr HKCU "${UNINST}" "DisplayName" "${NAME}"
  WriteRegStr HKCU "${UNINST}" "Publisher" "Musi-Co contributors"
  WriteRegStr HKCU "${UNINST}" "DisplayIcon" "$INSTDIR\Musi-Co.exe"
  WriteRegStr HKCU "${UNINST}" "UninstallString" '"$INSTDIR\Uninstall.exe"'
  WriteRegStr HKCU "${UNINST}" "QuietUninstallString" '"$INSTDIR\Uninstall.exe" /S'
  WriteRegDWORD HKCU "${UNINST}" "NoModify" 1
  WriteRegDWORD HKCU "${UNINST}" "NoRepair" 1
  ${If} $UPDATING == "1"
    Exec '"$INSTDIR\Musi-Co.exe"'
  ${EndIf}
SectionEnd

; an update that could not go on leaves the older Musi-Co whole: open it again
Function .onInstFailed
  ${If} $UPDATING == "1"
    Exec '"$INSTDIR\Musi-Co.exe"'
  ${EndIf}
FunctionEnd

Section "Uninstall"
  ; songs, recordings and settings (%LOCALAPPDATA%\Musi-Co Rust, and Musi-Co of the older version) are kept
  ClearErrors
  Delete "$INSTDIR\Musi-Co.exe"
  ${If} ${Errors}
    MessageBox MB_OK|MB_ICONEXCLAMATION "Musi-Co is still open. Close it, then uninstall it again." /SD IDOK
    Abort
  ${EndIf}
  Delete "$INSTDIR\Musi-Co.exe.new"
  Delete "$INSTDIR\Musi-Co.exe.old-*"
  Delete "$INSTDIR\LICENSE"
  Delete "$INSTDIR\musico-file.ico"
  Delete "$INSTDIR\Uninstall.exe"
  RMDir "$INSTDIR"
  Delete "$SMPROGRAMS\${NAME}\${NAME}.lnk"
  Delete "$SMPROGRAMS\${NAME}\Uninstall ${NAME}.lnk"
  RMDir "$SMPROGRAMS\${NAME}"
  Delete "$DESKTOP\${NAME}.lnk"
  DeleteRegKey HKCU "${UNINST}"
  DeleteRegKey HKCU "Software\${NAME}"
  ReadRegStr $0 HKCU "Software\Classes\.musico" ""
  ${If} $0 == "MusiCo.Song"
    DeleteRegKey HKCU "Software\Classes\.musico"
  ${EndIf}
  DeleteRegKey HKCU "Software\Classes\MusiCo.Song"
  System::Call 'shell32::SHChangeNotify(i 0x08000000, i 0, p 0, p 0)'
SectionEnd
