; Up to 0.0.3 the program was called "CompGuru", so Windows takes the new one for another program.
; The old one goes before this one writes its files: its uninstaller gives `.cg` back to what it
; found, and run later it would take the projects away from us. Settings are not touched.
!macro NSIS_HOOK_PREINSTALL
  Push $R0
  Push $R1
  ReadRegStr $R0 HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\CompGuru" "InstallLocation"
  StrCpy $R1 $R0 1
  ${If} $R1 == '"'
    StrCpy $R0 $R0 -1 1
  ${EndIf}
  ${If} $R0 != ""
  ${AndIf} ${FileExists} "$R0\uninstall.exe"
    ; Silent, the old uninstaller would close a running program without a word.
    !insertmacro CheckIfAppIsRunning "$R0\${MAINBINARYNAME}.exe" "CompGuru"
    ; `_?=` makes NSIS wait for it; then it cannot delete itself.
    ExecWait '"$R0\uninstall.exe" /S _?=$R0'
    Delete "$R0\uninstall.exe"
    RMDir "$R0"
  ${EndIf}
  Pop $R1
  Pop $R0
!macroend
