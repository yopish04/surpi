@echo off
title Build eSurvey Desk
set "PATH=%USERPROFILE%\.cargo\bin;%PATH%"
cd /d "%~dp0"
echo Membangun eSurvey Desk (konsol drafter)...
cargo build --release > build-log.txt 2>&1
if errorlevel 1 (
  echo BUILD GAGAL. Rincian ada di build-log.txt
  pause
  exit /b 1
)
start "" "%~dp0target\release\esurvey-desk.exe"
