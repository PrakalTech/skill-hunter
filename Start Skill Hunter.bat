@echo off
cd /d "%~dp0"
title Skill Hunter
where python >nul 2>nul || (echo Python is needed. Get it from python.org & pause & exit /b)
python server.py --open
pause
