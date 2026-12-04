; Always create the desktop shortcut on interactive installs too
; (Tauri already calls CreateOrUpdateDesktopShortcut for /S and /P).
!macro NSIS_HOOK_POSTINSTALL
  ${If} $PassiveMode <> 1
  ${AndIfNot} ${Silent}
    Call CreateOrUpdateDesktopShortcut
  ${EndIf}
!macroend

; Hide the redundant finish-page "Create desktop shortcut" checkbox since it is now created automatically.
!macro NSIS_HOOK_PREFINISHPAGE
  !undef MUI_FINISHPAGE_SHOWREADME
  !undef MUI_FINISHPAGE_SHOWREADME_TEXT
  !undef MUI_FINISHPAGE_SHOWREADME_FUNCTION
!macroend
