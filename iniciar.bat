@echo off
setlocal EnableExtensions
cd /d "%~dp0" || exit /b 1
title nanoMIDIPlayer - Inicializacao
set "EXE=%~dp0nanoMIDIPlayer.exe"
if not exist "%EXE%" (
    echo Executavel nao encontrado. Execute compilar.bat primeiro.
    pause
    exit /b 1
)
start "" /wait "%EXE%" %*
set "RC=%ERRORLEVEL%"
if not "%RC%"=="0" (
    echo.
    echo Falha na inicializacao: codigo %RC%.
    echo Log: %LOCALAPPDATA%\nanoMIDIPlayer\logs\startup.log
    echo Tente: iniciar_directx.bat ou iniciar_vulkan.bat
    echo Para diagnosticar configuracoes: modo_seguro.bat
    echo Se o log nao existir, verifique o Visual C++ Redistributable e os drivers de video.
    pause
)
exit /b %RC%
