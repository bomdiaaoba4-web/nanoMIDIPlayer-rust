@echo off
call "%~dp0iniciar.bat" --renderer=dx11 %*
exit /b %ERRORLEVEL%
