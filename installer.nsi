Unicode true
RequestExecutionLevel user
!include "MUI2.nsh"
!include "x64.nsh"
!include "LogicLib.nsh"
Name "SideLab"
!ifdef SETUP_TEST
  !define APPKEY "Software\SideLabSetupTest-${SETUP_TEST}"
  !define MENU_DIR "$INSTDIR"
  !define DESKTOP_DIR "$INSTDIR\Desktop"
  OutFile "${SETUP_OUT}\SideLab-Test.exe"
  InstallDir "$EXEDIR\Тест SideLab"
!else
  !define MENU_DIR "$SMPROGRAMS"
  !define DESKTOP_DIR "$DESKTOP"
  !define APPKEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\SideLab"
  OutFile "target\release\SideLab-Setup.exe"
  InstallDir "$LOCALAPPDATA\Programs\SideLab"
!endif
InstallDirRegKey HKCU "${APPKEY}" "InstallLocation"
Icon "assets\sidelab.ico"
UninstallIcon "assets\sidelab.ico"
SetCompressor /SOLID lzma
VIProductVersion "1.0.0.0"
VIAddVersionKey "ProductName" "SideLab"
VIAddVersionKey "FileDescription" "SideLab for Windows"
VIAddVersionKey "FileVersion" "1.0.0"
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
LangString Busy ${LANG_ENGLISH} "Cannot access $R0. Close SideLab, its tray icon and MCP sessions, then try again."
LangString Busy ${LANG_RUSSIAN} "Нет доступа к $R0. Закройте SideLab, в том числе в трее, и сеансы MCP. Затем повторите попытку."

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
          ; TEMP can contain an 8.3 alias while the shell returns the long path.
          GetFullPathName $6 "$INSTDIR\SideLabUI.exe"
          GetFullPathName $7 "$3"
          ${If} $6 != ""
          ${AndIf} $6 == $7
            ${IShellLink::GetArguments} $0 '(.r3,${NSIS_MAX_STRLEN}).r2'
            ${If} $2 = 0
            ${AndIf} $3 == ""
              StrCpy $5 1
            ${EndIf}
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

!macro CheckFile FileName
  ${If} ${FileExists} "$INSTDIR\${FileName}"
    StrCpy $R0 "${FileName}"
    ClearErrors
    FileOpen $0 "$INSTDIR\${FileName}" a
    IfErrors locked
    FileClose $0
  ${EndIf}
!macroend

!macro CheckFiles
  !insertmacro CheckFile SideLab.exe
  !insertmacro CheckFile SideLabUI.exe
  !insertmacro CheckFile Uninstall.exe
  Goto ready
  locked:
  MessageBox MB_OK|MB_ICONEXCLAMATION "$(Busy)" /SD IDOK
  SetErrorLevel 1
  Abort
  ready:
  ClearErrors
!macroend

Section "SideLab 1.0.0" core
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
  File "assets\monitor-preview.png"
  File "assets\settings.png"
  SetOutPath "$INSTDIR\assets\readme"
  File "assets\readme\cover.svg"
  File "assets\readme\start.svg"
  File "assets\readme\setup.svg"
  File "assets\readme\portable.svg"
  File "assets\readme\demo.svg"
  File "assets\readme\studio.svg"
  File "assets\readme\mcp.svg"
  File "assets\readme\cli.svg"
  File "assets\readme\care.svg"
  File "assets\readme\end.svg"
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
  ${If} ${Errors}
    SetErrorLevel 1
    Abort
  ${EndIf}
  !insertmacro AddLink "${MENU_DIR}" MenuName
  ; 0.5.0 did not store shortcut names. Remember its optional desktop link.
  ReadRegStr $0 HKCU "${APPKEY}" "DisplayVersion"
  ReadRegDWORD $1 HKCU "${APPKEY}" "DesktopLink"
  ${If} $0 == "0.5.0"
  ${AndIf} $1 == 1
    StrCpy $4 "SideLab"
    ${If} ${FileExists} "${DESKTOP_DIR}\$4.lnk"
      !insertmacro CheckLink "${DESKTOP_DIR}"
      ${If} $5 == 1
        WriteRegStr HKCU "${APPKEY}" "DesktopName" "$4"
      ${EndIf}
    ${EndIf}
  ${EndIf}
  WriteRegStr HKCU "${APPKEY}" "DisplayName" "SideLab"
  WriteRegStr HKCU "${APPKEY}" "DisplayVersion" "1.0.0"
  WriteRegStr HKCU "${APPKEY}" "InstallLocation" "$INSTDIR"
  WriteRegStr HKCU "${APPKEY}" "DisplayIcon" "$INSTDIR\SideLabUI.exe"
  WriteRegStr HKCU "${APPKEY}" "UninstallString" '$\"$INSTDIR\Uninstall.exe$\"'
  WriteRegStr HKCU "${APPKEY}" "URLInfoAbout" "https://github.com/HITeNzOFF/SideLab"
  WriteRegDWORD HKCU "${APPKEY}" "NoModify" 1
  WriteRegDWORD HKCU "${APPKEY}" "NoRepair" 1
SectionEnd

Section /o "$(DesktopLink)" shortcut
  !insertmacro AddLink "${DESKTOP_DIR}" DesktopName
SectionEnd

Section "Uninstall"
  !insertmacro CheckFiles
  !insertmacro RemoveLink "${DESKTOP_DIR}" DesktopName
  !insertmacro RemoveLink "${MENU_DIR}" MenuName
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
  Delete "$INSTDIR\assets\monitor-preview.png"
  Delete "$INSTDIR\assets\settings.png"
  Delete "$INSTDIR\assets\readme\cover.svg"
  Delete "$INSTDIR\assets\readme\start.svg"
  Delete "$INSTDIR\assets\readme\setup.svg"
  Delete "$INSTDIR\assets\readme\portable.svg"
  Delete "$INSTDIR\assets\readme\demo.svg"
  Delete "$INSTDIR\assets\readme\studio.svg"
  Delete "$INSTDIR\assets\readme\mcp.svg"
  Delete "$INSTDIR\assets\readme\cli.svg"
  Delete "$INSTDIR\assets\readme\care.svg"
  Delete "$INSTDIR\assets\readme\end.svg"
  RMDir "$INSTDIR\assets\readme"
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
