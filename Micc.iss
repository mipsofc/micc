[Setup]
AppId=Micc.mipsofc
AppName=Micc
AppVersion=0.2.0
AppPublisher=mipsofc
AppPublisherURL=https://github.com/mipsofc/micc
DefaultDirName={localappdata}\Programs\Micc
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
DisableProgramGroupPage=yes
WizardStyle=modern
SetupIconFile=Micc.ico
UninstallDisplayIcon={app}\Micc.exe
OutputDir=dist
OutputBaseFilename=Micc-Setup
Compression=lzma2
SolidCompression=yes
RestartApplications=no

[Files]
Source: "target\release\Micc.exe"; DestDir: "{app}"; Flags: ignoreversion

[Tasks]
Name: "desktopicon"; Description: "Create a desktop shortcut"; Flags: unchecked

[Icons]
Name: "{userprograms}\Micc"; Filename: "{app}\Micc.exe"
Name: "{userdesktop}\Micc"; Filename: "{app}\Micc.exe"; Tasks: desktopicon

[Run]
Filename: "{app}\Micc.exe"; Description: "Launch Micc"; Flags: postinstall nowait skipifsilent
