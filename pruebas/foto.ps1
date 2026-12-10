# Copia solo la ventana indicada, aunque otra la tape: nunca la pantalla.
param([int]$Id, [string]$Salida)
Add-Type -AssemblyName System.Drawing
Add-Type 'using System;using System.Runtime.InteropServices;public class V{[DllImport("user32.dll")]public static extern bool PrintWindow(IntPtr h,IntPtr d,uint f);[DllImport("user32.dll")]public static extern bool GetWindowRect(IntPtr h,out R r);[DllImport("user32.dll")]public static extern bool SetProcessDPIAware();public struct R{public int a,b,c,d;}}'
[void][V]::SetProcessDPIAware()
$h = (Get-Process -Id $Id).MainWindowHandle; $r = New-Object V+R; [void][V]::GetWindowRect($h, [ref]$r)
1..[int]($env:FOTOS ?? 1) | ForEach-Object {
  $b = New-Object Drawing.Bitmap ($r.c - $r.a), ($r.d - $r.b); $g = [Drawing.Graphics]::FromImage($b); $d = $g.GetHdc()
  [void][V]::PrintWindow($h, $d, 2); $g.ReleaseHdc($d); $b.Save("$Salida$_.png"); Start-Sleep -Milliseconds 60
}
