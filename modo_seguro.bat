@echo off
call "%~dp0iniciar.bat" --safe-mode --debug
exit /b %ERRORLEVEL%
