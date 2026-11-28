; Inno Setup script for the Wristless Windows installer.
; Built by .github/workflows/release.yml:  iscc /DAppVersion=0.1.0 packaging\windows\wristless.iss
; Installs per user (no admin prompt) into %LOCALAPPDATA%\Programs\Wristless.

#ifndef AppVersion
  #define AppVersion "0.0.0"
#endif

[Setup]
AppId={{6F3C2B8E-5A1D-4E7B-9C2F-8D4A1B6E3F70}
AppName=Wristless
AppVersion={#AppVersion}
AppPublisher=Wristless contributors
AppPublisherURL=https://github.com/Urepthor/wristless
AppSupportURL=https://github.com/Urepthor/wristless/issues
DefaultDirName={localappdata}\Programs\Wristless
DefaultGroupName=Wristless
DisableProgramGroupPage=yes
DisableDirPage=yes
PrivilegesRequired=lowest
OutputDir=..\..\dist
OutputBaseFilename=Wristless-Setup
SetupIconFile=..\..\assets\icons\icon.ico
UninstallDisplayIcon={app}\Wristless.exe
Compression=lzma2/max
SolidCompression=yes
WizardStyle=modern
CloseApplications=force
RestartApplications=no

[Tasks]
Name: "desktopicon"; Description: "Create a desktop shortcut"; Flags: unchecked

[Files]
Source: "..\..\target\release\wristless.exe"; DestDir: "{app}"; DestName: "Wristless.exe"; Flags: ignoreversion
Source: "..\..\LICENSE"; DestDir: "{app}"; DestName: "LICENSE.txt"; Flags: ignoreversion

[Icons]
Name: "{group}\Wristless"; Filename: "{app}\Wristless.exe"
Name: "{group}\Wristless Settings"; Filename: "{app}\Wristless.exe"; Parameters: "--settings"
Name: "{userdesktop}\Wristless"; Filename: "{app}\Wristless.exe"; Tasks: desktopicon

[Run]
Filename: "{app}\Wristless.exe"; Description: "Start Wristless now"; Flags: nowait postinstall

[UninstallRun]
Filename: "{sys}\taskkill.exe"; Parameters: "/im Wristless.exe /f"; Flags: runhidden; RunOnceId: "StopWristless"

[Registry]
; Remove the "start with Windows" entry on uninstall.
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueType: none; ValueName: "Wristless"; Flags: uninsdeletevalue dontcreatekey
