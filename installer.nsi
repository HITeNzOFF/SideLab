Unicode true
RequestExecutionLevel user
!include "MUI2.nsh"
!include "x64.nsh"
!include "LogicLib.nsh"
!define APPKEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\SideLab"
Name "SideLab"
OutFile "target\release\SideLab-Setup.exe"
InstallDir "$LOCALAPPDATA\Programs\SideLab"
InstallDirRegKey HKCU "${APPKEY}" "InstallLocation"
Icon "assets\sidelab.ico"
UninstallIcon "assets\sidelab.ico"
SetCompressor /SOLID lzma
VIProductVersion "0.5.0.0"
VIAddVersionKey "ProductName" "SideLab"
VIAddVersionKey "FileDescription" "SideLab for Windows"
VIAddVersionKey "FileVersion" "0.5.0"
VIAddVersionKey "LegalCopyright" "SideLab contributors"
!define MUI_ICON "assets\sidelab.ico"
!define MUI_UNICON "assets\sidelab.ico"
!define MUI_FINISHPAGE_RUN "$INSTDIR\SideLabUI.exe"
!define MUI_ABORTWARNING
!insertmacro MUI_PAGE_COMPONENTS
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "English"
!insertmacro MUI_LANGUAGE "Russian"
LangString DesktopLink ${LANG_ENGLISH} "Desktop shortcut"
LangString DesktopLink ${LANG_RUSSIAN} "Ярлык на рабочем столе"
LangString Busy ${LANG_ENGLISH} "Close SideLab and its MCP sessions, then try again."
LangString Busy ${LANG_RUSSIAN} "Закройте SideLab и его сеансы MCP и повторите попытку."

Function .onInit
  ${IfNot} ${RunningX64}
    MessageBox MB_OK "SideLab requires Windows x64." /SD IDOK
    Abort
  ${EndIf}
  IfSilent skiplang
  !insertmacro MUI_LANGDLL_DISPLAY
  skiplang:
FunctionEnd

!macro CheckFiles
  ClearErrors
  IfFileExists "$INSTDIR\SideLab.exe" 0 +4
  FileOpen $0 "$INSTDIR\SideLab.exe" a
  IfErrors locked
  FileClose $0
  Goto ready
  locked:
  MessageBox MB_OK|MB_ICONEXCLAMATION "$(Busy)" /SD IDOK
  Abort
  ready:
!macroend

Section "SideLab 0.5.0" core
  SectionIn RO
  !insertmacro CheckFiles
  SetOutPath "$INSTDIR"
  File "/oname=SideLab.exe" "target\release\sidelab.exe"
  File "target\release\SideLabUI.exe"
  File README.md
  File RUST.md
  SetOutPath "$INSTDIR\assets"
  File "assets\sidelab.svg"
  File "assets\welcome.png"
  File "assets\demo.gif"
  SetOutPath "$INSTDIR\outputs\lab"
  File "outputs\lab\*.md"
  SetOutPath "$INSTDIR\outputs\lab\agents"
  File "outputs\lab\agents\openai.yaml"
  SetOutPath "$INSTDIR"
  SetOutPath "$INSTDIR\bridge"
  File "bridge\README.md"
  SetOutPath "$INSTDIR"
  IfFileExists "$INSTDIR\work\welcome-language" langdone
  CreateDirectory "$INSTDIR\work"
  FileOpen $0 "$INSTDIR\work\welcome-language" w
  ${If} $LANGUAGE == ${LANG_RUSSIAN}
    FileWrite $0 "ru"
  ${Else}
    FileWrite $0 "en"
  ${EndIf}
  FileClose $0
  langdone:
  WriteUninstaller "$INSTDIR\Uninstall.exe"
  CreateShortcut "$SMPROGRAMS\SideLab.lnk" "$INSTDIR\SideLabUI.exe"
  WriteRegStr HKCU "${APPKEY}" "DisplayName" "SideLab"
  WriteRegStr HKCU "${APPKEY}" "DisplayVersion" "0.5.0"
  WriteRegStr HKCU "${APPKEY}" "InstallLocation" "$INSTDIR"
  WriteRegStr HKCU "${APPKEY}" "DisplayIcon" "$INSTDIR\SideLabUI.exe"
  WriteRegStr HKCU "${APPKEY}" "UninstallString" '$\"$INSTDIR\Uninstall.exe$\"'
  WriteRegStr HKCU "${APPKEY}" "URLInfoAbout" "https://github.com/HITeNzOFF/SideLab"
  WriteRegDWORD HKCU "${APPKEY}" "NoModify" 1
  WriteRegDWORD HKCU "${APPKEY}" "NoRepair" 1
SectionEnd

Section /o "$(DesktopLink)" shortcut
  CreateShortcut "$DESKTOP\SideLab.lnk" "$INSTDIR\SideLabUI.exe"
  WriteRegDWORD HKCU "${APPKEY}" "DesktopLink" 1
SectionEnd

Section "Uninstall"
  !insertmacro CheckFiles
  ReadRegDWORD $0 HKCU "${APPKEY}" "DesktopLink"
  StrCmp $0 1 0 +2
  Delete "$DESKTOP\SideLab.lnk"
  Delete "$SMPROGRAMS\SideLab.lnk"
  Delete "$INSTDIR\SideLab.exe"
  Delete "$INSTDIR\SideLabUI.exe"
  Delete "$INSTDIR\README.md"
  Delete "$INSTDIR\RUST.md"
  Delete "$INSTDIR\assets\sidelab.svg"
  Delete "$INSTDIR\assets\welcome.png"
  Delete "$INSTDIR\assets\demo.gif"
  RMDir "$INSTDIR\assets"
  Delete "$INSTDIR\outputs\lab\SKILL.md"
  Delete "$INSTDIR\outputs\lab\windows.md"
  Delete "$INSTDIR\outputs\lab\guest.md"
  Delete "$INSTDIR\outputs\lab\panel.md"
  Delete "$INSTDIR\outputs\lab\mods.md"
  Delete "$INSTDIR\outputs\lab\agents\openai.yaml"
  RMDir "$INSTDIR\outputs\lab\agents"
  RMDir "$INSTDIR\outputs\lab"
  RMDir "$INSTDIR\outputs"
  Delete "$INSTDIR\bridge\README.md"
  RMDir "$INSTDIR\bridge"
  Delete "$INSTDIR\Uninstall.exe"
  RMDir "$INSTDIR"
  DeleteRegKey HKCU "${APPKEY}"
SectionEnd
