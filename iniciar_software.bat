@echo off
call "%~dp0iniciar.bat" --renderer=dx11-warp %*
exit /b %ERRORLEVEL%
