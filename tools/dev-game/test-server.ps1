<#
.SYNOPSIS
    Servidor de TESTE isolado: banco em memória, porta própria, sem UPnP nem IP público.

.DESCRIPTION
    start  : monta a pasta de teste (server.toml a partir de config/server.example.toml, content/
             e mapa/ copiados do repositório), sobe o arcantia-server escondido, grava o PID em
             srv.pid e mostra o fingerprint. Não toca em builds\server nem no banco de ninguém.
    stop   : encerra SÓ o PID gravado em srv.pid, depois de conferir que é um arcantia-server.exe.
    status : diz se o PID gravado ainda está vivo e mostra o fim do log.

    Ajustes feitos no modelo (o script falha se algum não for encontrado):
      bind = "127.0.0.1:<Port>"  upnp = false  discover_public_ip = false  [database] mode = "memory"

    Agentes em paralelo: cada um usa a porta registrada no quadro (.claude/coordenacao/quadro.md) e passa
    -Port em start, status e stop. Porta diferente de 17777 = pasta própria (%TEMP%\arcantia-teste-<porta>),
    então o srv.pid de um nunca é o do outro. O portal de contas fica na mesma porta TCP (reserva: porta + 1).

.EXAMPLE
    powershell -NoProfile -ExecutionPolicy Bypass -File tools/dev-game/test-server.ps1 start
    powershell -NoProfile -ExecutionPolicy Bypass -File tools/dev-game/test-server.ps1 start -Fresh -Pvp pvp
    powershell -NoProfile -ExecutionPolicy Bypass -File tools/dev-game/test-server.ps1 stop
    powershell -NoProfile -ExecutionPolicy Bypass -File tools/dev-game/test-server.ps1 start -Port 17980 -Fresh
    powershell -NoProfile -ExecutionPolicy Bypass -File tools/dev-game/test-server.ps1 stop -Port 17980
#>
param(
    [Parameter(Position = 0)][ValidateSet('start', 'stop', 'status')][string]$Action = 'status',
    # Pasta do servidor de teste (fora do repositório e de builds\). Padrão: %TEMP%\arcantia-teste na porta
    # 17777 e %TEMP%\arcantia-teste-<porta> nas outras.
    [string]$Dir = '',
    # arcantia-server.exe; padrão: $env:CARGO_TARGET_DIR ou builds\target\ do repositório (release, depois debug).
    [string]$Exe = '',
    [int]$Port = 17777,
    # Opcional: no_pvp, pvp ou pvp_enforced.
    [string]$Pvp = '',
    # Apaga e recria server.toml, content\, mapa\ e data\ da pasta de teste.
    [switch]$Fresh,
    # Copia também os exemplos de config\mods para mods\.
    [switch]$Mods
)
$ErrorActionPreference = 'Stop'
if (-not $Dir) {
    $Dir = if ($Port -eq 17777) { Join-Path $env:TEMP 'arcantia-teste' } else { Join-Path $env:TEMP "arcantia-teste-$Port" }
}
$root = (Resolve-Path (Join-Path $PSScriptRoot '..\..')).Path
$pidFile = Join-Path $Dir 'srv.pid'
$log = Join-Path $Dir 'srv.log'
$errLog = Join-Path $Dir 'srv.err.log'

function Get-TestServer {
    if (-not (Test-Path -LiteralPath $pidFile)) { return $null }
    $id = [int](Get-Content -LiteralPath $pidFile -Raw).Trim()
    $p = Get-Process -Id $id -ErrorAction SilentlyContinue
    if ($null -eq $p -or $null -eq $p.Path -or $p.Path -notmatch 'arcantia-server(\.exe)?$') { return $null }
    return $p
}

function Find-ServerExe {
    if ($Exe) {
        if (-not (Test-Path -LiteralPath $Exe)) { throw "Não existe: $Exe" }
        return (Resolve-Path -LiteralPath $Exe).Path
    }
    $targets = @()
    if ($env:CARGO_TARGET_DIR) { $targets += $env:CARGO_TARGET_DIR }
    $targets += (Join-Path $root 'builds/target')
    foreach ($t in $targets) {
        foreach ($kind in 'release', 'debug') {
            $candidate = Join-Path $t "$kind\arcantia-server.exe"
            if (Test-Path -LiteralPath $candidate) { return $candidate }
        }
    }
    throw 'arcantia-server.exe não encontrado. Compile com: cargo build --release -p arcantia-server (ou passe -Exe).'
}

function New-TestConfig {
    $example = Get-Content -LiteralPath (Join-Path $root 'config\server.example.toml') -Raw -Encoding UTF8
    $edits = @(
        @('(?m)^bind = "[^"]*"', "bind = `"127.0.0.1:$Port`""),
        @('(?m)^upnp = true', 'upnp = false'),
        @('(?m)^discover_public_ip = true', 'discover_public_ip = false'),
        @('(?m)^mode = "managed"', 'mode = "memory"')
    )
    if ($Pvp) { $edits += , @('(?m)^pvp_mode = "[^"]*"', "pvp_mode = `"$Pvp`"") }
    foreach ($e in $edits) {
        if ($example -notmatch $e[0]) { throw "Modelo mudou: não achei $($e[0]) em config\server.example.toml" }
        $example = $example -replace $e[0], $e[1]
    }
    $utf8 = New-Object System.Text.UTF8Encoding $false
    [System.IO.File]::WriteAllText((Join-Path $Dir 'server.toml'), $example, $utf8)
}

switch ($Action) {
    'status' {
        $p = Get-TestServer
        if ($p) { "rodando: PID $($p.Id), pasta $Dir, porta $Port" } else { "parado (pasta $Dir)" }
        if (Test-Path -LiteralPath $log) { Get-Content -LiteralPath $log -Tail 8 }
    }
    'stop' {
        $p = Get-TestServer
        if ($null -eq $p) { "nenhum servidor de teste rodando (pasta $Dir)"; break }
        Stop-Process -Id $p.Id -Force -Confirm:$false
        Remove-Item -LiteralPath $pidFile -Force -Confirm:$false
        "servidor de teste encerrado (PID $($p.Id))"
    }
    'start' {
        if (Get-TestServer) { throw "Já rodando (PID em $pidFile). Use: test-server.ps1 stop" }
        $serverExe = Find-ServerExe
        if ($Fresh -and (Test-Path -LiteralPath $Dir)) {
            foreach ($item in 'server.toml', 'content', 'mapa', 'mods', 'data') {
                $path = Join-Path $Dir $item
                if (Test-Path -LiteralPath $path) { Remove-Item -LiteralPath $path -Recurse -Force -Confirm:$false }
            }
        }
        New-Item -ItemType Directory -Force -Path $Dir | Out-Null
        if (-not (Test-Path -LiteralPath (Join-Path $Dir 'server.toml'))) { New-TestConfig }
        foreach ($pair in @(@('config\content', 'content'), @('config\mapa', 'mapa'))) {
            $src = Join-Path $root $pair[0]
            $dst = Join-Path $Dir $pair[1]
            if ((Test-Path -LiteralPath $src) -and -not (Test-Path -LiteralPath $dst)) {
                Copy-Item -LiteralPath $src -Destination $dst -Recurse
            }
        }
        if ($Mods -and -not (Test-Path -LiteralPath (Join-Path $Dir 'mods'))) {
            Copy-Item -LiteralPath (Join-Path $root 'config\mods') -Destination (Join-Path $Dir 'mods') -Recurse
        }
        $p = Start-Process -FilePath $serverExe -ArgumentList @('--config', "`"$(Join-Path $Dir 'server.toml')`"") `
            -WorkingDirectory $Dir -RedirectStandardOutput $log -RedirectStandardError $errLog `
            -WindowStyle Hidden -PassThru
        Set-Content -LiteralPath $pidFile -Value $p.Id -Encoding ASCII
        $fingerprint = $null
        for ($i = 0; $i -lt 60 -and -not $fingerprint; $i++) {
            Start-Sleep -Seconds 1
            if ($p.HasExited) { break }
            if (Test-Path -LiteralPath $log) {
                $m = Select-String -LiteralPath $log -Pattern 'Fingerprint\s*:\s*([0-9a-fA-F]{64})' | Select-Object -First 1
                if ($m) { $fingerprint = $m.Matches[0].Groups[1].Value }
            }
        }
        if ($p.HasExited) {
            Remove-Item -LiteralPath $pidFile -Force -Confirm:$false
            Get-Content -LiteralPath $log, $errLog -ErrorAction SilentlyContinue | Select-Object -Last 20
            throw "O servidor fechou logo ao iniciar (código $($p.ExitCode)). Log: $log"
        }
        "servidor de teste: PID $($p.Id), 127.0.0.1:$Port (UDP jogo + TCP contas), banco em memória"
        "pasta: $Dir   log: $log"
        if ($fingerprint) { "fingerprint: $fingerprint" } else { "fingerprint ainda não apareceu no log; veja $log" }
    }
}
