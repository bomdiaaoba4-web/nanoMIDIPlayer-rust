@echo off
call "%~dp0iniciar.bat" --renderer=vulkan %*
exit /b %ERRORLEVEL%
