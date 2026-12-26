; Mzansi OS M4 slow-installer fixture used to test cancellation and timeouts
; of the sandbox cgroup supervision (in-project, no third-party payloads).
Unicode true
Name "Mzansi Slow Fixture"
Caption "Mzansi Slow Fixture"
OutFile "${OUTFILE}"
InstallDir "$LOCALAPPDATA\MzansiSlow"
RequestExecutionLevel user
SilentInstall silent
ShowInstDetails nevershow

Section "Mzansi Slow Fixture"
  Sleep 60000
  SetOutPath "$INSTDIR"
  File "${APPSOURCE}\mzansi-demo-app.exe"
  WriteUninstaller "$INSTDIR\uninstall.exe"
SectionEnd

Section "Uninstall"
  Delete "$INSTDIR\mzansi-demo-app.exe"
  Delete "$INSTDIR\uninstall.exe"
  RMDir "$INSTDIR"
SectionEnd
