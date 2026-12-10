# En el Windows de GitHub: instala la versión 0.0.1 y espera a que se actualice sola.
$ErrorActionPreference = 'Stop'
$app = "$env:LOCALAPPDATA\Programs\Majin"
$clave = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\{7B0E3C52-5E0B-4C0E-9C86-3D1B6E5A4F21}_is1'
function Get-Version { (Get-Item "$app\majin.exe" -ErrorAction SilentlyContinue).VersionInfo.ProductVersion }
Start-Process (Resolve-Path 'target/portable/Majin-windows-x64-setup.exe').Path '/VERYSILENT /SUPPRESSMSGBOXES /NORESTART' -Wait
"antes: $(Get-Version)"
$p = Start-Process "$app\majin.exe" -PassThru
foreach ($n in 1..120) { if ((Get-Version) -and (Get-Version) -notlike '0.0.1*') { break }; Start-Sleep 1 }
"después: $(Get-Version)"
if ((Get-Version) -like '0.0.1*') { throw 'MAL: no se ha actualizado' }
if ($p.HasExited) { throw 'MAL: se ha cerrado al actualizarse' }
Start-Sleep 3
"lista de aplicaciones: $((Get-ItemProperty $clave).DisplayVersion)"
Stop-Process -Id $p.Id
Start-Sleep 4
$p = Start-Process "$app\majin.exe" -PassThru
Start-Sleep 10
if ($p.HasExited) { throw 'MAL: la nueva no se abre' }
$restos = Get-ChildItem $app -Filter 'majin.*-*.exe'
Stop-Process -Id $p.Id
if ($restos) { throw "MAL: quedan restos $restos" }
'bien: actualizado, abierto y sin restos'
