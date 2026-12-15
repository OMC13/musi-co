; Musi-Co installer (per-user, no admin rights)
Unicode true
!include "MUI2.nsh"
!include "LogicLib.nsh"

!define APPNAME "Musi-Co"
!define VERSION "0.7.1"
!define PUBLISHER "Musi-Co contributors"
!define UNINSTKEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\Musi-Co"

Name "${APPNAME} ${VERSION}"
OutFile "..\dist\Musi-Co-Setup-${VERSION}.exe"
InstallDir "$LOCALAPPDATA\Programs\Musi-Co"
InstallDirRegKey HKCU "Software\Musi-Co" "InstallDir"
RequestExecutionLevel user
SetCompressor /SOLID lzma
BrandingText "Musi-Co ${VERSION}"

!define MUI_ICON "..\app\musico\assets\musico.ico"
!define MUI_UNICON "..\app\musico\assets\musico.ico"
!define MUI_ABORTWARNING
!define MUI_WELCOMEPAGE_TITLE "Welcome to Musi-Co"
!define MUI_WELCOMEPAGE_TEXT "Musi-Co is a free, open-source music studio: channel rack, playlist, piano roll and mixer, built-in instruments and effects, VST3 plugins, local AI music tools and a built-in MCP server.$\r$\n$\r$\nInstalling is quick. The first time you open Musi-Co it downloads Python (about 40 MB); the audio components can then be added from inside the app."
!define MUI_FINISHPAGE_RUN
!define MUI_FINISHPAGE_RUN_TEXT "Open Musi-Co now"
!define MUI_FINISHPAGE_RUN_FUNCTION LaunchApp

!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_LICENSE "..\app\LICENSE"
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "English"

Function LaunchApp
  Exec '"$INSTDIR\Musi-Co.exe"'
FunctionEnd

Section "Musi-Co" SecMain
  SectionIn RO
  SetOutPath "$INSTDIR"
  File "..\app\pyproject.toml"
  File "..\app\uv.lock"
  File "..\app\README.md"
  File "..\app\LICENSE"
  File "..\app\setup.cmd"
  File "..\app\Musi-Co (debug).cmd"
  File "..\build\Musi-Co.exe"
  SetOutPath "$INSTDIR\bin"
  File "..\build\uv.exe"
  RMDir /r "$INSTDIR\musico"
  ${If} ${FileExists} "$INSTDIR\.venv\Scripts\pythonw.exe"
  ${AndIfNot} ${FileExists} "$INSTDIR\.venv\pyvenv.cfg"
    RMDir /r "$INSTDIR\.venv"
  ${EndIf}
  SetOutPath "$INSTDIR\musico"
  File /r /x "__pycache__" "..\app\musico\*.*"
  SetOutPath "$INSTDIR"

  CreateDirectory "$SMPROGRAMS\Musi-Co"
  CreateShortcut "$SMPROGRAMS\Musi-Co\Musi-Co.lnk" "$INSTDIR\Musi-Co.exe" "" "$INSTDIR\Musi-Co.exe" 0
  CreateShortcut "$SMPROGRAMS\Musi-Co\Uninstall Musi-Co.lnk" "$INSTDIR\Uninstall.exe"
  CreateShortcut "$DESKTOP\Musi-Co.lnk" "$INSTDIR\Musi-Co.exe" "" "$INSTDIR\Musi-Co.exe" 0

  ; .musico song files open in Musi-Co and show their own icon (for this Windows user only)
  WriteRegStr HKCU "Software\Classes\.musico" "" "MusiCo.Song"
  WriteRegStr HKCU "Software\Classes\.musico" "Content Type" "application/x-musico"
  WriteRegStr HKCU "Software\Classes\MusiCo.Song" "" "Musi-Co song"
  WriteRegStr HKCU "Software\Classes\MusiCo.Song\DefaultIcon" "" "$INSTDIR\musico\assets\musico-file.ico"
  WriteRegStr HKCU "Software\Classes\MusiCo.Song\shell\open\command" "" '"$INSTDIR\Musi-Co.exe" "%1"'
  System::Call 'shell32::SHChangeNotify(i 0x08000000, i 0, p 0, p 0)'

  WriteRegStr HKCU "Software\Musi-Co" "InstallDir" "$INSTDIR"
  WriteRegStr HKCU "${UNINSTKEY}" "DisplayName" "${APPNAME}"
  WriteRegStr HKCU "${UNINSTKEY}" "DisplayVersion" "${VERSION}"
  WriteRegStr HKCU "${UNINSTKEY}" "Publisher" "${PUBLISHER}"
  WriteRegStr HKCU "${UNINSTKEY}" "DisplayIcon" "$INSTDIR\Musi-Co.exe"
  WriteRegStr HKCU "${UNINSTKEY}" "UninstallString" '"$INSTDIR\Uninstall.exe"'
  WriteRegDWORD HKCU "${UNINSTKEY}" "NoModify" 1
  WriteRegDWORD HKCU "${UNINSTKEY}" "NoRepair" 1
  WriteUninstaller "$INSTDIR\Uninstall.exe"
SectionEnd

Section "Uninstall"
  ; Songs, plugins and models in %LOCALAPPDATA%\Musi-Co are kept.
  RMDir /r "$INSTDIR\.venv"
  RMDir /r "$INSTDIR\musico"
  ${If} ${FileExists} "$INSTDIR\.venv\Scripts\pythonw.exe"
  ${AndIfNot} ${FileExists} "$INSTDIR\.venv\pyvenv.cfg"
    RMDir /r "$INSTDIR\.venv"
  ${EndIf}
  RMDir /r "$INSTDIR\bin"
  Delete "$INSTDIR\pyproject.toml"
  Delete "$INSTDIR\uv.lock"
  Delete "$INSTDIR\README.md"
  Delete "$INSTDIR\LICENSE"
  Delete "$INSTDIR\setup.cmd"
  Delete "$INSTDIR\components.log"
  Delete "$INSTDIR\Musi-Co (debug).cmd"
  Delete "$INSTDIR\Musi-Co.exe"
  Delete "$INSTDIR\Uninstall.exe"
  RMDir "$INSTDIR"
  Delete "$SMPROGRAMS\Musi-Co\Musi-Co.lnk"
  Delete "$SMPROGRAMS\Musi-Co\Uninstall Musi-Co.lnk"
  RMDir "$SMPROGRAMS\Musi-Co"
  Delete "$DESKTOP\Musi-Co.lnk"
  DeleteRegKey HKCU "${UNINSTKEY}"
  DeleteRegKey HKCU "Software\Musi-Co"
  ReadRegStr $0 HKCU "Software\Classes\.musico" ""
  ${If} $0 == "MusiCo.Song"
    DeleteRegKey HKCU "Software\Classes\.musico"
  ${EndIf}
  DeleteRegKey HKCU "Software\Classes\MusiCo.Song"
  System::Call 'shell32::SHChangeNotify(i 0x08000000, i 0, p 0, p 0)'
SectionEnd
