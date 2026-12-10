# Compila Majin sin dependencias externas y crea el zip portable y, si está Inno Setup 6, el instalador.
$ErrorActionPreference = 'Stop'
Set-Location $PSScriptRoot
$cargo = $env:CARGO_HOME ? $env:CARGO_HOME : "$HOME\.cargo"
$antes = $env:CARGO_ENCODED_RUSTFLAGS
$obra = $env:CARGO_TARGET_DIR ? $env:CARGO_TARGET_DIR : 'target'
# Con el motor de C dentro, y sin las rutas de este equipo en el ejecutable.
$env:CARGO_ENCODED_RUSTFLAGS = @('-Ctarget-feature=+crt-static', "--remap-path-prefix=$cargo=cargo", "--remap-path-prefix=$(rustc --print sysroot)=rust", "--remap-path-prefix=$PSScriptRoot=majin") -join [char]0x1f
try {
    cargo build --release --locked --target x86_64-pc-windows-msvc
    if ($LASTEXITCODE) { throw 'No se pudo compilar' }
} finally { $env:CARGO_ENCODED_RUSTFLAGS = $antes }
$null = New-Item -ItemType Directory -Force "$obra/portable"
$zip = "$obra/portable/Majin-windows-x64.zip"
Compress-Archive "$obra/x86_64-pc-windows-msvc/release/majin.exe" $zip -Force
$hechos = @($zip)
$inno = "${env:ProgramFiles(x86)}\Inno Setup 6\ISCC.exe"
if (Test-Path $inno) {
    $version = (Select-String '^version = "(.+)"' Cargo.toml | Select-Object -First 1).Matches.Groups[1].Value
    & $inno /Qp "/DVersion=$version" "/DPrograma=$(Resolve-Path "$obra/x86_64-pc-windows-msvc/release/majin.exe")" "/O$(Resolve-Path "$obra/portable")" instalador/majin.iss
    if ($LASTEXITCODE) { throw 'No se pudo crear el instalador' }
    $hechos += "$obra/portable/Majin-windows-x64-setup.exe"
}
Get-FileHash $hechos | Format-List Hash, Path
