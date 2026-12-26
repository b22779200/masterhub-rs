@echo off
cd /d "%~dp0"
powershell -NoProfile -ExecutionPolicy Bypass -File scripts\start-masterhub.ps1 -Mode virtual -Port 17891 -Tray -AllowMultipleInstances
if errorlevel 1 pause
