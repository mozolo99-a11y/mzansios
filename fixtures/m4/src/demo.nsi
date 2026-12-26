; Mzansi OS M4 test installer fixture (NSIS, built in-project; no third-party payloads).
Unicode true
Name "Mzansi Demo App"
Caption "Mzansi Demo App Setup"
OutFile "${OUTFILE}"
InstallDir "$LOCALAPPDATA\MzansiDemo"
RequestExecutionLevel user
ShowInstDetails show
Page directory
Page instfiles

Section "Mzansi Demo App"
  SetOutPath "$INSTDIR"
  File "${PAYLOAD}"
  CreateDirectory "$SMPROGRAMS\Mzansi Demo"
  CreateShortCut "$SMPROGRAMS\Mzansi Demo\Mzansi Demo.lnk" "$INSTDIR\payload.txt"
  WriteUninstaller "$INSTDIR\uninstall.exe"
SectionEnd

Section "Uninstall"
  Delete "$INSTDIR\payload.txt"
  Delete "$INSTDIR\uninstall.exe"
  RMDir "$INSTDIR"
  Delete "$SMPROGRAMS\Mzansi Demo\Mzansi Demo.lnk"
  RMDir "$SMPROGRAMS\Mzansi Demo"
SectionEnd
