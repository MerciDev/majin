; Instala Majin para la cuenta actual, sin permisos de administrador.
[Setup]
AppId={{7B0E3C52-5E0B-4C0E-9C86-3D1B6E5A4F21}
AppName=Majin
AppVersion={#Version}
AppVerName=Majin {#Version}
VersionInfoVersion={#Version}
DefaultDirName={localappdata}\Programs\Majin
DisableDirPage=yes
DisableProgramGroupPage=yes
DisableReadyPage=yes
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0.17763
OutputBaseFilename=Majin-windows-x64-setup
SetupIconFile=..\icono\majin.ico
UninstallDisplayIcon={app}\majin.exe
UninstallDisplayName=Majin
Compression=lzma2/max
SolidCompression=yes
WizardStyle=modern
CloseApplications=yes
RestartApplications=no

[Languages]
Name: "es"; MessagesFile: "compiler:Languages\Spanish.isl"
Name: "en"; MessagesFile: "compiler:Default.isl"

[CustomMessages]
es.BorrarDatos=¿Borrar también tus pestañas, contraseñas y ajustes?
en.BorrarDatos=Also delete your tabs, passwords and settings?

[Tasks]
Name: "escritorio"; Description: "{cm:CreateDesktopIcon}"; Flags: unchecked

[Files]
Source: "{#Programa}"; DestDir: "{app}"; DestName: "majin.exe"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\Majin"; Filename: "{app}\majin.exe"
Name: "{autodesktop}\Majin"; Filename: "{app}\majin.exe"; Tasks: escritorio

[Run]
Filename: "{app}\majin.exe"; Description: "{cm:LaunchProgram,Majin}"; Flags: nowait postinstall skipifsilent

[Code]
// Los datos están junto al programa y se conservan, salvo que se pida lo contrario.
procedure CurUninstallStepChanged(Paso: TUninstallStep);
var
  Datos: String;
begin
  if Paso = usPostUninstall then
  begin
    RegDeleteValue(HKCU, 'Software\RegisteredApplications', 'Majin');
    RegDeleteKeyIncludingSubkeys(HKCU, 'Software\Clients\StartMenuInternet\Majin');
    RegDeleteKeyIncludingSubkeys(HKCU, 'Software\Classes\MajinURL');
    RegDeleteKeyIncludingSubkeys(HKCU, 'Software\Classes\MajinHTML');
  end;
  Datos := ExpandConstant('{app}\datos');
  if (Paso = usPostUninstall) and DirExists(Datos) then
    if SuppressibleMsgBox(CustomMessage('BorrarDatos'), mbConfirmation, MB_YESNO or MB_DEFBUTTON2, IDNO) = IDYES then
    begin
      DelTree(Datos, True, True, True);
      RemoveDir(ExpandConstant('{app}'));
    end;
end;
