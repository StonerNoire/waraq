; One installer for every PC: it puts in the program made for the processor it finds. No administrator needed.
Unicode true
SetCompressor /SOLID lzma
!include MUI2.nsh
!include WinVer.nsh
!include x64.nsh
!include FileFunc.nsh
!define KEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\Waraq"
Name "Waraq"
OutFile "${OUT}\Waraq-Windows.exe"
InstallDir "$LOCALAPPDATA\Programs\Waraq"
InstallDirRegKey HKCU "Software\Waraq" "Folder"
RequestExecutionLevel user
ManifestDPIAware true
BrandingText "Waraq ${VERSION}"
VIProductVersion "${VERSION}.0"
VIAddVersionKey "ProductName" "Waraq"
VIAddVersionKey "FileDescription" "Waraq Setup"
VIAddVersionKey "FileVersion" "${VERSION}"
VIAddVersionKey "ProductVersion" "${VERSION}"
VIAddVersionKey "LegalCopyright" "Copyright © 2026 StonerNoire, GNU GPL 3 or later"
!define MUI_ICON "icon.ico"
!define MUI_UNICON "icon.ico"
!define MUI_ABORTWARNING
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_INSTFILES
!define MUI_FINISHPAGE_RUN "$INSTDIR\Waraq.exe"
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "English"
!insertmacro MUI_LANGUAGE "Arabic"
LangString OLD ${LANG_ENGLISH} "Waraq needs Windows 7 or later."
LangString OLD ${LANG_ARABIC} "يحتاج ورق إلى ويندوز 7 أو أحدث."
LangString OPEN ${LANG_ENGLISH} "Waraq is open. Close it, then choose Retry."
LangString OPEN ${LANG_ARABIC} "ورق مفتوح. أغلقه ثم اختر إعادة المحاولة."
LangString KIND ${LANG_ENGLISH} "Waraq screenplay"
LangString KIND ${LANG_ARABIC} "سيناريو ورق"

!macro FREE UN
Function ${UN}Free
  ; A program that is running can't be written to.
  again:
  IfFileExists "$INSTDIR\Waraq.exe" 0 free
  ClearErrors
  FileOpen $0 "$INSTDIR\Waraq.exe" a
  IfErrors 0 close
  MessageBox MB_RETRYCANCEL|MB_ICONEXCLAMATION "$(OPEN)" /SD IDCANCEL IDRETRY again
  SetErrorLevel 2
  Abort
  close:
  FileClose $0
  free:
FunctionEnd
!macroend
!insertmacro FREE ""
!insertmacro FREE "un."

Function .onInit
  ${IfNot} ${AtLeastWin7}
    MessageBox MB_OK|MB_ICONSTOP "$(OLD)" /SD IDOK
    SetErrorLevel 3
    Quit
  ${EndIf}
FunctionEnd

Section
  Call Free
  ; The first test version was a different kind of program. It goes, and the scripts and settings stay.
  IfFileExists "$LOCALAPPDATA\Programs\waraq\Uninstall Waraq.exe" 0 +3
  ExecWait '"$LOCALAPPDATA\Programs\waraq\Uninstall Waraq.exe" /S _?=$LOCALAPPDATA\Programs\waraq'
  Delete "$LOCALAPPDATA\Programs\waraq\Uninstall Waraq.exe"
  SetOutPath "$INSTDIR"
  ${If} ${IsNativeARM64}
    File "/oname=Waraq.exe" "${OUT}\aarch64.exe"
  ${ElseIf} ${RunningX64}
    File "/oname=Waraq.exe" "${OUT}\x86_64.exe"
  ${Else}
    File "/oname=Waraq.exe" "${OUT}\i686.exe"
  ${EndIf}
  File "/oname=Licences.txt" "${OUT}\licences.txt"
  WriteUninstaller "$INSTDIR\Uninstall.exe"
  CreateShortCut "$SMPROGRAMS\Waraq.lnk" "$INSTDIR\Waraq.exe"
  CreateShortCut "$DESKTOP\Waraq.lnk" "$INSTDIR\Waraq.exe"
  WriteRegStr HKCU "Software\Waraq" "Folder" "$INSTDIR"
  WriteRegStr HKCU "Software\Classes\.waraq" "" "Waraq.Script"
  WriteRegStr HKCU "Software\Classes\Waraq.Script" "" "$(KIND)"
  WriteRegStr HKCU "Software\Classes\Waraq.Script\DefaultIcon" "" "$INSTDIR\Waraq.exe,0"
  WriteRegStr HKCU "Software\Classes\Waraq.Script\shell\open\command" "" '"$INSTDIR\Waraq.exe" "%1"'
  ; «Open with» offers Waraq for the kinds it can import, without taking them over.
  WriteRegStr HKCU "Software\Classes\Applications\Waraq.exe\shell\open\command" "" '"$INSTDIR\Waraq.exe" "%1"'
  !macro CAN EXT
    WriteRegStr HKCU "Software\Classes\Applications\Waraq.exe\SupportedTypes" ".${EXT}" ""
    WriteRegStr HKCU "Software\Classes\.${EXT}\OpenWithList\Waraq.exe" "" ""
  !macroend
  !insertmacro CAN docx
  !insertmacro CAN pdf
  !insertmacro CAN fdx
  !insertmacro CAN fountain
  WriteRegStr HKCU "${KEY}" "DisplayName" "Waraq"
  WriteRegStr HKCU "${KEY}" "DisplayVersion" "${VERSION}"
  WriteRegStr HKCU "${KEY}" "DisplayIcon" "$INSTDIR\Waraq.exe"
  WriteRegStr HKCU "${KEY}" "Publisher" "Waraq"
  WriteRegStr HKCU "${KEY}" "InstallLocation" "$INSTDIR"
  WriteRegStr HKCU "${KEY}" "UninstallString" '"$INSTDIR\Uninstall.exe"'
  WriteRegStr HKCU "${KEY}" "QuietUninstallString" '"$INSTDIR\Uninstall.exe" /S'
  WriteRegDWORD HKCU "${KEY}" "NoModify" 1
  WriteRegDWORD HKCU "${KEY}" "NoRepair" 1
  ${GetSize} "$INSTDIR" "/S=0K" $0 $1 $2
  WriteRegDWORD HKCU "${KEY}" "EstimatedSize" $0
  System::Call 'shell32::SHChangeNotify(i 0x08000000, i 0, p 0, p 0)'
SectionEnd

Section "Uninstall"
  Call un.Free
  ; Only what was installed. Scripts and settings are the writer's.
  Delete "$INSTDIR\Waraq.exe"
  Delete "$INSTDIR\Licences.txt"
  Delete "$INSTDIR\Uninstall.exe"
  RMDir "$INSTDIR"
  Delete "$SMPROGRAMS\Waraq.lnk"
  Delete "$DESKTOP\Waraq.lnk"
  !macro CANNOT EXT
    DeleteRegKey HKCU "Software\Classes\.${EXT}\OpenWithList\Waraq.exe"
  !macroend
  !insertmacro CANNOT docx
  !insertmacro CANNOT pdf
  !insertmacro CANNOT fdx
  !insertmacro CANNOT fountain
  ReadRegStr $0 HKCU "Software\Classes\.waraq" ""
  StrCmp $0 "Waraq.Script" 0 +2
  DeleteRegKey HKCU "Software\Classes\.waraq"
  DeleteRegKey HKCU "Software\Classes\Waraq.Script"
  DeleteRegKey HKCU "Software\Classes\Applications\Waraq.exe"
  DeleteRegKey HKCU "Software\Waraq"
  DeleteRegKey HKCU "${KEY}"
  System::Call 'shell32::SHChangeNotify(i 0x08000000, i 0, p 0, p 0)'
SectionEnd
