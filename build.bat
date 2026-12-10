@echo off
setlocal
python "%~dp0tools\build-app.py" %*
exit /b %errorlevel%
