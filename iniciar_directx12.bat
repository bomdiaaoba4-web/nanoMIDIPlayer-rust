@echo off
call "%~dp0iniciar.bat" --renderer=dx12 %*
exit /b %ERRORLEVEL%
