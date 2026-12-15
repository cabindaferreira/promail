# Promail - diagnóstico: porque é que o Promail não abre ou está lento neste PC.
# Não altera nada. Escreve o relatório no Ambiente de Trabalho: promail-diagnostico.txt
# Como usar: clique direito > "Executar com o PowerShell" (ou: powershell -ExecutionPolicy Bypass -File diagnostico-promail.ps1)
$ErrorActionPreference = 'SilentlyContinue'
$out = Join-Path ([Environment]::GetFolderPath('Desktop')) 'promail-diagnostico.txt'
$r = New-Object System.Collections.Generic.List[string]
function T($titulo) { $r.Add(''); $r.Add("=== $titulo ===") }
function L($texto) { $r.Add([string]$texto) }

L "Promail - diagnóstico  $(Get-Date -Format 'yyyy-MM-dd HH:mm:ss')"
T 'Windows'
$os = Get-CimInstance Win32_OperatingSystem
L "$($os.Caption) $($os.Version) build $($os.BuildNumber) ($($os.OSArchitecture))"
$cv = Get-ItemProperty 'HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion'
L "Versão: $($cv.DisplayVersion) UBR $($cv.UBR)"
L "Utilizador: $env:USERNAME  Administrador: $(([Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()).IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator))"

T 'Promail instalado'
$exe = $null
foreach ($p in @("$env:ProgramFiles\Promail\promail.exe", "$env:ProgramFiles\Promail\mailcraft.exe", "${env:ProgramFiles(x86)}\Promail\promail.exe")) {
  if (Test-Path $p) { $exe = $p; $f = Get-Item $p; L "$p  $($f.Length) bytes  $($f.LastWriteTime)  versão $($f.VersionInfo.ProductVersion)" }
}
if (-not $exe) { L 'promail.exe NÃO encontrado em Program Files (instalação falhou ou o antivírus removeu-o)' }
$sig = if ($exe) { Get-AuthenticodeSignature $exe } else { $null }
if ($sig) { L "Assinatura: $($sig.Status)" }
Get-ItemProperty 'HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\*', 'HKLM:\SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall\*' |
  Where-Object { $_.DisplayName -match 'Promail|MailCraft' } | ForEach-Object { L "Registado: $($_.DisplayName) $($_.DisplayVersion)" }
$pd = "$env:ProgramData\Promail"
if (Test-Path $pd) { Get-ChildItem $pd | ForEach-Object { L "ProgramData\Promail\$($_.Name)" } }

T 'Processos Promail/MailCraft a correr'
$procs = Get-Process | Where-Object { $_.ProcessName -match 'promail|mailcraft' }
if ($procs) { $procs | ForEach-Object { L "$($_.ProcessName) PID $($_.Id) janela='$($_.MainWindowTitle)' início $($_.StartTime)" } } else { L 'nenhum' }

T 'Antivírus'
Get-CimInstance -Namespace root/SecurityCenter2 -ClassName AntiVirusProduct | ForEach-Object { L "$($_.displayName) (estado $($_.productState))" }
$mp = Get-MpComputerStatus
if ($mp) { L "Defender: ativo=$($mp.AntivirusEnabled) tempo-real=$($mp.RealTimeProtectionEnabled)" }
Get-MpThreatDetection | Where-Object { ($_.Resources -join ' ') -match 'promail|mailcraft' } | ForEach-Object { L "Defender BLOQUEOU: $($_.Resources -join ', ') em $($_.InitialDetectionTime)" }
$sac = (Get-ItemProperty 'HKLM:\SYSTEM\CurrentControlSet\Control\CI\Policy').VerifiedAndReputablePolicyState
L "Smart App Control: $(switch ($sac) { 0 {'desligado'} 1 {'LIGADO (bloqueia programas sem assinatura)'} 2 {'em avaliação'} default {'não existe neste Windows'} })"

T 'Gráficos'
Get-CimInstance Win32_VideoController | ForEach-Object { L "$($_.Name)  driver $($_.DriverVersion) ($($_.DriverDate))" }
L "WGPU_FORCE_FALLBACK_ADAPTER (máquina) = $([Environment]::GetEnvironmentVariable('WGPU_FORCE_FALLBACK_ADAPTER','Machine'))"

T 'Erros do Windows sobre o Promail (últimos 14 dias)'
$ev = Get-WinEvent -FilterHashtable @{ LogName = 'Application'; StartTime = (Get-Date).AddDays(-14) } |
  Where-Object { $_.Message -match 'promail|mailcraft' } | Select-Object -First 12
if ($ev) { $ev | ForEach-Object { L "[$($_.TimeCreated)] $($_.ProviderName) id $($_.Id): $(($_.Message -split "`n")[0..3] -join ' | ')" } } else { L 'nenhum' }
$cg = Get-WinEvent -LogName 'Microsoft-Windows-CodeIntegrity/Operational' -MaxEvents 300 | Where-Object { $_.Message -match 'promail|mailcraft' } | Select-Object -First 5
$cg | ForEach-Object { L "CodeIntegrity [$($_.TimeCreated)] id $($_.Id): $(($_.Message -split "`n")[0])" }

T 'Desempenho (Promail lento)'
$cpu = (Get-CimInstance Win32_Processor | Measure-Object -Property LoadPercentage -Average).Average
L "Processador ocupado agora: $cpu %   núcleos: $((Get-CimInstance Win32_Processor | Measure-Object -Property NumberOfLogicalProcessors -Sum).Sum)"
L "Memória: total $([math]::Round($os.TotalVisibleMemorySize/1MB,1)) GB, livre $([math]::Round($os.FreePhysicalMemory/1MB,1)) GB"
$a = Get-Process | Where-Object { $_.ProcessName -match 'promail|mailcraft' }
$b = Get-Process -Name msedgewebview2 -ErrorAction SilentlyContinue
foreach ($p in @($a) + @($b)) { if ($p) { L "$($p.ProcessName) PID $($p.Id): memória $([math]::Round($p.WorkingSet64/1MB)) MB, processador $([math]::Round($p.CPU)) s, threads $($p.Threads.Count)" } }
L "Processos do Chat (msedgewebview2): $(@($b).Count), memória total $([math]::Round((@($b) | Measure-Object WorkingSet64 -Sum).Sum/1MB)) MB"
Get-Process | Sort-Object CPU -Descending | Select-Object -First 6 | ForEach-Object { L "Mais processador: $($_.ProcessName) $([math]::Round($_.CPU)) s, $([math]::Round($_.WorkingSet64/1MB)) MB" }
$docs = [Environment]::GetFolderPath('MyDocuments')
L "Documentos: $docs $(if ($docs -match 'OneDrive') { '<- DENTRO DO ONEDRIVE: o OneDrive sincroniza os dados do Promail a cada mudança (lento)' })"
foreach ($d in @("$env:APPDATA\Promail", (Join-Path $docs 'Promail'))) {
  if (Test-Path $d) {
    $s = (Get-ChildItem $d -Recurse -File -Force -ErrorAction SilentlyContinue | Measure-Object Length -Sum)
    L "$d : $([math]::Round($s.Sum/1GB,2)) GB em $($s.Count) ficheiros"
  }
}
Get-CimInstance Win32_LogicalDisk -Filter "DeviceID='C:'" | ForEach-Object { L "Disco C: livre $([math]::Round($_.FreeSpace/1GB,1)) GB de $([math]::Round($_.Size/1GB,1)) GB" }
Get-PhysicalDisk | ForEach-Object { L "Disco: $($_.FriendlyName) tipo $($_.MediaType) estado $($_.HealthStatus)" }
$pref = Get-MpPreference
L "Defender exclui processos: $(@($pref.ExclusionProcess | Where-Object { $_ -match 'promail' }) -join ', ')"
L "Defender exclui pastas: $(@($pref.ExclusionPath | Where-Object { $_ -match 'promail' }) -join ', ')"
$w = [Environment]::GetEnvironmentVariable('WGPU_FORCE_FALLBACK_ADAPTER','Machine') + [Environment]::GetEnvironmentVariable('WGPU_FORCE_FALLBACK_ADAPTER','User')
if ($w) { L 'MODO GRÁFICO DE SEGURANÇA LIGADO (WARP: o processador desenha a janela, muito mais lento). Desligar: instalar-promail.ps1 -ModoGrafico normal' }
foreach ($log in @("$env:APPDATA\Promail\promail.log")) {
  if (Test-Path $log) {
    $lentos = Select-String -Path $log -Pattern 'slow:|WARP' | Select-Object -Last 30
    L "Momentos lentos registados pelo Promail: $(@($lentos).Count)"
    $lentos | ForEach-Object { L $_.Line }
  }
}

T 'Registo do Promail (últimas linhas)'
foreach ($log in @("$env:APPDATA\Promail\promail.log", "$env:APPDATA\Promail\mailcraft.log", "$env:APPDATA\MailCraft\mailcraft.log")) {
  if (Test-Path $log) { L "--- $log"; Get-Content $log -Tail 40 | ForEach-Object { L $_ } }
}

if ($exe -and -not $procs) {
  T 'Teste de arranque'
  $p = Start-Process -FilePath $exe -PassThru
  Start-Sleep -Seconds 12
  $p.Refresh()
  if ($p.HasExited) { L "O Promail fechou sozinho em menos de 12 s (código $($p.ExitCode))" }
  else {
    $w = (Get-Process -Id $p.Id).MainWindowHandle
    L "O Promail está a correr (PID $($p.Id)); janela visível: $($w -ne 0)"
  }
  foreach ($log in @("$env:APPDATA\Promail\promail.log")) {
    if (Test-Path $log) { L "--- $log depois do teste"; Get-Content $log -Tail 25 | ForEach-Object { L $_ } }
  }
}

$r | Set-Content -Path $out -Encoding UTF8
Write-Host "Relatório escrito em: $out" -ForegroundColor Green
Write-Host 'Envie esse ficheiro ao suporte.'
Start-Sleep -Seconds 4
