; NSIS installer for the Unify Windows wallet.
; Build:  makensis packaging-win/unify.nsi   (with bundle in bundle\UnifyWallet-Windows\)
; The bundle dir is produced by packaging-win/bundle-windows.sh.
Unicode True
Name "Unify Wallet"
OutFile "UnifyWallet-Setup-Windows-x86_64.exe"
InstallDir "$PROGRAMFILES64\Unify Wallet"
RequestExecutionLevel admin

Page directory
Page instfiles
UninstPage uninstConfirm
UninstPage instfiles

Section "Unify Wallet"
  SetOutPath "$INSTDIR"
  File /r "bundle\UnifyWallet-Windows\*.*"

  CreateDirectory "$SMPROGRAMS\Unify Wallet"
  CreateShortcut "$SMPROGRAMS\Unify Wallet\Unify Wallet.lnk" "$INSTDIR\unify-qt.exe"
  CreateShortcut "$DESKTOP\Unify Wallet.lnk" "$INSTDIR\unify-qt.exe"

  WriteUninstaller "$INSTDIR\uninstall.exe"
  WriteRegStr HKLM "Software\Microsoft\Windows\CurrentVersion\Uninstall\UnifyWallet" \
    "DisplayName" "Unify Wallet"
  WriteRegStr HKLM "Software\Microsoft\Windows\CurrentVersion\Uninstall\UnifyWallet" \
    "UninstallString" '"$INSTDIR\uninstall.exe"'
  WriteRegStr HKLM "Software\Microsoft\Windows\CurrentVersion\Uninstall\UnifyWallet" \
    "DisplayVersion" "1.3.0.5"
SectionEnd

Section "Uninstall"
  Delete "$DESKTOP\Unify Wallet.lnk"
  RMDir /r "$SMPROGRAMS\Unify Wallet"
  RMDir /r "$INSTDIR"
  DeleteRegKey HKLM "Software\Microsoft\Windows\CurrentVersion\Uninstall\UnifyWallet"
SectionEnd
