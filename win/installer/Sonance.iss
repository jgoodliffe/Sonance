; Inno Setup script for Sonance (built by win\build.ps1 -Installer and by CI).
; Defines passed on the command line: AppVersion, Arch (x64|arm64), SourceDir, OutputDir.

#ifndef AppVersion
  #define AppVersion "0.0.0"
#endif
#ifndef Arch
  #define Arch "x64"
#endif

[Setup]
AppId={{6F1E3C9A-2B8D-4E61-9C55-5A0B7D3F21C4}
AppName=Sonance
AppVersion={#AppVersion}
AppVerName=Sonance {#AppVersion}
AppPublisher=Sonance contributors
AppPublisherURL=https://github.com/jgoodliffe/Sonance
AppSupportURL=https://github.com/jgoodliffe/Sonance/issues
AppUpdatesURL=https://github.com/jgoodliffe/Sonance/releases
DefaultDirName={autopf}\Sonance
DefaultGroupName=Sonance
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
PrivilegesRequiredOverridesAllowed=dialog
LicenseFile=..\..\LICENSE
OutputDir={#OutputDir}
OutputBaseFilename=Sonance-{#AppVersion}-win-{#Arch}-setup
SetupIconFile=..\Sonance\Assets\Sonance.ico
UninstallDisplayIcon={app}\Sonance.exe
Compression=lzma2/max
SolidCompression=yes
WizardStyle=modern
ChangesAssociations=yes
MinVersion=10.0.17763
#if Arch == "arm64"
ArchitecturesAllowed=arm64
ArchitecturesInstallIn64BitMode=arm64
#else
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
#endif

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked

[Files]
Source: "{#SourceDir}\*"; DestDir: "{app}"; Flags: ignoreversion recursesubdirs createallsubdirs

[Icons]
Name: "{autoprograms}\Sonance"; Filename: "{app}\Sonance.exe"
Name: "{autodesktop}\Sonance"; Filename: "{app}\Sonance.exe"; Tasks: desktopicon

[Registry]
; .sonance projects open in Sonance.
Root: HKA; Subkey: "Software\Classes\.sonance"; ValueType: string; ValueName: ""; ValueData: "Sonance.Project"; Flags: uninsdeletevalue
Root: HKA; Subkey: "Software\Classes\Sonance.Project"; ValueType: string; ValueName: ""; ValueData: "Sonance Project"; Flags: uninsdeletekey
Root: HKA; Subkey: "Software\Classes\Sonance.Project\DefaultIcon"; ValueType: string; ValueName: ""; ValueData: "{app}\Sonance.exe,0"
Root: HKA; Subkey: "Software\Classes\Sonance.Project\shell\open\command"; ValueType: string; ValueName: ""; ValueData: """{app}\Sonance.exe"" ""%1"""
; "Open with" for audio files.
Root: HKA; Subkey: "Software\Classes\Applications\Sonance.exe\SupportedTypes"; ValueType: string; ValueName: ".wav"; ValueData: ""; Flags: uninsdeletekey
Root: HKA; Subkey: "Software\Classes\Applications\Sonance.exe\SupportedTypes"; ValueType: string; ValueName: ".flac"; ValueData: ""
Root: HKA; Subkey: "Software\Classes\Applications\Sonance.exe\SupportedTypes"; ValueType: string; ValueName: ".mp3"; ValueData: ""
Root: HKA; Subkey: "Software\Classes\Applications\Sonance.exe\SupportedTypes"; ValueType: string; ValueName: ".ogg"; ValueData: ""
Root: HKA; Subkey: "Software\Classes\Applications\Sonance.exe\SupportedTypes"; ValueType: string; ValueName: ".aiff"; ValueData: ""
Root: HKA; Subkey: "Software\Classes\Applications\Sonance.exe\SupportedTypes"; ValueType: string; ValueName: ".m4a"; ValueData: ""
Root: HKA; Subkey: "Software\Classes\Applications\Sonance.exe\shell\open\command"; ValueType: string; ValueName: ""; ValueData: """{app}\Sonance.exe"" ""%1"""

[Run]
Filename: "{app}\Sonance.exe"; Description: "{cm:LaunchProgram,Sonance}"; Flags: nowait postinstall skipifsilent
