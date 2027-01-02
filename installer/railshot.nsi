; The installer of Railshot. Build it with:  makensis /DVERSION=0.1.0 /DSTAGE=folder /DOUT=file.exe railshot.nsi
;
; STAGE holds what is installed: railshot.exe, railshot-mcp.exe, railshot-start.exe, the licences and the folder examples.
; When a person opens the installer, it unpacks railshot-start.exe, which shows our own window, and waits for it. That
; window runs this same installer again with /S for the real work, and follows the steps in the file of /PROGRESS.
; Without the window, on a PC that can't show it, the plain pages below take over.

Unicode true
SetCompressor /SOLID lzma
; Only for the person who installs it, so Windows doesn't ask for an administrator, and updates go in by themselves.
RequestExecutionLevel user
!include "MUI2.nsh"
!include "FileFunc.nsh"
!include "LogicLib.nsh"

!define KEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\Railshot"

Name "Railshot"
OutFile "${OUT}"
InstallDir "$LOCALAPPDATA\Programs\Railshot"
InstallDirRegKey HKCU "Software\Railshot" "Path"
BrandingText "Railshot ${VERSION}"
VIProductVersion "${VERSION}.0"
VIAddVersionKey "ProductName" "Railshot"
VIAddVersionKey "FileDescription" "Railshot Setup"
VIAddVersionKey "FileVersion" "${VERSION}"
VIAddVersionKey "ProductVersion" "${VERSION}"
VIAddVersionKey "LegalCopyright" "The Railshot contributors"
!define MUI_ICON "..\assets\logo\railshot.ico"
!define MUI_UNICON "..\assets\logo\railshot.ico"
!define MUI_FINISHPAGE_RUN "$INSTDIR\railshot-start.exe"
!define MUI_FINISHPAGE_RUN_TEXT "Open Railshot"
!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "English"

Var Progress
Var StepNow
Var Before

; Lines such as 3|6|Copying the engine
!macro Step TOTAL WORDS
  DetailPrint "${WORDS}"
  ${If} $Progress != ""
    IntOp $StepNow $StepNow + 1
    FileOpen $R9 "$Progress" a
    FileSeek $R9 0 END
    FileWrite $R9 "$StepNow|${TOTAL}|${WORDS}$\r$\n"
    FileClose $R9
  ${EndIf}
!macroend

!macro Done
  ${If} $Progress != ""
    FileOpen $R9 "$Progress" a
    FileSeek $R9 0 END
    FileWrite $R9 "done$\r$\n"
    FileClose $R9
  ${EndIf}
!macroend

!macro Window MODE TARGET LAUNCH
  ${GetParameters} $R0
  WriteINIStr "$PLUGINSDIR\setup.ini" "setup" "mode" "${MODE}"
  WriteINIStr "$PLUGINSDIR\setup.ini" "setup" "version" "${VERSION}"
  WriteINIStr "$PLUGINSDIR\setup.ini" "setup" "installed" "$Before"
  WriteINIStr "$PLUGINSDIR\setup.ini" "setup" "installer" "${TARGET}"
  WriteINIStr "$PLUGINSDIR\setup.ini" "setup" "params" "$R0"
  WriteINIStr "$PLUGINSDIR\setup.ini" "setup" "progress" "$PLUGINSDIR\progress.txt"
  WriteINIStr "$PLUGINSDIR\setup.ini" "setup" "launch" "${LAUNCH}"
  StrCpy $R1 "failed"
  ExecWait '"$PLUGINSDIR\Railshot Setup.exe" --setup-ui "$PLUGINSDIR\setup.ini"' $R1
  ${If} $R1 == 0
    SetErrorLevel 0
    Quit
  ${EndIf}
!macroend

; A program that runs can't be written over, but it can get another name. Claude may be using railshot-mcp.exe right now.
; The start window deletes what is left the next time.
!macro Aside FILE
  Delete "$INSTDIR\${FILE}"
  ${If} ${FileExists} "$INSTDIR\${FILE}"
    System::Call 'kernel32::GetTickCount() i .R8'
    Rename "$INSTDIR\${FILE}" "$INSTDIR\${FILE}.$R8.old"
  ${EndIf}
  ClearErrors
!macroend

; Explorer then shows the right icon at once.
!macro FilesChanged
  System::Call 'shell32::SHChangeNotify(i 0x08000000, i 0, p 0, p 0)'
!macroend

Function .onInit
  ReadRegStr $Before HKCU "Software\Railshot" "Version"
  ${GetParameters} $R0
  ClearErrors
  ${GetOptions} $R0 "/PROGRESS=" $Progress
  ClearErrors
  StrCpy $StepNow 0
  ${IfNot} ${Silent}
    InitPluginsDir
    File "/oname=$PLUGINSDIR\Railshot Setup.exe" "${STAGE}\railshot-start.exe"
    !insertmacro Window "install" "$EXEPATH" "$INSTDIR\railshot-start.exe"
  ${EndIf}
FunctionEnd

Section "Railshot"
  !insertmacro Step 6 "Getting the folder ready"
  SetOutPath "$INSTDIR"
  Delete "$INSTDIR\*.old"
  !insertmacro Aside "railshot.exe"
  !insertmacro Aside "railshot-mcp.exe"
  !insertmacro Aside "railshot-start.exe"
  !insertmacro Step 6 "Copying the engine"
  File "${STAGE}\railshot.exe"
  !insertmacro Step 6 "Copying the tools for AI"
  File "${STAGE}\railshot-mcp.exe"
  File "${STAGE}\railshot-start.exe"
  File "${STAGE}\LICENSE-MIT.txt"
  File "${STAGE}\LICENSE-APACHE.txt"
  File "${STAGE}\Onest-OFL.txt"
  File "${STAGE}\Ajian-Motion-MIT.txt"
  !insertmacro Step 6 "Copying the example games"
  RMDir /r "$INSTDIR\examples"
  File /r "${STAGE}\examples"
  ${If} ${Errors}
    ; Better no new version than half of one.
    SetErrorLevel 3
    Abort "Some files could not be written"
  ${EndIf}
  !insertmacro Step 6 "Adding the shortcuts"
  CreateShortcut "$SMPROGRAMS\Railshot.lnk" "$INSTDIR\railshot-start.exe"
  ; Somebody who has thrown the one on the desktop away doesn't want it back with every update.
  ${If} $Before == ""
    CreateShortcut "$DESKTOP\Railshot.lnk" "$INSTDIR\railshot-start.exe"
  ${EndIf}
  ; A double click on a project opens it. Only for this person, as everything here.
  WriteRegStr HKCU "Software\Classes\Railshot.Project" "" "Railshot project"
  WriteRegStr HKCU "Software\Classes\Railshot.Project\DefaultIcon" "" "$INSTDIR\railshot-start.exe,0"
  WriteRegStr HKCU "Software\Classes\Railshot.Project\shell\open\command" "" '"$INSTDIR\railshot-start.exe" "%1"'
  WriteRegStr HKCU "Software\Classes\.railshot" "" "Railshot.Project"
  !insertmacro FilesChanged
  !insertmacro Step 6 "Adding the uninstaller"
  WriteUninstaller "$INSTDIR\Uninstall.exe"
  WriteRegStr HKCU "Software\Railshot" "Path" "$INSTDIR"
  WriteRegStr HKCU "Software\Railshot" "Version" "${VERSION}"
  WriteRegStr HKCU "${KEY}" "DisplayName" "Railshot"
  WriteRegStr HKCU "${KEY}" "DisplayVersion" "${VERSION}"
  WriteRegStr HKCU "${KEY}" "Publisher" "The Railshot contributors"
  WriteRegStr HKCU "${KEY}" "URLInfoAbout" "https://github.com/camwooloo/Railshot"
  WriteRegStr HKCU "${KEY}" "DisplayIcon" "$INSTDIR\railshot-start.exe"
  WriteRegStr HKCU "${KEY}" "InstallLocation" "$INSTDIR"
  WriteRegStr HKCU "${KEY}" "UninstallString" '"$INSTDIR\Uninstall.exe"'
  WriteRegStr HKCU "${KEY}" "QuietUninstallString" '"$INSTDIR\Uninstall.exe" /S'
  WriteRegDWORD HKCU "${KEY}" "NoModify" 1
  WriteRegDWORD HKCU "${KEY}" "NoRepair" 1
  ${GetSize} "$INSTDIR" "/S=0K" $0 $1 $2
  IntFmt $0 "0x%08X" $0
  WriteRegDWORD HKCU "${KEY}" "EstimatedSize" "$0"
  !insertmacro Done
SectionEnd

Function un.onInit
  StrCpy $Before ""
  ${GetParameters} $R0
  ClearErrors
  ${GetOptions} $R0 "/PROGRESS=" $Progress
  ClearErrors
  StrCpy $StepNow 0
  ; Not in the folder that is about to go.
  SetOutPath "$TEMP"
  ${IfNot} ${Silent}
  ${AndIf} ${FileExists} "$INSTDIR\railshot-start.exe"
    InitPluginsDir
    CopyFiles /SILENT "$INSTDIR\railshot-start.exe" "$PLUGINSDIR\Railshot Setup.exe"
    !insertmacro Window "uninstall" "$INSTDIR\Uninstall.exe" ""
  ${EndIf}
FunctionEnd

; Programs that still run move out of the folder, so it can go.
!macro Away FILE
  Delete "$INSTDIR\${FILE}"
  ${If} ${FileExists} "$INSTDIR\${FILE}"
    System::Call 'kernel32::GetTickCount() i .R8'
    Rename "$INSTDIR\${FILE}" "$TEMP\${FILE}.$R8.old"
  ${EndIf}
!macroend

Section "Uninstall"
  !insertmacro Step 4 "Closing Railshot"
  nsExec::Exec 'taskkill.exe /IM railshot-start.exe'
  Pop $0
  ; Asks the program to close, which asks the person about unsaved changes first. Engines of AI tools have no window to ask.
  nsExec::Exec 'taskkill.exe /IM railshot.exe'
  Pop $0
  Sleep 400
  !insertmacro Step 4 "Letting go of Claude"
  nsExec::Exec '"$INSTDIR\railshot-start.exe" --disconnect'
  Pop $0
  !insertmacro Step 4 "Taking the shortcuts away"
  Delete "$SMPROGRAMS\Railshot.lnk"
  Delete "$DESKTOP\Railshot.lnk"
  ; Only what is ours: another copy of Railshot may open projects by now.
  ReadRegStr $R0 HKCU "Software\Classes\Railshot.Project\shell\open\command" ""
  ${If} $R0 == '"$INSTDIR\railshot-start.exe" "%1"'
    DeleteRegKey HKCU "Software\Classes\Railshot.Project"
    ReadRegStr $R0 HKCU "Software\Classes\.railshot" ""
    ${If} $R0 == "Railshot.Project"
      DeleteRegValue HKCU "Software\Classes\.railshot" ""
      ; Programs that the person chose for these files by hand keep their place in it.
      DeleteRegKey /ifempty HKCU "Software\Classes\.railshot"
    ${EndIf}
    !insertmacro FilesChanged
  ${EndIf}
  !insertmacro Step 4 "Removing the files"
  !insertmacro Away "railshot.exe"
  !insertmacro Away "railshot-mcp.exe"
  !insertmacro Away "railshot-start.exe"
  ; Older ones that were running during an update.
  FindFirst $R6 $R7 "$INSTDIR\*.old"
  ${While} $R7 != ""
    !insertmacro Away "$R7"
    FindNext $R6 $R7
  ${EndWhile}
  FindClose $R6
  Delete "$INSTDIR\LICENSE-MIT.txt"
  Delete "$INSTDIR\LICENSE-APACHE.txt"
  Delete "$INSTDIR\Onest-OFL.txt"
  Delete "$INSTDIR\Ajian-Motion-MIT.txt"
  RMDir /r "$INSTDIR\examples"
  Delete "$INSTDIR\Uninstall.exe"
  ; Only if it is empty: nothing of the person's goes with it.
  RMDir "$INSTDIR"
  RMDir /r "$PROFILE\.railshot\update"
  DeleteRegKey HKCU "${KEY}"
  DeleteRegKey HKCU "Software\Railshot"
  !insertmacro Done
SectionEnd
