; GlassDock NSIS hooks (isolated from WinGlass / WinGloss / upstream Lucent).
; Never uninstalls, migrates, or modifies data or registry keys belonging to upstream applications.

!macro WAIT_FOR_GLASSDOCK_EXIT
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
    nsExec::Exec 'cmd /c tasklist /FI "IMAGENAME eq glassdock-guardian.exe" /NH | find /I "glassdock-guardian.exe"'
    Pop $R6
    ${If} $R6 != 0
      ${Break}
    ${EndIf}
    Sleep 250
    IntOp $R7 $R7 + 1
  ${LoopUntil} $R7 >= 20
!macroend

!macro NSIS_HOOK_PREINSTALL
  !insertmacro WAIT_FOR_GLASSDOCK_EXIT
!macroend

!macro NSIS_HOOK_PREUNINSTALL
  ; Gracefully close GlassDock first (and let Guardian restore taskbar if needed).
  !insertmacro WAIT_FOR_GLASSDOCK_EXIT
  ; Remove ONLY GlassDock's own Run entry (never touches other apps).
  DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "GlassDock"
!macroend
