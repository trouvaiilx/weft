; What Weft's Windows installer does beyond Tauri's own, which this file is included in.
; docs/06-implementation/Packaging.md says why.

!define WEFT_DOCUMENT "Weft.Document"

; The page about an older version that is installed offers to remove it first, and has that
; chosen. Installing over it is enough, so that is what is chosen here.
!define MUI_CUSTOMFUNCTION_GUIINIT ChooseInstallingOver

; The first hook that can use Tauri's own names.
!macro NSIS_HOOK_PREFINISHPAGE
  !define WEFT_CAPABILITIES "${MANUPRODUCTKEY}\Capabilities"

  Function ChooseInstallingOver
    ReadRegStr $0 SHCTX "${UNINSTKEY}" "DisplayVersion"
    ${If} $0 != ""
      nsis_tauri_utils::SemverCompare "${VERSION}" $0
      Pop $0
      ${If} $0 = 1
        StrCpy $ReinstallPageCheck 2
      ${EndIf}
    ${EndIf}
  FunctionEnd
!macroend

; Tauri's `fileAssociations` would take .weft over from whatever program has it, and show the
; app's own icon on the files. This offers Weft for them, and makes it the default only while
; there is none. What someone chose in Windows' settings always comes first.
!macro NSIS_HOOK_POSTINSTALL
  WriteRegStr SHCTX "Software\Classes\${WEFT_DOCUMENT}" "" "Weft document"
  WriteRegStr SHCTX "Software\Classes\${WEFT_DOCUMENT}\DefaultIcon" "" "$INSTDIR\document.ico"
  WriteRegStr SHCTX "Software\Classes\${WEFT_DOCUMENT}\shell\open\command" "" '"$INSTDIR\${MAINBINARYNAME}.exe" "%1"'
  WriteRegStr SHCTX "Software\Classes\.weft\OpenWithProgids" "${WEFT_DOCUMENT}" ""
  ReadRegStr $0 HKCR ".weft" ""
  ${If} $0 == ""
    WriteRegStr SHCTX "Software\Classes\.weft" "" "${WEFT_DOCUMENT}"
  ${EndIf}

  ; Lists Weft under Default apps in Windows' settings.
  WriteRegStr SHCTX "${WEFT_CAPABILITIES}" "ApplicationName" "${PRODUCTNAME}"
  WriteRegStr SHCTX "${WEFT_CAPABILITIES}" "ApplicationDescription" "Write and review structured documents together"
  WriteRegStr SHCTX "${WEFT_CAPABILITIES}\FileAssociations" ".weft" "${WEFT_DOCUMENT}"
  WriteRegStr SHCTX "Software\RegisteredApplications" "${PRODUCTNAME}" "${WEFT_CAPABILITIES}"
  !insertmacro UPDATEFILEASSOC
!macroend

!macro NSIS_HOOK_PREUNINSTALL
  ${If} $DeleteAppDataCheckboxState = 1
  ${AndIf} $PassiveMode <> 1
    MessageBox MB_YESNO|MB_ICONEXCLAMATION|MB_DEFBUTTON2 "$(deleteDocumentsQuestion)" /SD IDYES IDYES +2
    StrCpy $DeleteAppDataCheckboxState 0
  ${EndIf}
!macroend

; Takes away what is Weft's. Another copy of Weft, or another program that has .weft now, keeps
; what it has.
!macro NSIS_HOOK_POSTUNINSTALL
  ${If} $UpdateMode <> 1
    ReadRegStr $0 SHCTX "Software\Classes\${WEFT_DOCUMENT}\shell\open\command" ""
    ${If} $0 == '"$INSTDIR\${MAINBINARYNAME}.exe" "%1"'
      ReadRegStr $0 SHCTX "Software\Classes\.weft" ""
      ${If} $0 == "${WEFT_DOCUMENT}"
        DeleteRegValue SHCTX "Software\Classes\.weft" ""
      ${EndIf}
      DeleteRegValue SHCTX "Software\Classes\.weft\OpenWithProgids" "${WEFT_DOCUMENT}"
      DeleteRegKey /ifempty SHCTX "Software\Classes\.weft\OpenWithProgids"
      DeleteRegKey /ifempty SHCTX "Software\Classes\.weft"
      DeleteRegKey SHCTX "Software\Classes\${WEFT_DOCUMENT}"
      DeleteRegValue SHCTX "Software\RegisteredApplications" "${PRODUCTNAME}"
      DeleteRegKey SHCTX "${WEFT_CAPABILITIES}"
      !insertmacro UPDATEFILEASSOC
    ${EndIf}
  ${EndIf}
!macroend
