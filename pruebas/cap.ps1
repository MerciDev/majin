param([int]$Id,[string]$Salida)
Add-Type -AssemblyName System.Drawing
Add-Type @'
using System; using System.Runtime.InteropServices;
public class W { [StructLayout(LayoutKind.Sequential)] public struct R { public int l,t,r,b; }
[DllImport("user32.dll")] public static extern bool SetProcessDpiAwarenessContext(IntPtr v);
[DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out R r);
[StructLayout(LayoutKind.Sequential)] public struct P { public int x,y; }
[DllImport("user32.dll")] static extern IntPtr WindowFromPoint(P p); [DllImport("user32.dll")] static extern IntPtr GetAncestor(IntPtr h,uint f);
public static bool Delante(IntPtr h, R r) { for (int i=1;i<8;i++) for (int j=1;j<8;j++) { P p; p.x=r.l+(r.r-r.l)*i/8; p.y=r.t+(r.b-r.t)*j/8; if (GetAncestor(WindowFromPoint(p),2)!=h) return false; } return true; }
[DllImport("user32.dll")] public static extern bool SetWindowPos(IntPtr h, IntPtr a, int x,int y,int w,int z,uint f); }
'@
[void][W]::SetProcessDpiAwarenessContext([IntPtr](-4))
$h=(Get-Process -Id $Id).MainWindowHandle
[void][W]::SetWindowPos($h,[IntPtr](-1),0,0,0,0,0x13); Start-Sleep -Milliseconds 400
$r=New-Object W+R; [void][W]::GetWindowRect($h,[ref]$r)
# Nunca se captura si otra ventana tapa la de prueba.
for($n=0; $n -lt 10 -and -not [W]::Delante($h,$r); $n++){ [void][W]::SetWindowPos($h,[IntPtr](-1),0,0,0,0,0x13); Start-Sleep -Milliseconds 200; [void][W]::GetWindowRect($h,[ref]$r) }
if(-not [W]::Delante($h,$r)){ (New-Object Drawing.Bitmap 760,475).Save($Salida,[Drawing.Imaging.ImageFormat]::Jpeg); exit }
$b=New-Object Drawing.Bitmap ($r.r-$r.l),($r.b-$r.t); [Drawing.Graphics]::FromImage($b).CopyFromScreen($r.l,$r.t,0,0,$b.Size)
$c=New-Object Drawing.Bitmap 760,([int](760*$b.Height/$b.Width)); $g=[Drawing.Graphics]::FromImage($c); $g.InterpolationMode='HighQualityBicubic'; $g.DrawImage($b,0,0,$c.Width,$c.Height)
$c.Save($Salida,[Drawing.Imaging.ImageFormat]::Jpeg)
