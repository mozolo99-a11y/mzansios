@echo off
setlocal
set "REPO=%~dp0"
if "%REPO:~-1%"=="\" set "REPO=%REPO:~0,-1%"
for /f "usebackq delims=" %%I in (`wsl.exe -d Ubuntu -- wslpath -u "%REPO%"`) do set "WREPO=%%I"
if not defined WREPO (
    echo Could not resolve the repository path in WSL2 Ubuntu.
    pause
    exit /b 1
)
wsl.exe -d Ubuntu -u root -- bash -lc "cd '%WREPO%' && bash scripts/vm/start-mzansi-vm.sh --stop"
echo.
pause
endlocal
