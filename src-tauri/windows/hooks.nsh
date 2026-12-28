; The app downloads newer yt-dlp copies next to itself, and the uninstaller only knows its own files.
!macro NSIS_HOOK_POSTUNINSTALL
  ${If} $UpdateMode <> 1
    RMDir /r "$INSTDIR\tools"
    RMDir "$INSTDIR"
  ${EndIf}
!macroend
