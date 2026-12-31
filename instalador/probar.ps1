# En el Windows de GitHub: instala, abre, actualiza encima y desinstala.
$ErrorActionPreference = 'Stop'
$setup = (Resolve-Path 'target/portable/Majin-windows-x64-setup.exe').Path
$app = "$env:LOCALAPPDATA\Programs\Majin"
$menu = "$env:APPDATA\Microsoft\Windows\Start Menu\Programs\Majin.lnk"
$clave = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\{7B0E3C52-5E0B-4C0E-9C86-3D1B6E5A4F21}_is1'
function Confirm-That($que, $si) { if (-not $si) { throw "MAL: $que" }; "bien: $que" }
function Install-Majin { (Start-Process $setup '/VERYSILENT /SUPPRESSMSGBOXES /NORESTART' -Wait -PassThru).ExitCode }
Confirm-That 'instala' ((Install-Majin) -eq 0)
Confirm-That 'programa' (Test-Path "$app\majin.exe")
Confirm-That 'menú Inicio' (Test-Path $menu)
$f = Get-ItemProperty $clave
Confirm-That "en la lista de aplicaciones: $($f.DisplayName) $($f.DisplayVersion)" ($f.DisplayName -eq 'Majin')
$p = Start-Process "$app\majin.exe" -PassThru
Start-Sleep 12
Confirm-That 'se abre' (-not $p.HasExited)
Confirm-That 'guarda junto al programa' (Test-Path "$app\datos")
$capaz = (Get-ItemProperty HKCU:\Software\RegisteredApplications).Majin
Confirm-That 'Windows lo tiene como navegador' ($capaz -and (Get-ItemProperty "HKCU:\$capaz\URLAssociations").https -eq 'MajinURL' -and (Get-ItemProperty "HKCU:\$capaz\FileAssociations").'.html' -eq 'MajinHTML')
$orden = (Get-Item HKCU:\Software\Classes\MajinURL\shell\open\command).GetValue('')
Confirm-That "abre enlaces: $orden" ($orden -eq "`"$app\majin.exe`" --abrir `"%1`"")
# El enlace va a la ventana abierta y la segunda se va.
$e = Start-Process "$app\majin.exe" '--abrir "http://127.0.0.1:9/enlace"' -PassThru
Confirm-That 'el enlace llega a la ventana abierta' ($e.WaitForExit(15000) -and @(Get-Process majin).Count -eq 1)
Stop-Process -Id $p.Id
Start-Sleep 4
Set-Content "$app\datos\marca.txt" hola
Confirm-That 'actualiza encima' ((Install-Majin) -eq 0)
Confirm-That 'conserva los datos al actualizar' (Test-Path "$app\datos\marca.txt")
$u = Start-Process "$app\unins000.exe" '/VERYSILENT /SUPPRESSMSGBOXES /NORESTART' -Wait -PassThru
Start-Sleep 3
Confirm-That 'desinstala' ($u.ExitCode -eq 0 -and -not (Test-Path "$app\majin.exe") -and -not (Test-Path $menu) -and -not (Test-Path $clave))
Confirm-That 'ya no es un navegador de Windows' (-not (Get-ItemProperty HKCU:\Software\RegisteredApplications).Majin -and -not (Test-Path HKCU:\Software\Classes\MajinURL) -and -not (Test-Path HKCU:\Software\Clients\StartMenuInternet\Majin))
Confirm-That 'conserva los datos si no se pide borrarlos' (Test-Path "$app\datos\marca.txt")
