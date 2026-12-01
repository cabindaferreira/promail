# Promail — instalação num PC da Procenter (Windows 10/11).
# Executar como ADMINISTRADOR, na pasta onde estão:
#   Promail.msi, policies.json, promail-logo.png, instalar-promail.ps1
#
#   Clique direito em "Iniciar" > "Terminal (Admin)" e depois:
#   powershell -ExecutionPolicy Bypass -File .\instalar-promail.ps1
#
# O que faz:
#   1. Instala (ou actualiza) o Promail para todos os utilizadores do PC, sem perguntas.
#   2. Copia o perfil da Procenter (servidores, assinaturas, aviso legal, logótipo) para
#      C:\ProgramData\MailCraft\ — só os administradores o podem alterar; o Promail recusa-o se
#      outra pessoa o puder mudar.

$ErrorActionPreference = 'Stop'
$here = Split-Path -Parent $MyInvocation.MyCommand.Path

$admin = ([Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()).IsInRole(
    [Security.Principal.WindowsBuiltInRole]::Administrator)
if (-not $admin) { Write-Host 'Execute este script como Administrador.' -ForegroundColor Red; exit 1 }

foreach ($f in 'Promail.msi', 'policies.json', 'promail-logo.png') {
    if (-not (Test-Path (Join-Path $here $f))) { Write-Host "Falta o ficheiro $f nesta pasta." -ForegroundColor Red; exit 1 }
}

# 1. Programa
Write-Host 'A instalar o Promail…'
$log = Join-Path $env:TEMP 'promail-install.log'
$p = Start-Process msiexec.exe -Wait -PassThru -ArgumentList @('/i', "`"$(Join-Path $here 'Promail.msi')`"", '/qn', '/norestart', 'ALLUSERS=1', '/l*v', "`"$log`"")
if ($p.ExitCode -notin 0, 3010) { Write-Host "A instalação falhou (código $($p.ExitCode)). Registo: $log" -ForegroundColor Red; exit $p.ExitCode }

# 2. Perfil da organização (o caminho interno continua a ser o do MailCraft)
$dir = Join-Path $env:ProgramData 'MailCraft'
New-Item -ItemType Directory -Force -Path $dir | Out-Null
Copy-Item -Force (Join-Path $here 'policies.json') (Join-Path $dir 'policies.json')
Copy-Item -Force (Join-Path $here 'promail-logo.png') (Join-Path $dir 'promail-logo.png')

# Dono: Administradores; ninguém além de Administradores e SYSTEM pode alterar.
$admins = New-Object Security.Principal.SecurityIdentifier('S-1-5-32-544')
$system = New-Object Security.Principal.SecurityIdentifier('S-1-5-18')
$users  = New-Object Security.Principal.SecurityIdentifier('S-1-5-32-545')
foreach ($item in @($dir) + (Get-ChildItem $dir | ForEach-Object FullName)) {
    $isDir = (Get-Item $item).PSIsContainer
    $acl = if ($isDir) { New-Object Security.AccessControl.DirectorySecurity } else { New-Object Security.AccessControl.FileSecurity }
    $acl.SetAccessRuleProtection($true, $false)
    $acl.SetOwner($admins)
    $inh = if ($isDir) { 'ContainerInherit,ObjectInherit' } else { 'None' }
    $acl.AddAccessRule((New-Object Security.AccessControl.FileSystemAccessRule($admins, 'FullControl', $inh, 'None', 'Allow')))
    $acl.AddAccessRule((New-Object Security.AccessControl.FileSystemAccessRule($system, 'FullControl', $inh, 'None', 'Allow')))
    $acl.AddAccessRule((New-Object Security.AccessControl.FileSystemAccessRule($users, 'ReadAndExecute', $inh, 'None', 'Allow')))
    Set-Acl -Path $item -AclObject $acl
}

Write-Host ''
Write-Host 'Promail instalado.' -ForegroundColor Green
Write-Host 'Abra o Promail no menu Iniciar e adicione a sua conta: só precisa do email e da palavra-passe.'
Write-Host 'Depois, em Ficheiro > Informações, preencha o seu nome, cargo, departamento e telefone (aparecem na assinatura).'
