@echo off
title Musi-Co manual setup
cd /d "%~dp0"
echo.
echo   Musi-Co manual setup: Python 3.12 + all audio components.
echo   (Normally you don't need this: Musi-Co sets itself up when you open it.)
echo.
if exist ".venv" if not exist ".venv\pyvenv.cfg" (
  echo   Removing an incomplete Python environment...
  rmdir /s /q ".venv"
)
"%~dp0bin\uv.exe" sync --frozen --python 3.12 --extra full --color never
if errorlevel 1 (
  echo.
  echo   Setup did not finish. Close Musi-Co if it is open, check your internet, and run setup.cmd again.
  pause
  exit /b 1
)
echo.
echo   Done. Open Musi-Co from the Start menu.
pause
