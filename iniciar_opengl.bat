@echo off
call "%~dp0iniciar.bat" --renderer=opengl %*
exit /b %ERRORLEVEL%
