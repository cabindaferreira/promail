# Promail — instalação num PC Windows 10/11.
# Executar como ADMINISTRADOR, na pasta onde estão:
#   Promail.msi, atualizar-promail.ps1, instalar-promail.ps1
#   (+ policies.json, promail-logo.png e pacote.txt, só no pacote de uma empresa)
#
#   Clique direito em "Iniciar" > "Terminal (Admin)" e depois:
#   powershell -ExecutionPolicy Bypass -File .\instalar-promail.ps1
#
# O que faz:
#   1. Instala (ou actualiza) o Promail para todos os utilizadores do PC, sem perguntas.
#   2. SÓ se a pasta trouxer policies.json (pacote de uma empresa, ex.: Promail-Procenter.zip):
#      copia o perfil da empresa (servidores, assinaturas, aviso legal, logótipo) para
#      C:\ProgramData\Promail\ — só os administradores o podem alterar; o Promail recusa-o se
#      outra pessoa o puder mudar. Sem policies.json (Promail-instalacao.zip) o Promail fica livre:
#      qualquer conta (Gmail, Outlook.com, qualquer empresa), sem nada bloqueado, e um perfil que
#      o PC já tenha não é tocado.
#   3. Põe a atualização automática (tarefa agendada "Promail - atualizar", ver atualizar-promail.ps1),
#      que instala sempre o mesmo pacote (o de uma empresa continua a ser o dessa empresa).
#
# Modo gráfico de segurança (só para PCs onde a janela não abre, fica preta/com riscos, ou em
# Ambiente de Trabalho Remoto): desenha a janela pelo processador em vez da placa gráfica.
# Gasta bastante mais processador, por isso NÃO usar nos PCs que funcionam bem.
#   powershell -ExecutionPolicy Bypass -File .\instalar-promail.ps1 -ModoGrafico seguro
#   powershell -ExecutionPolicy Bypass -File .\instalar-promail.ps1 -ModoGrafico normal   (desfaz)
# Com -ModoGrafico, o script só muda o modo (não reinstala).

param(
    [ValidateSet('seguro', 'normal')]
    [string]$ModoGrafico
)

$ErrorActionPreference = 'Stop'
$here = Split-Path -Parent $MyInvocation.MyCommand.Path

$admin = ([Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()).IsInRole(
    [Security.Principal.WindowsBuiltInRole]::Administrator)
if (-not $admin) { Write-Host 'Execute este script como Administrador.' -ForegroundColor Red; exit 1 }

if ($ModoGrafico) {
    # WGPU_FORCE_FALLBACK_ADAPTER=1: o Promail desenha com o renderizador de software do Windows (WARP).
    if ($ModoGrafico -eq 'seguro') {
        [Environment]::SetEnvironmentVariable('WGPU_FORCE_FALLBACK_ADAPTER', '1', 'Machine')
        Write-Host 'Modo gráfico de segurança LIGADO para todos os utilizadores deste PC.' -ForegroundColor Green
    } else {
        [Environment]::SetEnvironmentVariable('WGPU_FORCE_FALLBACK_ADAPTER', $null, 'Machine')
        Write-Host 'Modo gráfico normal (placa gráfica) reposto.' -ForegroundColor Green
    }
    Write-Host 'Feche o Promail (também no ícone junto ao relógio), termine a sessão do Windows e volte a entrar.'
    exit 0
}

$empresa = Test-Path (Join-Path $here 'policies.json')
$precisa = @('Promail.msi', 'atualizar-promail.ps1')
if ($empresa) { $precisa += 'promail-logo.png' }
foreach ($f in $precisa) {
    if (-not (Test-Path (Join-Path $here $f))) { Write-Host "Falta o ficheiro $f nesta pasta." -ForegroundColor Red; exit 1 }
}

# 1. Programa
Write-Host 'A instalar o Promail…'
$log = Join-Path $env:TEMP 'promail-install.log'
$p = Start-Process msiexec.exe -Wait -PassThru -ArgumentList @('/i', "`"$(Join-Path $here 'Promail.msi')`"", '/qn', '/norestart', 'ALLUSERS=1', '/l*v', "`"$log`"")
if ($p.ExitCode -notin 0, 3010) { Write-Host "A instalação falhou (código $($p.ExitCode)). Registo: $log" -ForegroundColor Red; exit $p.ExitCode }

# Dono: Administradores; ninguém além de Administradores e SYSTEM pode alterar.
function Protect-AdminOnly([string]$dir) {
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
        # .NET directamente (Set-Acl falha quando o módulo de segurança não carrega, ex.: lançado a partir do PowerShell 7).
        (Get-Item -LiteralPath $item).SetAccessControl($acl)
    }
}
# 2. Perfil da empresa (só no pacote de uma empresa), em C:\ProgramData\Promail.
$dir = Join-Path $env:ProgramData 'Promail'
New-Item -ItemType Directory -Force -Path $dir | Out-Null
if ($empresa) {
    Copy-Item -Force (Join-Path $here 'policies.json') (Join-Path $dir 'policies.json')
    Copy-Item -Force (Join-Path $here 'promail-logo.png') (Join-Path $dir 'promail-logo.png')
}
# 2b. Só no pacote de uma empresa: o antivírus do Windows (Defender) deixa de analisar os
#    ficheiros de dados do Promail a cada gravação. Quando o correio descarregado cresce (vários
#    GB), essa análise tornava cada leitura do disco lentíssima e o Promail ficava parado (o mesmo
#    que a Microsoft manda fazer para os .pst/.ost do Outlook). Os anexos continuam a ser
#    analisados quando são abertos ou guardados fora do Promail.
if ($empresa) {
    try {
        Add-MpPreference -ExclusionProcess @("$env:ProgramFiles\Promail\promail.exe", "$env:ProgramFiles\Promail\promail-cli.exe") -ErrorAction Stop
        Add-MpPreference -ExclusionPath @('C:\Users\*\AppData\Roaming\Promail', 'C:\Users\*\Documents\Promail', 'C:\Users\*\OneDrive*\Documents\Promail', 'C:\Users\*\OneDrive*\Documentos\Promail') -ErrorAction Stop
        Write-Host 'Antivírus: os dados do Promail já não são analisados a cada gravação.' -ForegroundColor Green
    } catch {
        Write-Warning ('Não foi possível ajustar o Defender (outro antivírus?): ' + $_.Exception.Message)
    }
}

# pacote.txt: o pacote que a atualização automática descarrega (o da empresa, ou o livre).
# Um PC com pacote de empresa só muda para o livre se o livre for instalado à mão.
$pacote = if (Test-Path (Join-Path $here 'pacote.txt')) { (Get-Content (Join-Path $here 'pacote.txt') -Raw).Trim() } else { 'Promail-instalacao.zip' }
Set-Content -Path (Join-Path $dir 'pacote.txt') -Value $pacote -Encoding ASCII

# 3. Atualização automática: tarefa agendada (SYSTEM) que instala versões novas do GitHub com o
#    Promail fechado — ao ligar o PC e às 07:30, 13:00 e 19:30.
$upd = Join-Path $env:ProgramData 'Promail'
New-Item -ItemType Directory -Force -Path $upd | Out-Null
Copy-Item -Force (Join-Path $here 'atualizar-promail.ps1') (Join-Path $upd 'atualizar-promail.ps1')
if (Test-Path (Join-Path $here 'versao.txt')) {
    Copy-Item -Force (Join-Path $here 'versao.txt') (Join-Path $upd 'versao.txt')
}
Protect-AdminOnly $upd
$action = New-ScheduledTaskAction -Execute 'powershell.exe' -Argument ('-NoProfile -NonInteractive -ExecutionPolicy Bypass -WindowStyle Hidden -File "' + (Join-Path $upd 'atualizar-promail.ps1') + '"')
$boot = New-ScheduledTaskTrigger -AtStartup
$boot.Delay = 'PT2M'
$triggers = @($boot) + @('07:30', '13:00', '19:30' | ForEach-Object { New-ScheduledTaskTrigger -Daily -At $_ })
$settings = New-ScheduledTaskSettingsSet -StartWhenAvailable -RunOnlyIfNetworkAvailable -ExecutionTimeLimit (New-TimeSpan -Hours 1) -AllowStartIfOnBatteries -DontStopIfGoingOnBatteries
$principal = New-ScheduledTaskPrincipal -UserId 'SYSTEM' -LogonType ServiceAccount -RunLevel Highest
Register-ScheduledTask -TaskName 'Promail - atualizar' -Action $action -Trigger $triggers -Settings $settings -Principal $principal -Description 'Instala as versões novas do Promail (GitHub cabindaferreira/promail) com o Promail fechado.' -Force | Out-Null
# Quem usa o PC pode INICIAR a tarefa (é o que o botão "Reiniciar e atualizar" do Promail faz),
# sem a poder alterar: instala como SYSTEM, sem pedir senha de administrador.
try {
    $svc = New-Object -ComObject 'Schedule.Service'; $svc.Connect()
    $svc.GetFolder('\').GetTask('Promail - atualizar').SetSecurityDescriptor('D:(A;;FA;;;SY)(A;;FA;;;BA)(A;;GRGX;;;AU)', 0)
} catch {
    Write-Warning ('Não foi possível deixar os utilizadores iniciar a atualização: ' + $_.Exception.Message)
}

Write-Host ''
Write-Host 'Promail instalado.' -ForegroundColor Green
Write-Host 'Abra o Promail no menu Iniciar e adicione a sua conta (Gmail, Outlook.com ou o email da sua empresa): normalmente basta o email e a palavra-passe.'
if ($empresa) {
    Write-Host 'Depois, em Ficheiro > Informações, preencha o seu nome, cargo, departamento e telefone (aparecem na assinatura).'
}
