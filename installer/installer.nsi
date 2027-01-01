; SN30 XInput — installateur NSIS « prêt à l'emploi »
; Installe : sn30-xinput.exe + ViGEmBus 1.22.0 + HidHide 1.5.230 (si absents)

Unicode true
!include "MUI2.nsh"
!include "LogicLib.nsh"
!include "x64.nsh"
!include "WinVer.nsh"

!define APPNAME   "SN30 XInput"
!define APPEXE    "sn30-xinput.exe"
!define VERSION   "1.1.0"
!define PUBLISHER "Poste2Travail"
!define UNINSTKEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\SN30XInput"
!define VIGEM_EXE "ViGEmBus_1.22.0_x64_x86_arm64.exe"
!define HIDHIDE_EXE "HidHide_1.5.230_x64.exe"

Name "${APPNAME}"
OutFile "SN30-XInput-Setup-${VERSION}.exe"
InstallDir "$PROGRAMFILES64\${APPNAME}"
InstallDirRegKey HKLM "${UNINSTKEY}" "InstallLocation"
RequestExecutionLevel admin
SetCompressor /SOLID lzma
ShowInstDetails show
BrandingText "${APPNAME} ${VERSION}"

VIProductVersion "${VERSION}.0"
VIAddVersionKey /LANG=1036 "ProductName" "${APPNAME}"
VIAddVersionKey /LANG=1036 "FileDescription" "Installateur ${APPNAME}"
VIAddVersionKey /LANG=1036 "FileVersion" "${VERSION}"
VIAddVersionKey /LANG=1036 "CompanyName" "${PUBLISHER}"
VIAddVersionKey /LANG=1036 "LegalCopyright" "${PUBLISHER}"

!define MUI_ICON   "..\res\app.ico"
!define MUI_UNICON "..\res\app.ico"
!define MUI_ABORTWARNING

!define MUI_WELCOMEPAGE_TEXT "Cet assistant installe ${APPNAME}, qui fait apparaître la 8BitDo SN30 Pro (xCloud / mode Android) comme une manette Xbox 360 (XInput).$\r$\n$\r$\nLes pilotes nécessaires sont installés automatiquement s'ils sont absents :$\r$\n  • ViGEmBus (manette virtuelle)$\r$\n  • HidHide (masquage de la manette d'origine)$\r$\n$\r$\nCliquez sur Suivant pour continuer."
!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_COMPONENTS
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_INSTFILES
!define MUI_FINISHPAGE_TEXT "${APPNAME} est installé.$\r$\n$\r$\nAllume ta manette (appairée en Bluetooth) : l'icône verte dans la zone de notification confirme la connexion.$\r$\n$\r$\nConseil : clic droit sur l'icône > « Masquer la manette d'origine aux jeux » pour éviter les doubles entrées."
!define MUI_FINISHPAGE_RUN
!define MUI_FINISHPAGE_RUN_TEXT "Lancer ${APPNAME}"
!define MUI_FINISHPAGE_RUN_FUNCTION LaunchUnelevated
!define MUI_FINISHPAGE_SHOWREADME "$INSTDIR\LISEZMOI.txt"
!define MUI_FINISHPAGE_SHOWREADME_TEXT "Afficher le mode d'emploi"
!define MUI_FINISHPAGE_SHOWREADME_NOTCHECKED
!insertmacro MUI_PAGE_FINISH

!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES

!insertmacro MUI_LANGUAGE "French"

; ---------------------------------------------------------------------------

Function .onInit
  ${IfNot} ${RunningX64}
    MessageBox MB_ICONSTOP "${APPNAME} nécessite Windows 64 bits."
    Abort
  ${EndIf}
  ${IfNot} ${AtLeastWin10}
    MessageBox MB_ICONSTOP "${APPNAME} nécessite Windows 10 ou 11."
    Abort
  ${EndIf}
  SetRegView 64
FunctionEnd

Function un.onInit
  SetRegView 64
FunctionEnd

; Lance l'appli SANS les droits admin de l'installateur (via l'Explorateur)
Function LaunchUnelevated
  Exec '"$WINDIR\explorer.exe" "$INSTDIR\${APPEXE}"'
FunctionEnd

!macro StopApp
  nsExec::Exec 'taskkill /F /IM ${APPEXE}'
  Pop $0
  Sleep 500
!macroend

; Installe un pilote Nefarius (installateur Advanced Installer) en silencieux.
; $R0 = nom affiché, $R1 = chemin de l'installateur
Function InstallDriver
  DetailPrint "Installation de $R0…"
  ExecWait '"$R1" /exenoui /qn /norestart' $0
  ${If} $0 == 0
    DetailPrint "$R0 installé."
  ${ElseIf} $0 == 3010
  ${OrIf} $0 == 1641
    DetailPrint "$R0 installé (redémarrage nécessaire)."
    SetRebootFlag true
  ${Else}
    DetailPrint "$R0 : code de retour $0"
    MessageBox MB_ICONEXCLAMATION|MB_OK "L'installation de $R0 a renvoyé le code $0.$\r$\nTu pourras le réinstaller manuellement plus tard."
  ${EndIf}
FunctionEnd

; ---------------------------------------------------------------------------

Section "${APPNAME} (requis)" SecCore
  SectionIn RO
  !insertmacro StopApp

  SetOutPath "$INSTDIR"
  File "..\target\x86_64-pc-windows-gnu\release\${APPEXE}"
  File "LISEZMOI.txt"
  File "LICENCES-TIERS.txt"

  ; --- ViGEmBus ---
  ReadRegStr $1 HKLM "SYSTEM\CurrentControlSet\Services\ViGEmBus" "ImagePath"
  ${If} $1 == ""
    InitPluginsDir
    SetOutPath "$PLUGINSDIR"
    File "redist\${VIGEM_EXE}"
    StrCpy $R0 "ViGEmBus"
    StrCpy $R1 "$PLUGINSDIR\${VIGEM_EXE}"
    Call InstallDriver
  ${Else}
    DetailPrint "ViGEmBus déjà présent."
  ${EndIf}

  ; --- HidHide ---
  ReadRegStr $1 HKLM "SYSTEM\CurrentControlSet\Services\HidHide" "ImagePath"
  ${If} $1 == ""
    InitPluginsDir
    SetOutPath "$PLUGINSDIR"
    File "redist\${HIDHIDE_EXE}"
    StrCpy $R0 "HidHide"
    StrCpy $R1 "$PLUGINSDIR\${HIDHIDE_EXE}"
    Call InstallDriver
  ${Else}
    DetailPrint "HidHide déjà présent."
  ${EndIf}

  ; Autorise SN30 XInput à voir la manette même quand elle est masquée
  SetOutPath "$INSTDIR"
  DetailPrint "Enregistrement de ${APPNAME} dans HidHide…"
  ExecWait '"$INSTDIR\${APPEXE}" --register-app' $0
  DetailPrint "HidHide --app-reg : code $0"

  ; Menu Démarrer
  CreateDirectory "$SMPROGRAMS\${APPNAME}"
  CreateShortcut "$SMPROGRAMS\${APPNAME}\${APPNAME}.lnk" "$INSTDIR\${APPEXE}"
  CreateShortcut "$SMPROGRAMS\${APPNAME}\${APPNAME} (diagnostic).lnk" "$INSTDIR\${APPEXE}" "--debug"
  CreateShortcut "$SMPROGRAMS\${APPNAME}\Mode d'emploi.lnk" "$INSTDIR\LISEZMOI.txt"
  CreateShortcut "$SMPROGRAMS\${APPNAME}\Désinstaller.lnk" "$INSTDIR\uninstall.exe"

  ; Désinstallation
  WriteUninstaller "$INSTDIR\uninstall.exe"
  WriteRegStr   HKLM "${UNINSTKEY}" "DisplayName" "${APPNAME}"
  WriteRegStr   HKLM "${UNINSTKEY}" "DisplayVersion" "${VERSION}"
  WriteRegStr   HKLM "${UNINSTKEY}" "Publisher" "${PUBLISHER}"
  WriteRegStr   HKLM "${UNINSTKEY}" "DisplayIcon" "$INSTDIR\${APPEXE}"
  WriteRegStr   HKLM "${UNINSTKEY}" "InstallLocation" "$INSTDIR"
  WriteRegStr   HKLM "${UNINSTKEY}" "UninstallString" '"$INSTDIR\uninstall.exe"'
  WriteRegStr   HKLM "${UNINSTKEY}" "QuietUninstallString" '"$INSTDIR\uninstall.exe" /S'
  WriteRegDWORD HKLM "${UNINSTKEY}" "NoModify" 1
  WriteRegDWORD HKLM "${UNINSTKEY}" "NoRepair" 1
  WriteRegDWORD HKLM "${UNINSTKEY}" "EstimatedSize" 2500
SectionEnd

Section "Démarrer avec Windows" SecAutostart
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "${APPNAME}" '"$INSTDIR\${APPEXE}"'
SectionEnd

Section /o "Raccourci sur le Bureau" SecDesktop
  CreateShortcut "$DESKTOP\${APPNAME}.lnk" "$INSTDIR\${APPEXE}"
SectionEnd

!insertmacro MUI_FUNCTION_DESCRIPTION_BEGIN
  !insertmacro MUI_DESCRIPTION_TEXT ${SecCore} "Le programme, plus les pilotes ViGEmBus et HidHide s'ils ne sont pas déjà installés."
  !insertmacro MUI_DESCRIPTION_TEXT ${SecAutostart} "Lance ${APPNAME} automatiquement à l'ouverture de session."
  !insertmacro MUI_DESCRIPTION_TEXT ${SecDesktop} "Ajoute un raccourci sur le Bureau."
!insertmacro MUI_FUNCTION_DESCRIPTION_END

; ---------------------------------------------------------------------------

Section "Uninstall"
  !insertmacro StopApp
  ExecWait '"$INSTDIR\${APPEXE}" --unhide-last' $0
  ExecWait '"$INSTDIR\${APPEXE}" --unregister-app' $0

  DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "${APPNAME}"
  DeleteRegKey HKCU "Software\Poste2Travail\SN30XInput"
  DeleteRegKey /ifempty HKCU "Software\Poste2Travail"
  DeleteRegKey HKLM "${UNINSTKEY}"

  Delete "$DESKTOP\${APPNAME}.lnk"
  RMDir /r "$SMPROGRAMS\${APPNAME}"

  Delete "$INSTDIR\${APPEXE}"
  Delete "$INSTDIR\LISEZMOI.txt"
  Delete "$INSTDIR\LICENCES-TIERS.txt"
  Delete "$INSTDIR\uninstall.exe"
  RMDir "$INSTDIR"

  MessageBox MB_ICONINFORMATION|MB_OK "${APPNAME} est désinstallé.$\r$\nLes pilotes ViGEmBus et HidHide sont conservés ; désinstalle-les depuis Paramètres > Applications si tu n'en as plus besoin.$\r$\nLa manette d'origine a été démasquée si besoin." /SD IDOK
SectionEnd
