@echo off
cd /d "%~dp0"
set "PATH=%USERPROFILE%\.cargo\bin;%PATH%"
if exist "target\ziglang\dlltool.exe" set "PATH=%CD%\target\ziglang;%PATH%"
cargo run --locked -p piffo
if errorlevel 1 pause
