@echo off
rem Starts Musi-Co with a console window that shows errors. Use this if the normal shortcut does nothing.
cd /d "%~dp0"
".venv\Scripts\python.exe" -m musico.app
pause
