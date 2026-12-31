; TaskDock Windows Per-User Installer (NSIS v3)
; Compatible with $LOCALAPPDATA\tauri\NSIS\makensis.exe and standard NSIS v3.
;
; Build example:
;   makensis /V2 -DAPP_VERSION=0.4.1 -DOUT_FILE="..\dist-release\v0.4.1\TaskDock_0.4.1_x64-setup.exe" installer.nsi

Unicode True
SetCompressor /SOLID lzma

!include "MUI2.nsh"
!include "FileFunc.nsh"
!include "LogicLib.nsh"

; ---------------------------------------------------------------------------
; Build-time defines (can be overridden via -D flags)
; ---------------------------------------------------------------------------
!ifndef APP_VERSION
  !define APP_VERSION "0.4.1"
!endif

!ifndef REPO_ROOT
  !define REPO_ROOT ".."
!endif

!ifndef BIN_DIR
  !define BIN_DIR "${REPO_ROOT}\target\release"
!endif

!ifndef OUT_FILE
  !define OUT_FILE "${REPO_ROOT}\dist-release\v${APP_VERSION}\TaskDock_${APP_VERSION}_x64-setup.exe"
!endif

!define APP_NAME "TaskDock"
!define APP_PUBLISHER "TaskDock Contributors"
!define APP_URL "https://github.com/Aleian-Cao/TaskDock"
!define APP_EXE "TaskDock.exe"
!define CLI_EXE "taskdock-cli.exe"
!define UNINSTALL_REG_KEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\TaskDock"
!define SM_FOLDER "$SMPROGRAMS\TaskDock"
!define WEBVIEW2_GUID "{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}"

; ---------------------------------------------------------------------------
; Installer metadata & per-user privilege level (zero UAC admin prompt)
; ---------------------------------------------------------------------------
Name "${APP_NAME} ${APP_VERSION}"
OutFile "${OUT_FILE}"
RequestExecutionLevel user
InstallDir "$LOCALAPPDATA\Programs\TaskDock"
InstallDirRegKey HKCU "${UNINSTALL_REG_KEY}" "InstallLocation"
BrandingText "${APP_NAME} v${APP_VERSION}"
ShowInstDetails show
ShowUnInstDetails show

VIProductVersion "${APP_VERSION}.0"
VIAddVersionKey "ProductName" "${APP_NAME}"
VIAddVersionKey "FileDescription" "${APP_NAME} Setup"
VIAddVersionKey "CompanyName" "${APP_PUBLISHER}"
VIAddVersionKey "FileVersion" "${APP_VERSION}"
VIAddVersionKey "ProductVersion" "${APP_VERSION}"
VIAddVersionKey "LegalCopyright" "MIT License - ${APP_PUBLISHER}"

; ---------------------------------------------------------------------------
; Modern UI 2 configuration
; ---------------------------------------------------------------------------
!define MUI_ABORTWARNING
!define MUI_ICON "${REPO_ROOT}\src-tauri\icons\icon.ico"
!define MUI_UNICON "${REPO_ROOT}\src-tauri\icons\icon.ico"

!define MUI_FINISHPAGE_RUN "$INSTDIR\${APP_EXE}"
!define MUI_FINISHPAGE_RUN_TEXT "Launch ${APP_NAME}"

!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_LICENSE "${REPO_ROOT}\LICENSE"
!insertmacro MUI_PAGE_COMPONENTS
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH

!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_UNPAGE_FINISH

!insertmacro MUI_LANGUAGE "English"

; ---------------------------------------------------------------------------
; Helper: Non-blocking WebView2 Runtime presence check
; ---------------------------------------------------------------------------
Function .onInit
  SetShellVarContext current

  ; Check HKCU and HKLM (32/64-bit) for Edge WebView2 Evergreen Runtime
  ReadRegStr $0 HKCU "SOFTWARE\Microsoft\EdgeUpdate\Clients\${WEBVIEW2_GUID}" "pv"
  ${If} $0 == ""
    ReadRegStr $0 HKLM "SOFTWARE\WOW6432Node\Microsoft\EdgeUpdate\Clients\${WEBVIEW2_GUID}" "pv"
  ${EndIf}
  ${If} $0 == ""
    ReadRegStr $0 HKLM "SOFTWARE\Microsoft\EdgeUpdate\Clients\${WEBVIEW2_GUID}" "pv"
  ${EndIf}

  ${If} $0 == ""
    IfSilent +2 0
      MessageBox MB_ICONINFORMATION|MB_OK "Microsoft Edge WebView2 Runtime was not detected.$\r$\n$\r$\nWindows 11 includes WebView2 by default. If ${APP_NAME} does not open on your PC, install the free Microsoft Edge WebView2 Evergreen Runtime from Microsoft.$\r$\n$\r$\nSetup will continue now."
  ${EndIf}
FunctionEnd

Function un.onInit
  SetShellVarContext current
FunctionEnd

; ---------------------------------------------------------------------------
; Install sections
; ---------------------------------------------------------------------------
Section "${APP_NAME} (Required)" SecCore
  SectionIn RO
  SetShellVarContext current

  ; Gracefully stop any running TaskDock instance before overwriting binaries
  DetailPrint "Stopping running ${APP_EXE} (if active)..."
  nsExec::ExecToLog 'taskkill /IM ${APP_EXE} /F'
  Pop $0
  Sleep 500

  SetOutPath "$INSTDIR"
  File "${BIN_DIR}\${APP_EXE}"
  File "${BIN_DIR}\${CLI_EXE}"
  File "${REPO_ROOT}\LICENSE"
  File "${REPO_ROOT}\tools\README_INSTALL.txt"

  ; Write uninstaller
  WriteUninstaller "$INSTDIR\Uninstall.exe"

  ; Create Start Menu shortcuts
  CreateDirectory "${SM_FOLDER}"
  CreateShortCut "${SM_FOLDER}\${APP_NAME}.lnk" "$INSTDIR\${APP_EXE}" "" "$INSTDIR\${APP_EXE}" 0
  CreateShortCut "${SM_FOLDER}\Uninstall ${APP_NAME}.lnk" "$INSTDIR\Uninstall.exe" "" "$INSTDIR\Uninstall.exe" 0

  ; Register Add/Remove Programs entry under HKCU (per-user, no admin required)
  WriteRegStr HKCU "${UNINSTALL_REG_KEY}" "DisplayName" "${APP_NAME}"
  WriteRegStr HKCU "${UNINSTALL_REG_KEY}" "DisplayVersion" "${APP_VERSION}"
  WriteRegStr HKCU "${UNINSTALL_REG_KEY}" "Publisher" "${APP_PUBLISHER}"
  WriteRegStr HKCU "${UNINSTALL_REG_KEY}" "URLInfoAbout" "${APP_URL}"
  WriteRegStr HKCU "${UNINSTALL_REG_KEY}" "DisplayIcon" "$INSTDIR\${APP_EXE},0"
  WriteRegStr HKCU "${UNINSTALL_REG_KEY}" "InstallLocation" "$INSTDIR"
  WriteRegStr HKCU "${UNINSTALL_REG_KEY}" "UninstallString" '"$INSTDIR\Uninstall.exe"'
  WriteRegStr HKCU "${UNINSTALL_REG_KEY}" "QuietUninstallString" '"$INSTDIR\Uninstall.exe" /S'
  WriteRegDWORD HKCU "${UNINSTALL_REG_KEY}" "NoModify" 1
  WriteRegDWORD HKCU "${UNINSTALL_REG_KEY}" "NoRepair" 1

  ; Compute installed size in KB for Windows Installed Apps
  ${GetSize} "$INSTDIR" "/S=0K" $0 $1 $2
  IntFmt $0 "0x%08X" $0
  WriteRegDWORD HKCU "${UNINSTALL_REG_KEY}" "EstimatedSize" "$0"
SectionEnd

Section "Desktop Shortcut" SecDesktop
  SetShellVarContext current
  CreateShortCut "$DESKTOP\${APP_NAME}.lnk" "$INSTDIR\${APP_EXE}" "" "$INSTDIR\${APP_EXE}" 0
SectionEnd

!insertmacro MUI_FUNCTION_DESCRIPTION_BEGIN
  !insertmacro MUI_DESCRIPTION_TEXT ${SecCore} "Install ${APP_NAME}, taskdock-cli, documentation, and Start Menu shortcuts into your user profile (no Administrator prompt required)."
  !insertmacro MUI_DESCRIPTION_TEXT ${SecDesktop} "Create a ${APP_NAME} shortcut on your Desktop."
!insertmacro MUI_FUNCTION_DESCRIPTION_END

; ---------------------------------------------------------------------------
; Uninstaller (removes app binaries & shortcuts; preserves user Private Hub data)
; ---------------------------------------------------------------------------
Section "Uninstall"
  SetShellVarContext current

  DetailPrint "Stopping running ${APP_EXE} (if active)..."
  nsExec::ExecToLog 'taskkill /IM ${APP_EXE} /F'
  Pop $0
  Sleep 500

  Delete "$INSTDIR\${APP_EXE}"
  Delete "$INSTDIR\${CLI_EXE}"
  Delete "$INSTDIR\LICENSE"
  Delete "$INSTDIR\README_INSTALL.txt"
  Delete "$INSTDIR\Uninstall.exe"
  RMDir "$INSTDIR"

  Delete "${SM_FOLDER}\${APP_NAME}.lnk"
  Delete "${SM_FOLDER}\Uninstall ${APP_NAME}.lnk"
  RMDir "${SM_FOLDER}"

  Delete "$DESKTOP\${APP_NAME}.lnk"

  DeleteRegKey HKCU "${UNINSTALL_REG_KEY}"
SectionEnd
