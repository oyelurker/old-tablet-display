Unicode true
RequestExecutionLevel user
!include "LogicLib.nsh"
!include "x64.nsh"
!include "MUI2.nsh"
!ifdef TEST_BUILD
  !define NAME "Old Tablet Display Packaging Test"
  !define DIR "OldTabletDisplayPackagingTest"
!else
  !define NAME "Old Tablet Display"
  !define DIR "OldTabletDisplay"
!endif
!define EXE "tablet-display-desktop.exe"
!define KEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\${DIR}"
!define ROOT "$LOCALAPPDATA\Programs\${DIR}"
Name "${NAME}"
OutFile "candidate.exe"
InstallDir "${ROOT}"
Icon "app.ico"
SetCompressor /SOLID lzma
VIProductVersion "1.0.0.1"
VIAddVersionKey "ProductName" "${NAME}"
VIAddVersionKey "FileDescription" "Per-user setup"
VIAddVersionKey "FileVersion" "${VERSION}"
VIAddVersionKey "LegalCopyright" "Old Tablet Display contributors"
!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "English"

!macro prepare
  SetShellVarContext current
  SetRegView 64
  StrCpy $INSTDIR "${ROOT}"
  System::Call 'kernel32::OpenEventW(i 2, i 0, w "Local\OldTabletDisplay.Open.v1") p.r0'
  ${If} $0 != 0
    System::Call 'kernel32::CloseHandle(p r0)'
    MessageBox MB_OKCANCEL|MB_ICONQUESTION "Exit Old Tablet Display and stop streaming before continuing?" /SD IDCANCEL IDOK +2
    Abort
    System::Call 'kernel32::OpenEventW(i 2, i 0, w "Local\OldTabletDisplay.SetupExit.v1") p.r0'
    ${If} $0 != 0
      System::Call 'kernel32::SetEvent(p r0)'
      System::Call 'kernel32::CloseHandle(p r0)'
    ${EndIf}
    StrCpy $1 100
    waiting:
      Sleep 150
      System::Call 'kernel32::OpenEventW(i 2, i 0, w "Local\OldTabletDisplay.Open.v1") p.r0'
      ${If} $0 != 0
        System::Call 'kernel32::CloseHandle(p r0)'
        IntOp $1 $1 - 1
        IntCmp $1 0 busy busy waiting
      ${EndIf}
  ${EndIf}
  IfFileExists "$LOCALAPPDATA\old-tablet-display\pending-layout.bin" busy
  !include "check.nsh"
  Goto ready
  busy:
    MessageBox MB_OK|MB_ICONSTOP "Exit the app, restore pending displays and close programs using its bundled files. Retry setup. Shared ADB servers will not be stopped." /SD IDOK
    Abort
  ready:
!macroend

Function .onInit
  ${IfNot} ${RunningX64}
    Abort "Windows x64 required."
  ${EndIf}
FunctionEnd

Section
  !insertmacro prepare
  SetOutPath "$INSTDIR"
  File /r "payload\*"
  WriteUninstaller "$INSTDIR\Uninstall.exe"
  CreateShortcut "$SMPROGRAMS\${NAME}.lnk" "$INSTDIR\${EXE}"
  CreateShortcut "$DESKTOP\${NAME}.lnk" "$INSTDIR\${EXE}"
  WriteRegStr HKCU "${KEY}" "DisplayName" "${NAME}"
  WriteRegStr HKCU "${KEY}" "DisplayVersion" "${VERSION}"
  WriteRegStr HKCU "${KEY}" "DisplayIcon" "$INSTDIR\${EXE}"
  WriteRegStr HKCU "${KEY}" "UninstallString" '"$INSTDIR\Uninstall.exe"'
SectionEnd

Section "Uninstall"
  !insertmacro prepare
  !include "remove.nsh"
  Delete "$SMPROGRAMS\${NAME}.lnk"
  Delete "$DESKTOP\${NAME}.lnk"
  DeleteRegKey HKCU "${KEY}"
  !ifndef TEST_BUILD
    MessageBox MB_YESNO|MB_DEFBUTTON2 "Also remove preferences and local diagnostic logs?" /SD IDNO IDNO keep
    Delete "$LOCALAPPDATA\OldTabletDisplay\settings.toml"
    Delete "$LOCALAPPDATA\OldTabletDisplay\desktop.log"
    Delete "$LOCALAPPDATA\OldTabletDisplay\desktop.previous.log"
    RMDir "$LOCALAPPDATA\OldTabletDisplay"
    keep:
  !endif
  Delete "$INSTDIR\Uninstall.exe"
  RMDir "$INSTDIR"
SectionEnd
