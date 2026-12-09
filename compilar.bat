@echo off
setlocal EnableExtensions
cd /d "%~dp0" || exit /b 1
title nanoMIDIPlayer - Compilacao
if /i "%~1"=="--run" (
    powershell.exe -NoProfile -ExecutionPolicy Bypass -File "%~dp0scripts\build.ps1" -Run
) else (
    powershell.exe -NoProfile -ExecutionPolicy Bypass -File "%~dp0scripts\build.ps1"
)
set "RC=%ERRORLEVEL%"
if not "%RC%"=="0" (
    echo.
    echo Falha na compilacao. Consulte compilacao.log.
) else (
    echo.
    echo Compilacao concluida. Abra iniciar.bat.
)
pause
exit /b %RC%
