# Compila Majin sin dependencias externas y crea el zip portable.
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
Get-FileHash $zip | Format-List Hash, Path
