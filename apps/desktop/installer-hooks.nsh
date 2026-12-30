; apps/setup leaves a copy of itself beside the app, for removing it.
!macro NSIS_HOOK_PREUNINSTALL
  Delete "$INSTDIR\setup.exe"
!macroend
