; Musi-Co.exe: starts Musi-Co. On the very first start (or if the Python environment is broken)
; it shows a small window that downloads Python 3.12 and the core libraries, then opens the app.
Unicode true
!include "MUI2.nsh"
!include "LogicLib.nsh"
!include "FileFunc.nsh"
Name "Musi-Co"
Caption "Musi-Co - first start"
OutFile "..\build\Musi-Co.exe"
Icon "..\app\musico\assets\musico.ico"
RequestExecutionLevel user
ShowInstDetails show
!ifndef VERSION
!define VERSION "0.7.5"
!endif
BrandingText "Musi-Co ${VERSION}"
VIProductVersion "${VERSION}.0"
VIAddVersionKey "ProductName" "Musi-Co"
VIAddVersionKey "FileDescription" "Musi-Co music studio"
VIAddVersionKey "FileVersion" "${VERSION}"
VIAddVersionKey "LegalCopyright" "GPL-3.0"
!define MUI_ICON "..\app\musico\assets\musico.ico"
!define MUI_PAGE_HEADER_TEXT "Preparing Musi-Co"
!define MUI_PAGE_HEADER_SUBTEXT "First start only: downloading Python 3.12 and the core libraries (about 40 MB)."
!define MUI_INSTFILESPAGE_FINISHHEADER_TEXT "Musi-Co is ready"
!define MUI_INSTFILESPAGE_FINISHHEADER_SUBTEXT "Opening Musi-Co..."
!define MUI_INSTFILESPAGE_ABORTHEADER_TEXT "Setup did not finish"
!define MUI_INSTFILESPAGE_ABORTHEADER_SUBTEXT "Check your internet connection and open Musi-Co again."
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_LANGUAGE "English"

Var ARGS

Function .onInit
  ; a .musico file opened from Explorer arrives as an argument: pass it on to Musi-Co
  ${GetParameters} $ARGS
  ${If} ${FileExists} "$EXEDIR\.venv\pyvenv.cfg"
  ${AndIf} ${FileExists} "$EXEDIR\.venv\Scripts\pythonw.exe"
  ${AndIf} ${FileExists} "$EXEDIR\.venv\Lib\site-packages\uvicorn\__init__.py"
    SetOutPath "$EXEDIR"
    Exec '"$EXEDIR\.venv\Scripts\pythonw.exe" -m musico.app $ARGS'
    Abort
  ${EndIf}
FunctionEnd

Section
  SetOutPath "$EXEDIR"
  DetailPrint "Setting up Musi-Co. This happens only once."
  ${IfNot} ${FileExists} "$EXEDIR\bin\uv.exe"
    MessageBox MB_ICONSTOP "bin\uv.exe is missing. Please reinstall Musi-Co."
    Abort
  ${EndIf}
  ${If} ${FileExists} "$EXEDIR\.venv\*.*"
    DetailPrint "Removing an incomplete Python environment..."
    RMDir /r "$EXEDIR\.venv"
    RMDir "$EXEDIR\.venv"
    ; an empty leftover folder is fine for uv; only real files that are still locked are a problem
    ${If} ${FileExists} "$EXEDIR\.venv\Scripts\python.exe"
    ${OrIf} ${FileExists} "$EXEDIR\.venv\Scripts\pythonw.exe"
    ${OrIf} ${FileExists} "$EXEDIR\.venv\Lib\site-packages\*.py"
      MessageBox MB_ICONEXCLAMATION "The old Python environment is still in use. Close Musi-Co (or restart Windows), then open Musi-Co again."
      Abort
    ${EndIf}
  ${EndIf}
  nsExec::ExecToLog '"$EXEDIR\bin\uv.exe" sync --frozen --python 3.12 --color never --no-progress'
  Pop $0
  ${If} $0 != 0
    DetailPrint "uv finished with code $0"
    MessageBox MB_ICONEXCLAMATION "Musi-Co could not download Python. Check your internet connection and open Musi-Co again.$\r$\nDetails are in the window behind this message."
    Abort
  ${EndIf}
  DetailPrint "Starting Musi-Co..."
  Exec '"$EXEDIR\.venv\Scripts\pythonw.exe" -m musico.app $ARGS'
  SetAutoClose true
SectionEnd
