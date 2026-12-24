@echo off
cd /d "%~dp0"
set "PATH=%USERPROFILE%\.cargo\bin;%PATH%"
echo Piffo DEMO - http://127.0.0.1:8787
cargo run --locked -p piffo
if errorlevel 1 pause
