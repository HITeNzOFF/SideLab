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
VIProductVersion "0.9.1.0"
VIAddVersionKey "ProductName" "SideLab"
VIAddVersionKey "FileDescription" "SideLab for Windows"
VIAddVersionKey "FileVersion" "0.9.1"
VIAddVersionKey "LegalCopyright" "Copyright 2026 HITeNzOFF"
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

!include "Win\COM.nsh"

!macro CheckLink Folder
  StrCpy $5 0
  !insertmacro ComHlpr_CreateInProcInstance ${CLSID_ShellLink} ${IID_IShellLink} r0 ""
  ${If} $0 P<> 0
    ${IUnknown::QueryInterface} $0 '("${IID_IPersistFile}",.r1)'
    ${If} $1 P<> 0
      ${IPersistFile::Load} $1 '("${Folder}\$4.lnk",0).r2'
      ${If} $2 = 0
        ${IShellLink::GetPath} $0 '(.r3,${NSIS_MAX_STRLEN},0,4).r2'
        ${If} $2 = 0
        ${AndIf} $3 == "$INSTDIR\SideLabUI.exe"
          ${IShellLink::GetArguments} $0 '(.r3,${NSIS_MAX_STRLEN}).r2'
          ${If} $2 = 0
          ${AndIf} $3 == ""
            StrCpy $5 1
          ${EndIf}
        ${EndIf}
      ${EndIf}
      ${IUnknown::Release} $1 ""
    ${EndIf}
    ${IUnknown::Release} $0 ""
  ${EndIf}
!macroend

!macro AddLink Folder Key
  ReadRegStr $4 HKCU "${APPKEY}" "${Key}"
  StrCmp $4 "SideLab (installed)" alt${Key}
  StrCpy $4 "SideLab"
  IfFileExists "${Folder}\$4.lnk" 0 create${Key}
  !insertmacro CheckLink "${Folder}"
  StrCmp $5 1 record${Key}
  alt${Key}:
  StrCpy $4 "SideLab (installed)"
  IfFileExists "${Folder}\$4.lnk" 0 create${Key}
  !insertmacro CheckLink "${Folder}"
  StrCmp $5 1 record${Key} done${Key}
  create${Key}:
  ClearErrors
  CreateShortcut "${Folder}\$4.lnk" "$INSTDIR\SideLabUI.exe"
  IfErrors done${Key}
  record${Key}:
  WriteRegStr HKCU "${APPKEY}" "${Key}" "$4"
  done${Key}:
!macroend

!macro RemoveLink Folder Key
  ReadRegStr $4 HKCU "${APPKEY}" "${Key}"
  StrCmp $4 "SideLab" +2
  StrCmp $4 "SideLab (installed)" 0 done${Key}
  IfFileExists "${Folder}\$4.lnk" 0 done${Key}
  !insertmacro CheckLink "${Folder}"
  StrCmp $5 1 0 done${Key}
  Delete "${Folder}\$4.lnk"
  done${Key}:
!macroend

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

Section "SideLab 0.9.1" core
  SectionIn RO
  !insertmacro CheckFiles
  SetOutPath "$INSTDIR"
  File "/oname=SideLab.exe" "target\release\sidelab.exe"
  File "target\release\SideLabUI.exe"
  File README.md
  File RUST.md
  File LICENSE
  File NOTICE
  File THIRD-PARTY-NOTICES.txt
  SetOutPath "$INSTDIR\assets"
  File "assets\sidelab.svg"
  File "assets\Phosphor-MIT.txt"
  File "assets\fonts\Onest-OFL.txt"
  File "assets\fonts\JetBrainsMono-OFL.txt"
  File "assets\banner.png"
  File "assets\home.png"
  File "assets\connect.png"
  File "assets\sessions.png"
  File "assets\demo.gif"
  File "assets\welcome.png"
  File "assets\studio.png"
  File "assets\settings.png"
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
  !insertmacro AddLink "$SMPROGRAMS" MenuName
  ; 0.5.0 did not store shortcut names. Remember its optional desktop link.
  ReadRegStr $0 HKCU "${APPKEY}" "DisplayVersion"
  ReadRegDWORD $1 HKCU "${APPKEY}" "DesktopLink"
  ${If} $0 == "0.5.0"
  ${AndIf} $1 == 1
    StrCpy $4 "SideLab"
    ${If} ${FileExists} "$DESKTOP\$4.lnk"
      !insertmacro CheckLink "$DESKTOP"
      ${If} $5 == 1
        WriteRegStr HKCU "${APPKEY}" "DesktopName" "$4"
      ${EndIf}
    ${EndIf}
  ${EndIf}
  WriteRegStr HKCU "${APPKEY}" "DisplayName" "SideLab"
  WriteRegStr HKCU "${APPKEY}" "DisplayVersion" "0.9.1"
  WriteRegStr HKCU "${APPKEY}" "InstallLocation" "$INSTDIR"
  WriteRegStr HKCU "${APPKEY}" "DisplayIcon" "$INSTDIR\SideLabUI.exe"
  WriteRegStr HKCU "${APPKEY}" "UninstallString" '$\"$INSTDIR\Uninstall.exe$\"'
  WriteRegStr HKCU "${APPKEY}" "URLInfoAbout" "https://github.com/HITeNzOFF/SideLab"
  WriteRegDWORD HKCU "${APPKEY}" "NoModify" 1
  WriteRegDWORD HKCU "${APPKEY}" "NoRepair" 1
SectionEnd

Section /o "$(DesktopLink)" shortcut
  !insertmacro AddLink "$DESKTOP" DesktopName
SectionEnd

Section "Uninstall"
  !insertmacro CheckFiles
  !insertmacro RemoveLink "$DESKTOP" DesktopName
  !insertmacro RemoveLink "$SMPROGRAMS" MenuName
  Delete "$INSTDIR\SideLab.exe"
  Delete "$INSTDIR\SideLabUI.exe"
  Delete "$INSTDIR\README.md"
  Delete "$INSTDIR\RUST.md"
  Delete "$INSTDIR\LICENSE"
  Delete "$INSTDIR\NOTICE"
  Delete "$INSTDIR\THIRD-PARTY-NOTICES.txt"
  Delete "$INSTDIR\assets\sidelab.svg"
  Delete "$INSTDIR\assets\Phosphor-MIT.txt"
  Delete "$INSTDIR\assets\Onest-OFL.txt"
  Delete "$INSTDIR\assets\JetBrainsMono-OFL.txt"
  Delete "$INSTDIR\assets\banner.png"
  Delete "$INSTDIR\assets\home.png"
  Delete "$INSTDIR\assets\connect.png"
  Delete "$INSTDIR\assets\sessions.png"
  Delete "$INSTDIR\assets\welcome.png"
  Delete "$INSTDIR\assets\demo.gif"
  Delete "$INSTDIR\assets\studio.png"
  Delete "$INSTDIR\assets\settings.png"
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
