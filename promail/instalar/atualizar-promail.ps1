# Promail — atualização automática (corre como SYSTEM, pela tarefa agendada "Promail - atualizar").
# Instalado pelo instalar-promail.ps1 em C:\ProgramData\Promail\ (só os administradores o podem alterar).
#
# 1. Pergunta ao GitHub qual é a última versão publicada do Promail (as pré-versões são ignoradas).
# 2. Se for MAIS RECENTE que a instalada (versao.txt) e o Promail estiver FECHADO, descarrega o
#    pacote deste PC (pacote.txt: Promail-instalacao.zip, ou o de uma empresa), confere o SHA-256 que o GitHub dá, e corre o instalar-promail.ps1 dele
#    (programa + perfil da empresa, se for o pacote de uma empresa).
# 3. Com o Promail aberto não faz nada: tenta outra vez na próxima execução da tarefa.
# Registo: C:\ProgramData\Promail\atualizacao.log

$ErrorActionPreference = 'Stop'
$Repo  = 'cabindaferreira/promail'
$Home_ = Join-Path $env:ProgramData 'Promail'
# O pacote deste PC (pacote.txt, escrito pelo instalar-promail.ps1): o livre, ou o de uma empresa.
$PacF  = Join-Path $Home_ 'pacote.txt'
$Asset = if (Test-Path $PacF) { (Get-Content $PacF -Raw).Trim() } else { 'Promail-instalacao.zip' }
if ($Asset -notmatch '^Promail-[A-Za-z0-9-]+\.zip$') { $Asset = 'Promail-instalacao.zip' }
$VerF  = Join-Path $Home_ 'versao.txt'
$Log   = Join-Path $Home_ 'atualizacao.log'

# promail-0.44.0-2 -> 0,44,0,2; compara número a número (nunca volta a uma versão anterior).
function Test-Newer([string]$new, [string]$old) {
    $a = @([regex]::Matches($new, '\d+') | ForEach-Object { [long]$_.Value })
    $b = @([regex]::Matches($old, '\d+') | ForEach-Object { [long]$_.Value })
    if ($b.Count -eq 0) { return $true }
    for ($i = 0; $i -lt [Math]::Max($a.Count, $b.Count); $i++) {
        $x = if ($i -lt $a.Count) { $a[$i] } else { 0 }
        $y = if ($i -lt $b.Count) { $b[$i] } else { 0 }
        if ($x -ne $y) { return ($x -gt $y) }
    }
    return $false
}

function Log([string]$m) {
    $line = '{0:yyyy-MM-dd HH:mm:ss}  {1}' -f (Get-Date), $m
    Add-Content -Path $Log -Value $line -Encoding UTF8
    if ((Get-Item $Log).Length -gt 512KB) {
        $keep = Get-Content $Log -Tail 500; Set-Content $Log $keep -Encoding UTF8
    }
}

try {
    [Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12
    $headers = @{ 'User-Agent' = 'Promail-atualizador'; 'Accept' = 'application/vnd.github+json' }
    $rel = Invoke-RestMethod -Uri "https://api.github.com/repos/$Repo/releases/latest" -Headers $headers -TimeoutSec 60
    $tag = [string]$rel.tag_name
    $have = if (Test-Path $VerF) { (Get-Content $VerF -Raw).Trim() } else { '' }
    if (-not (Test-Newer $tag $have)) { exit 0 }

    if (Get-Process -Name 'promail' -ErrorAction SilentlyContinue) {
        Log "Versão nova $tag (instalada: $have), mas o Promail está aberto: fica para a próxima."
        exit 0
    }

    $a = $rel.assets | Where-Object { $_.name -eq $Asset } | Select-Object -First 1
    if (-not $a) { Log "A versão $tag não tem ${Asset}: nada feito."; exit 0 }
    $want = ([string]$a.digest) -replace '^sha256:', ''
    if ($want -notmatch '^[0-9a-fA-F]{64}$') { Log "A versão $tag não tem SHA-256 no GitHub: nada feito."; exit 0 }

    $work = Join-Path $env:TEMP ('promail-' + [guid]::NewGuid().ToString('N'))
    New-Item -ItemType Directory -Path $work | Out-Null
    try {
        $zip = Join-Path $work $Asset
        # Já descarregado pelo próprio Promail (Ficheiro > Acerca, "Reiniciar e atualizar"), na pasta
        # de um utilizador: copiado primeiro para esta pasta só do SYSTEM e só usado se o SHA-256
        # for o que o GitHub dá; senão descarrega-se aqui.
        $got = ''
        foreach ($c in @(Get-ChildItem -Path (Join-Path $env:SystemDrive 'Users\*\AppData\Roaming\Promail\updates') -Filter $Asset -File -Force -ErrorAction SilentlyContinue)) {
            try {
                Copy-Item -LiteralPath $c.FullName -Destination $zip -Force
                $got = (Get-FileHash -Algorithm SHA256 $zip).Hash
                if ($got -eq $want.ToUpper()) { Log "A usar o $Asset de $tag já descarregado pelo Promail ($($c.FullName))."; break }
            } catch { }
            $got = ''
            Remove-Item -LiteralPath $zip -Force -ErrorAction SilentlyContinue
        }
        if (-not $got) {
            Invoke-WebRequest -Uri $a.browser_download_url -OutFile $zip -UseBasicParsing -TimeoutSec 900 -Headers @{ 'User-Agent' = 'Promail-atualizador' }
            $got = (Get-FileHash -Algorithm SHA256 $zip).Hash
        }
        if ($got -ne $want.ToUpper()) { Log "SHA-256 errado no $Asset de $tag ($got): apagado, nada instalado."; exit 1 }

        $dir = Join-Path $work 'kit'
        Expand-Archive -Path $zip -DestinationPath $dir
        $inst = Join-Path $dir 'instalar-promail.ps1'
        if (-not (Test-Path $inst)) { Log "O $Asset de $tag não traz instalar-promail.ps1."; exit 1 }

        Log "A instalar $tag (antes: $(if ($have) { $have } else { 'desconhecida' }))…"
        & powershell.exe -NoProfile -ExecutionPolicy Bypass -File $inst
        if ($LASTEXITCODE -ne 0) { Log "A instalação de $tag falhou (código $LASTEXITCODE)."; exit $LASTEXITCODE }
        Set-Content -Path $VerF -Value $tag -Encoding ASCII
        Log "Promail atualizado para $tag."
    } finally {
        Remove-Item -Recurse -Force $work -ErrorAction SilentlyContinue
    }
} catch {
    Log "Erro: $($_.Exception.Message)"
    exit 1
}
