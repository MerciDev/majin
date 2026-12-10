# Abre las mismas webs en cada navegador, con perfiles nuevos, y mide su memoria.
# Solo cierra los procesos que abre él.
param(
    [Parameter(Mandatory)][string]$Exe,
    [Parameter(Mandatory)][string]$Temporal,
    [int]$Rondas = 2,
    [int]$Espera = 75
)

$visible = 'https://es.wikipedia.org/wiki/Navegador_web'
$resto = @(
    'https://www.youtube.com/', 'https://github.com/zen-browser/desktop', 'https://elpais.com/',
    'https://developer.mozilla.org/es/', 'https://stackoverflow.com/questions', 'https://www.marca.com/',
    'https://www.amazon.es/'
)
$edge = "${env:ProgramFiles(x86)}\Microsoft\Edge\Application\msedge.exe"
$zen = "$env:ProgramFiles\Zen Browser\zen.exe"
$base = Join-Path $Temporal ("b" + (Get-Date -Format 'HHmmss'))

function New-Perfil($nombre) { (New-Item -ItemType Directory -Force (Join-Path $base $nombre)).FullName }

function Start-Caso($caso, $dir, $urls) {
    switch -Wildcard ($caso) {
        'Edge' {
            $a = @("--user-data-dir=$dir", '--no-first-run', '--no-default-browser-check', '--remote-debugging-port=9381')
            Start-Process $edge -ArgumentList ($a + ($urls ? $urls : 'about:blank')) -PassThru
        }
        'Zen' {
            # Como página de inicio: las direcciones recibidas por argumentos las abre en ventanas aparte.
            $inicio = ($urls ? $urls : 'about:blank') -join '|'
            @("user_pref(`"browser.startup.homepage`", `"$inicio`");", 'user_pref("browser.startup.page", 1);',
              'user_pref("zen.welcome-screen.seen", true);', 'user_pref("browser.aboutwelcome.enabled", false);',
              'user_pref("browser.shell.checkDefaultBrowser", false);',
              'user_pref("datareporting.policy.dataSubmissionPolicyBypassNotification", true);') | Set-Content "$dir\user.js"
            Start-Process $zen -ArgumentList '-no-remote', '-profile', $dir -PassThru
        }
        'Propio*' {
            $a = @('--datos', $dir)
            if ($caso -match 'sin') { $a += '--sin-limites' }
            if ($caso -match 'tope (\d)') { "{`"max_vivas`": $($Matches[1])}" | Set-Content "$dir\config.json" }
            # Aquí queda a la vista la última; en los otros, la primera.
            if ($urls) { $a += $urls[1..($urls.Count - 1)] + $urls[0] }
            $env:WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS = '--remote-debugging-port=9381'
            Start-Process $Exe -ArgumentList $a -PassThru
            $env:WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS = $null
        }
    }
}

function Get-Raices($dir) {
    @(Get-CimInstance Win32_Process -Filter "Name='msedge.exe' or Name='zen.exe' or Name='majin.exe'" |
        Where-Object { $_.CommandLine -and $_.CommandLine.Contains($dir) }).ProcessId
}

function Measure-Caso($caso, $ronda, $urls, $espera) {
    $dir = New-Perfil "$($caso -replace '\W','')$ronda"
    $null = Start-Caso $caso $dir $urls
    Start-Sleep $espera
    # Edge y Zen se relanzan al abrirse: se localizan por su perfil temporal.
    $ids = Get-Raices $dir
    $m = & "$PSScriptRoot\medir.ps1" -Id $ids
    $cargadas = '-'
    if ($caso -ne 'Zen') {
        try { $cargadas = @(Invoke-RestMethod http://127.0.0.1:9381/json -TimeoutSec 5 | ForEach-Object { $_ } |
            Where-Object { $_.type -eq 'page' -and $_.url -like 'http*' }).Count } catch {}
    }
    foreach ($i in $ids) { taskkill /PID $i /T /F *> $null }
    Start-Sleep 4
    [pscustomobject]@{ Caso = $caso; Ronda = $ronda; Webs = @($urls).Where({ $_ }).Count; Cargadas = $cargadas
        Procesos = $m.Procesos; ActivaMB = $m.ActivaMB; ReservadaMB = $m.ReservadaMB }
}

$r = foreach ($c in 'Propio', 'Edge', 'Zen') { Measure-Caso $c 0 $null 25 }
$r += foreach ($n in 1..$Rondas) {
    foreach ($c in 'Propio sin límites', 'Edge', 'Zen', 'Propio tope 5', 'Propio tope 2') {
        Measure-Caso $c $n (@($visible) + $resto) $Espera
    }
}
$r | Export-Csv "$PSScriptRoot\resultados.csv" -Encoding utf8
$r | Format-Table -AutoSize | Out-String -Width 160
