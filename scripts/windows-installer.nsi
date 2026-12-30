; Vellum — Enterprise Windows NSIS Installer (Modern UI 2)
!include "MUI2.nsh"

!ifndef APP_VERSION
  !define APP_VERSION "2.0.6"
!endif
!ifndef STAGE_DIR
  !define STAGE_DIR "dist\win-stage"
!endif
!ifndef OUT_FILE
  !define OUT_FILE "dist\Vellum-${APP_VERSION}-windows-x86_64-setup.exe"
!endif

!define APP_NAME "Vellum"
!define APP_PUBLISHER "Vellum"
!define APP_URL "https://github.com/saadkhan2003/Vellum"
!define APP_EXE "vellum.exe"
!define UNINST_KEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\Vellum"

Name "${APP_NAME} ${APP_VERSION}"
OutFile "${OUT_FILE}"
InstallDir "$LOCALAPPDATA\Programs\Vellum"
InstallDirRegKey HKCU "${UNINST_KEY}" "InstallLocation"
RequestExecutionLevel user
SetCompressor /SOLID lzma
Unicode true

!define MUI_ABORTWARNING
!ifdef ICON_FILE
  !define MUI_ICON "${ICON_FILE}"
  !define MUI_UNICON "${ICON_FILE}"
!endif
!ifdef SIDEBAR_BMP
  !define MUI_WELCOMEFINISHPAGE_BITMAP "${SIDEBAR_BMP}"
  !define MUI_UNWELCOMEFINISHPAGE_BITMAP "${SIDEBAR_BMP}"
!endif
!ifdef HEADER_BMP
  !define MUI_HEADERIMAGE
  !define MUI_HEADERIMAGE_RIGHT
  !define MUI_HEADERIMAGE_BITMAP "${HEADER_BMP}"
  !define MUI_HEADERIMAGE_UNBITMAP "${HEADER_BMP}"
!endif
!define MUI_FINISHPAGE_RUN "$INSTDIR\${APP_EXE}"
!define MUI_FINISHPAGE_RUN_TEXT "Launch ${APP_NAME}"

!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH

!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES

!insertmacro MUI_LANGUAGE "English"

Section "Vellum (Core)" SecMain
  SectionIn RO
  SetOutPath "$INSTDIR"
  File "${STAGE_DIR}\vellum.exe"
  File "${STAGE_DIR}\vellum-cli.exe"
  !ifdef ICON_FILE
    File "${ICON_FILE}"
  !endif

  SetOutPath "$INSTDIR\assets"
  File /r "${STAGE_DIR}\assets\*.*"

  ; Start Menu & Desktop shortcuts
  CreateDirectory "$SMPROGRAMS\${APP_NAME}"
  CreateShortCut "$SMPROGRAMS\${APP_NAME}\${APP_NAME}.lnk" "$INSTDIR\${APP_EXE}" "" "$INSTDIR\vellum.ico" 0
  CreateShortCut "$SMPROGRAMS\${APP_NAME}\Uninstall ${APP_NAME}.lnk" "$INSTDIR\Uninstall.exe"
  CreateShortCut "$DESKTOP\${APP_NAME}.lnk" "$INSTDIR\${APP_EXE}" "" "$INSTDIR\vellum.ico" 0

  ; Uninstaller & Add/Remove Programs registration
  WriteUninstaller "$INSTDIR\Uninstall.exe"
  WriteRegStr HKCU "${UNINST_KEY}" "DisplayName" "${APP_NAME}"
  WriteRegStr HKCU "${UNINST_KEY}" "DisplayVersion" "${APP_VERSION}"
  WriteRegStr HKCU "${UNINST_KEY}" "Publisher" "${APP_PUBLISHER}"
  WriteRegStr HKCU "${UNINST_KEY}" "URLInfoAbout" "${APP_URL}"
  WriteRegStr HKCU "${UNINST_KEY}" "InstallLocation" "$INSTDIR"
  WriteRegStr HKCU "${UNINST_KEY}" "DisplayIcon" "$INSTDIR\vellum.ico"
  WriteRegStr HKCU "${UNINST_KEY}" "UninstallString" '"$INSTDIR\Uninstall.exe"'
  WriteRegDWORD HKCU "${UNINST_KEY}" "NoModify" 1
  WriteRegDWORD HKCU "${UNINST_KEY}" "NoRepair" 1
SectionEnd

Section "Uninstall"
  Delete "$DESKTOP\${APP_NAME}.lnk"
  RMDir /r "$SMPROGRAMS\${APP_NAME}"
  RMDir /r "$INSTDIR\assets"
  Delete "$INSTDIR\vellum.exe"
  Delete "$INSTDIR\vellum-cli.exe"
  Delete "$INSTDIR\vellum.ico"
  Delete "$INSTDIR\Uninstall.exe"
  RMDir "$INSTDIR"
  DeleteRegKey HKCU "${UNINST_KEY}"
SectionEnd
