; Extra steps for the setup file.

; AI tools keep the connector running, and Windows does not replace a running program.
; It does allow a new name, so the old one steps aside and is deleted later.
!macro SkillHunterMoveConnector
  Delete "$INSTDIR\connector-old-*.exe"
  ${If} ${FileExists} "$INSTDIR\skill-hunter-connector.exe"
    System::Call 'kernel32::GetTickCount()i.r9'
    ClearErrors
    Rename "$INSTDIR\skill-hunter-connector.exe" "$INSTDIR\connector-old-$9.exe"
    Delete /REBOOTOK "$INSTDIR\connector-old-$9.exe"
  ${EndIf}
!macroend

!macro NSIS_HOOK_PREINSTALL
  !insertmacro SkillHunterMoveConnector
!macroend

; Some apps give the programs they start a private copy of the AppData folder. A setup file opened
; from such an app installs into that copy, where neither the Start menu nor other tools can find it.
!macro NSIS_HOOK_POSTINSTALL
  nsExec::Exec '"$INSTDIR\skill-hunter-connector.exe" --check-place'
  Pop $0
  ${If} $0 == 3
    DetailPrint "This setup was opened from inside another app, so Windows cannot find the result."
    MessageBox MB_ICONEXCLAMATION|MB_OK "This setup was opened from inside another app, and that app keeps its files hidden from the rest of Windows.$\r$\n$\r$\nPlease open your Downloads folder and double-click the setup file there." /SD IDOK
    SetErrorLevel 3
  ${EndIf}
!macroend

; Removing the app also takes its entry out of the settings of every AI tool.
; Your library folder (Skill Hunter in your user folder) and your skills are never touched.
!macro NSIS_HOOK_PREUNINSTALL
  ${If} $UpdateMode <> 1
    nsExec::Exec '"$INSTDIR\skill-hunter-connector.exe" --disconnect-all'
    Pop $0
  ${EndIf}
  !insertmacro SkillHunterMoveConnector
!macroend
