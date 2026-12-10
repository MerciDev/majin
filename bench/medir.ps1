# Suma la memoria de un proceso y de todos sus descendientes.
# Activa: conjunto de trabajo privado (la cifra del Administrador de tareas).
# Reservada: memoria privada total, incluida la que Windows ha sacado de la RAM.
param([Parameter(Mandatory)][int[]]$Id, [switch]$Detalle)

$todos = Get-CimInstance Win32_Process -Property ProcessId, ParentProcessId, CreationDate, Name, CommandLine
$hijos = $todos | Group-Object ParentProcessId -AsHashTable
$arbol = [System.Collections.Generic.List[object]]::new()
$cola = [System.Collections.Generic.Queue[object]]::new()
$todos | Where-Object ProcessId -in $Id | ForEach-Object { $cola.Enqueue($_) }
while ($cola.Count) {
    $p = $cola.Dequeue()
    if ($arbol.ProcessId -contains $p.ProcessId) { continue }
    $arbol.Add($p)
    # Windows reutiliza los PID: un hijo no puede ser anterior a su padre.
    foreach ($h in $hijos[[uint32]$p.ProcessId]) {
        if ($h.ProcessId -ne $p.ProcessId -and $h.CreationDate -ge $p.CreationDate) { $cola.Enqueue($h) }
    }
}
$perf = @{}
Get-CimInstance Win32_PerfRawData_PerfProc_Process -Property IDProcess, WorkingSetPrivate, PrivateBytes |
    ForEach-Object { $perf[[int]$_.IDProcess] = $_ }
$filas = foreach ($p in $arbol) {
    $m = $perf[[int]$p.ProcessId]
    [pscustomobject]@{
        Id = $p.ProcessId
        Tipo = if ($p.CommandLine -match '--type=([\w-]+)') { $Matches[1] } else { $p.Name }
        ActivaMB = [math]::Round($m.WorkingSetPrivate / 1MB)
        ReservadaMB = [math]::Round($m.PrivateBytes / 1MB)
    }
}
if ($Detalle) { $filas; return }
[pscustomobject]@{
    Procesos = $arbol.Count
    ActivaMB = ($filas | Measure-Object ActivaMB -Sum).Sum
    ReservadaMB = ($filas | Measure-Object ReservadaMB -Sum).Sum
}
