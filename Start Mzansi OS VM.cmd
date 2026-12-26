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
echo Starting the Mzansi OS live VM in QEMU/KVM...
echo A WSLg window should open. If it does not, connect a VNC viewer to localhost:5905.
echo.
wsl.exe -d Ubuntu -u root -- bash -lc "cd '%WREPO%' && bash scripts/vm/start-mzansi-vm.sh --detach"
if errorlevel 1 (
    echo.
    echo Failed to start the VM. See the message above.
    pause
    exit /b 1
)
echo.
echo The VM continues running after this window closes.
timeout /t 3 /nobreak >nul
endlocal
