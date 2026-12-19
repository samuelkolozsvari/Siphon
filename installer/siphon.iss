; Inno Setup script. Built in CI (.github/workflows/release.yml); untested on real Windows machines.
#define AppName "Siphon"
#ifndef AppVersion
  #define AppVersion "0.1.1"
#endif

[Setup]
AppId={{B6B1F0C3-7A0E-4F1B-9C5D-2E5A0A7D4C11}
AppName={#AppName}
AppVersion={#AppVersion}
AppPublisher=samuelkolozsvari
DefaultDirName={autopf}\{#AppName}
DefaultGroupName={#AppName}
OutputDir=..\dist
OutputBaseFilename=Siphon-{#AppVersion}-windows-x64-setup
Compression=lzma2
SolidCompression=yes
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
SetupIconFile=..\assets\Siphon.ico
UninstallDisplayIcon={app}\Siphon.exe
WizardStyle=modern
PrivilegesRequired=lowest
PrivilegesRequiredOverridesAllowed=dialog

[Tasks]
Name: "desktopicon"; Description: "Create a desktop shortcut"; Flags: unchecked
Name: "deps"; Description: "Install yt-dlp and ffmpeg with winget (needed to download)"

[Files]
Source: "..\target\release\siphon-gui.exe"; DestDir: "{app}"; DestName: "Siphon.exe"; Flags: ignoreversion
Source: "..\target\release\siphon.exe"; DestDir: "{app}"; DestName: "siphon-cli.exe"; Flags: ignoreversion
Source: "..\LICENSE"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{group}\Siphon"; Filename: "{app}\Siphon.exe"
Name: "{autodesktop}\Siphon"; Filename: "{app}\Siphon.exe"; Tasks: desktopicon

[Run]
Filename: "powershell.exe"; Parameters: "-NoProfile -Command ""winget install --id yt-dlp.yt-dlp -e --accept-package-agreements --accept-source-agreements; winget install --id Gyan.FFmpeg -e --accept-package-agreements --accept-source-agreements"""; StatusMsg: "Installing yt-dlp and ffmpeg..."; Flags: runhidden waituntilterminated; Tasks: deps
Filename: "{app}\Siphon.exe"; Description: "Launch Siphon"; Flags: nowait postinstall skipifsilent
