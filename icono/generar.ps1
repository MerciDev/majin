# Dibuja majin.ico: la M de los Majin en blanco sobre negro.
Add-Type -AssemblyName System.Drawing

function New-Puntos([double[]]$xy, [double]$e) {
    , [Drawing.PointF[]]$(for ($i = 0; $i -lt $xy.Count; $i += 2) { [Drawing.PointF]::new($xy[$i] * $e, $xy[$i + 1] * $e) })
}

function New-Png([int]$lado) {
    $e = $lado / 256
    $b = [Drawing.Bitmap]::new($lado, $lado)
    $g = [Drawing.Graphics]::FromImage($b)
    $g.SmoothingMode = 'AntiAlias'
    $g.PixelOffsetMode = 'HighQuality'
    $caja = [Drawing.RectangleF]::new(8 * $e, 8 * $e, 240 * $e, 240 * $e)
    $d = 116 * $e
    $f = [Drawing.Drawing2D.GraphicsPath]::new()
    $f.AddArc($caja.Left, $caja.Top, $d, $d, 180, 90)
    $f.AddArc($caja.Right - $d, $caja.Top, $d, $d, 270, 90)
    $f.AddArc($caja.Right - $d, $caja.Bottom - $d, $d, $d, 0, 90)
    $f.AddArc($caja.Left, $caja.Bottom - $d, $d, $d, 90, 90)
    $f.CloseFigure()
    $g.FillPath([Drawing.SolidBrush]::new([Drawing.Color]::FromArgb(255, 8, 8, 8)), $f)
    # Mitad izquierda en curvas Bézier (pie, pico, valle, punta y vuelta al pie); la derecha es su reflejo.
    $izq = 34, 200, 60, 164, 72, 112, 80, 48, 92, 84, 108, 110, 128, 126
    $bajo = 128, 200, 112, 176, 100, 154, 92, 124, 90, 156, 84, 182, 74, 200
    $espejo = {
        param($p)
        for ($i = $p.Count - 2; $i -ge 0; $i -= 2) { 256 - $p[$i]; $p[$i + 1] }
    }
    $m = [Drawing.Drawing2D.GraphicsPath]::new()
    $m.AddBeziers((New-Puntos $izq $e))
    $m.AddBeziers((New-Puntos (& $espejo $izq) $e))
    $m.AddLine((New-Puntos (222, 200) $e)[0], (New-Puntos (182, 200) $e)[0])
    $m.AddBeziers((New-Puntos (& $espejo $bajo) $e))
    $m.AddBeziers((New-Puntos $bajo $e))
    $m.CloseFigure()
    $g.FillPath([Drawing.Brushes]::White, $m)
    $g.Dispose()
    $s = [IO.MemoryStream]::new()
    $b.Save($s, [Drawing.Imaging.ImageFormat]::Png)
    , $s.ToArray()
}

$lados = 16, 20, 24, 32, 48, 64, 256
$png = @{}
foreach ($l in $lados) { $png[$l] = New-Png $l }
$w = [IO.BinaryWriter]::new([IO.File]::Create("$PSScriptRoot\majin.ico"))
$w.Write([uint16]0); $w.Write([uint16]1); $w.Write([uint16]$lados.Count)
$pos = 6 + 16 * $lados.Count
foreach ($l in $lados) {
    $w.Write([byte]($l % 256)); $w.Write([byte]($l % 256)); $w.Write([uint16]0)
    $w.Write([uint16]1); $w.Write([uint16]32); $w.Write([uint32]$png[$l].Length); $w.Write([uint32]$pos)
    $pos += $png[$l].Length
}
foreach ($l in $lados) { $w.Write([byte[]]$png[$l]) }
$w.Close()
