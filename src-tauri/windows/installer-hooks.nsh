; Lucent Safe Edition NSIS hooks (isolated from WinGlass / WinGloss / upstream Lucent).
; Never uninstalls, migrates, or modifies data or registry keys belonging to other applications.

!macro WAIT_FOR_LUCENT_SAFE_EXIT
  StrCpy $R7 0
  ${Do}
    nsExec::Exec 'cmd /c tasklist /FI "IMAGENAME eq ${MAINBINARYNAME}.exe" /NH | find /I "${MAINBINARYNAME}.exe"'
    Pop $R6
    ${If} $R6 != 0
      ${Break}
    ${EndIf}
    ${If} $R7 < 3
      ; Graceful WM_CLOSE so an open modal (Setup/Settings) closes first, then dock restores taskbar & exits.
      nsExec::Exec 'taskkill /IM "${MAINBINARYNAME}.exe"'
      Pop $R6
    ${EndIf}
    Sleep 500
    IntOp $R7 $R7 + 1
  ${LoopUntil} $R7 >= 20
  StrCpy $R7 0
  ${Do}
    nsExec::Exec 'cmd /c tasklist /FI "IMAGENAME eq lucent-safe-guardian.exe" /NH | find /I "lucent-safe-guardian.exe"'
    Pop $R6
    ${If} $R6 != 0
      ${Break}
    ${EndIf}
    Sleep 250
    IntOp $R7 $R7 + 1
  ${LoopUntil} $R7 >= 20
!macroend

!macro NSIS_HOOK_PREINSTALL
  !insertmacro WAIT_FOR_LUCENT_SAFE_EXIT
!macroend

!macro NSIS_HOOK_PREUNINSTALL
  ; Gracefully close Lucent Safe Edition first (and let Guardian restore taskbar if needed).
  !insertmacro WAIT_FOR_LUCENT_SAFE_EXIT
  ; Remove ONLY Lucent Safe Edition's own Run entry (never touches other apps).
  DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "LucentSafeEdition"
!macroend
