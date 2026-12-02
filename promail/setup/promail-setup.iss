; Promail — instalador .exe (Inno Setup 6): um duplo clique instala tudo.
; Leva dentro o kit (Promail.msi + instalar-promail.ps1 + atualizar-promail.ps1 + versao.txt, e
; no da empresa policies.json/logótipo/pacote.txt), corre instalar-promail.ps1 como administrador
; e no fim oferece abrir o Promail.
; Compilado pela acção "Promail Windows":
;   ISCC /DKit=<pasta do kit> /DOut=<nome sem .exe> /DVersao=<1.0.1> promail-setup.iss
#ifndef Kit
  #define Kit "..\..\kit"
#endif
#ifndef Out
  #define Out "Promail-Setup"
#endif
#ifndef Versao
  #define Versao "1.0.0"
#endif

[Setup]
AppId=PromailSetup
AppName=Promail
AppVersion={#Versao}
AppPublisher=Promail
AppPublisherURL=https://github.com/cabindaferreira/promail
; O programa é instalado pelo Promail.msi (que tem o seu próprio desinstalar, em Definições >
; Aplicações); este .exe só o entrega, por isso não cria pasta nem desinstalador próprios.
CreateAppDir=no
Uninstallable=no
DisableProgramGroupPage=yes
DisableReadyPage=yes
PrivilegesRequired=admin
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0
OutputDir=.
OutputBaseFilename={#Out}
SetupIconFile=..\icon\promail.ico
WizardStyle=modern
Compression=lzma2/max
SolidCompression=yes

[Languages]
Name: "pt"; MessagesFile: "compiler:Languages\Portuguese.isl"

[Files]
Source: "{#Kit}\*"; DestDir: "{tmp}\promail-kit"; Flags: ignoreversion recursesubdirs

[Run]
Filename: "{commonpf64}\Promail\promail.exe"; Description: "Abrir o Promail"; \
  Flags: postinstall nowait skipifsilent runasoriginaluser skipifdoesntexist

[Code]
// Corre o instalar-promail.ps1 do kit e, se falhar, diz porquê (registo em %TEMP%\promail-setup.log).
procedure CurStepChanged(CurStep: TSetupStep);
var
  Code: Integer;
  Log, Cmd: String;
begin
  if CurStep <> ssPostInstall then Exit;
  Log := ExpandConstant('{%TEMP}\promail-setup.log');
  // PSModulePath vazio: o Windows PowerShell usa só os seus módulos (não os do PowerShell 7).
  Cmd := '/c set PSModulePath=& powershell.exe -NoProfile -ExecutionPolicy Bypass -File "' +
    ExpandConstant('{tmp}\promail-kit\instalar-promail.ps1') + '" > "' + Log + '" 2>&1';
  WizardForm.StatusLabel.Caption := 'A instalar o Promail…';
  if not Exec(ExpandConstant('{cmd}'), Cmd, '', SW_HIDE, ewWaitUntilTerminated, Code) or (Code <> 0) then
    SuppressibleMsgBox('A instalação do Promail falhou (código ' + IntToStr(Code) + ').' + #13#10 +
      'Os detalhes estão em ' + Log + #13#10 + 'e em ' + ExpandConstant('{%TEMP}\promail-install.log') + '.',
      mbError, MB_OK, IDOK);
end;
