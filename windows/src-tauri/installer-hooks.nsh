; Tauri installer hooks (tauri.conf.json, bundle.windows.nsis.installerHooks).
;
; Cleans up Platocord's per-user Windows Run autostart entry on uninstall so no
; orphaned registry entry remains after removal.

!macro NSIS_HOOK_POSTUNINSTALL
  DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "Platocord"
!macroend
