; The installer: for the current user, no administrator rights, in Arabic and English.
; Build:  makensis -DVERSION=1.2.3 -DEXE=path\uni-snap.exe -DOUT=UniSnap_1.2.3_x64-setup.exe UniSnap.nsi
; Options: /S silent, /P progress only, /UPDATE keep shortcuts as they are, /R start the app at the end
Unicode true
ManifestDPIAware true
RequestExecutionLevel user
SetCompressor /SOLID lzma
Name "UniSnap"
OutFile "${OUT}"
InstallDir "$LOCALAPPDATA\UniSnap"
VIProductVersion "${VERSION}.0"
VIAddVersionKey "ProductName" "UniSnap"
VIAddVersionKey "FileDescription" "UniSnap setup"
VIAddVersionKey "FileVersion" "${VERSION}"
VIAddVersionKey "LegalCopyright" "UniToolApp"

!include MUI2.nsh
!include FileFunc.nsh
!include LogicLib.nsh
!define UNINSTALL "Software\Microsoft\Windows\CurrentVersion\Uninstall\UniSnap"
!define RUN "Software\Microsoft\Windows\CurrentVersion\Run"
!define MUI_ICON "..\app\assets\icon.ico"
!define MUI_UNICON "..\app\assets\icon.ico"
!define MUI_FINISHPAGE_RUN "$INSTDIR\uni-snap.exe"
Var Passive
Var Update
Var Restart

!define MUI_PAGE_CUSTOMFUNCTION_PRE SkipIfPassive
!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_INSTFILES
!define MUI_PAGE_CUSTOMFUNCTION_PRE SkipIfPassive
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "English"
!insertmacro MUI_LANGUAGE "Arabic"
LangString KeepSettings ${LANG_ENGLISH} "Also delete your UniSnap settings?"
LangString KeepSettings ${LANG_ARABIC} "هل تريد حذف إعدادات UniSnap أيضاً؟"

!macro ReadFlag name var
  ClearErrors
  ${GetOptions} $R0 "${name}" $R1
  StrCpy ${var} 1
  IfErrors 0 +2
    StrCpy ${var} 0
!macroend

Function .onInit
  ${GetParameters} $R0
  !insertmacro ReadFlag "/P" $Passive
  !insertmacro ReadFlag "/UPDATE" $Update
  !insertmacro ReadFlag "/R" $Restart
  ${If} $Passive = 0
  ${AndIfNot} ${Silent}
    !insertmacro MUI_LANGDLL_DISPLAY
  ${EndIf}
FunctionEnd

Function SkipIfPassive
  ${If} $Passive = 1
    Abort
  ${EndIf}
FunctionEnd

; Asks the running app to quit, then makes sure its file is free.
!macro CloseApp
  FindWindow $0 "UniSnapMain"
  ${If} $0 <> 0
    SendMessage $0 ${WM_CLOSE} 0 0 /TIMEOUT=3000
    Sleep 800
  ${EndIf}
  nsExec::Exec 'taskkill /F /IM uni-snap.exe'
  Pop $0
  Sleep 200
!macroend

Section
  !insertmacro CloseApp
  SetOutPath "$INSTDIR"
  File "/oname=uni-snap.exe" "${EXE}"
  File "/oname=licenses.txt" "..\LICENSES-THIRD-PARTY.txt"
  WriteUninstaller "$INSTDIR\uninstall.exe"
  ${If} $Update = 0
    CreateShortcut "$SMPROGRAMS\UniSnap.lnk" "$INSTDIR\uni-snap.exe"
  ${EndIf}
  ; Browser data of versions before 0.10, which are gone.
  RMDir /r "$LOCALAPPDATA\iq.unitoolapp.snap\EBWebView"

  WriteRegStr HKCU "${UNINSTALL}" "DisplayName" "UniSnap"
  WriteRegStr HKCU "${UNINSTALL}" "DisplayVersion" "${VERSION}"
  WriteRegStr HKCU "${UNINSTALL}" "DisplayIcon" "$INSTDIR\uni-snap.exe"
  WriteRegStr HKCU "${UNINSTALL}" "Publisher" "UniToolApp"
  WriteRegStr HKCU "${UNINSTALL}" "InstallLocation" "$INSTDIR"
  WriteRegStr HKCU "${UNINSTALL}" "UninstallString" '"$INSTDIR\uninstall.exe"'
  WriteRegStr HKCU "${UNINSTALL}" "QuietUninstallString" '"$INSTDIR\uninstall.exe" /S'
  WriteRegDWORD HKCU "${UNINSTALL}" "NoModify" 1
  WriteRegDWORD HKCU "${UNINSTALL}" "NoRepair" 1
  ${GetSize} "$INSTDIR" "/S=0K" $0 $1 $2
  WriteRegDWORD HKCU "${UNINSTALL}" "EstimatedSize" $0
SectionEnd

Function .onInstSuccess
  ${If} $Restart = 1
    Exec '"$INSTDIR\uni-snap.exe"'
  ${EndIf}
FunctionEnd

Section Uninstall
  !insertmacro CloseApp
  Delete "$INSTDIR\uni-snap.exe"
  Delete "$INSTDIR\licenses.txt"
  Delete "$INSTDIR\uninstall.exe"
  RMDir "$INSTDIR"
  Delete "$SMPROGRAMS\UniSnap.lnk"
  Delete "$DESKTOP\UniSnap.lnk"
  RMDir /r "$LOCALAPPDATA\iq.unitoolapp.snap"
  DeleteRegValue HKCU "${RUN}" "UniSnap"
  DeleteRegKey HKCU "${UNINSTALL}"
  MessageBox MB_YESNO|MB_ICONQUESTION "$(KeepSettings)" /SD IDNO IDNO +2
    RMDir /r "$APPDATA\iq.unitoolapp.snap"
SectionEnd
