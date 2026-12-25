; The .exe installer: only for the person who runs it, without asking for an administrator.
; iscc /DVersion=1.2.3 vitral.iss   with the programs in the Vitral folder of the repository.
[Setup]
AppId={{7B0C5C0E-6E0F-4C1B-9C53-0B7F1C1D8A42}
AppName=Vitral
AppVersion={#Version}
AppPublisher=Vasitos
AppPublisherURL=https://github.com/Vasitos/vitral
SourceDir=..\..
OutputDir=.
OutputBaseFilename=vitral-windows-x86_64
DefaultDirName={autopf}\Vitral
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0
SetupIconFile=panel\vitral.ico
UninstallDisplayIcon={app}\vitral.ico
WizardStyle=modern
ChangesAssociations=yes
; The wallpaper has no window to close: when updating it is stopped and started again.
CloseApplications=force
RestartApplications=no

[Languages]
Name: "en"; MessagesFile: "compiler:Default.isl"
Name: "es"; MessagesFile: "compiler:Languages\Spanish.isl"
Name: "pt"; MessagesFile: "compiler:Languages\BrazilianPortuguese.isl"
Name: "fr"; MessagesFile: "compiler:Languages\French.isl"
Name: "de"; MessagesFile: "compiler:Languages\German.isl"

[InstallDelete]
; What a new version no longer has must not stay behind.
Type: filesandordirs; Name: "{app}\wallpapers"
Type: filesandordirs; Name: "{app}\pieces"

[Files]
Source: "Vitral\*"; DestDir: "{app}"; Flags: recursesubdirs ignoreversion

[Icons]
Name: "{autoprograms}\Vitral"; Filename: "{app}\vitral-panel.exe"; IconFilename: "{app}\vitral.ico"

[Registry]
Root: HKA; Subkey: "Software\Classes\.vitral"; ValueType: string; ValueData: "Vitral.Wallpaper"; Flags: uninsdeletekey
Root: HKA; Subkey: "Software\Classes\Vitral.Wallpaper\DefaultIcon"; ValueType: string; ValueData: "{app}\vitral.ico"; Flags: uninsdeletekey
Root: HKA; Subkey: "Software\Classes\Vitral.Wallpaper\shell\open\command"; ValueType: string; ValueData: """{app}\vitral-panel.exe"" ""%1"""
Root: HKA; Subkey: "Software\Classes\Vitral.Wallpaper"; ValueType: none; Flags: uninsdeletekey
; The panel writes it when “Start at login” is turned on.
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueType: none; ValueName: "Vitral"; Flags: uninsdeletevalue

[Run]
Filename: "{app}\vitral-panel.exe"; Parameters: "--background"; Flags: runhidden
Filename: "{app}\vitral-panel.exe"; Description: "{cm:LaunchProgram,Vitral}"; Flags: nowait postinstall skipifsilent

[UninstallRun]
Filename: "{sys}\taskkill.exe"; Parameters: "/f /im vitral.exe /im vitral-panel.exe"; Flags: runhidden; RunOnceId: "Stop"
