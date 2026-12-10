# Manda una tecla solo a las páginas de la ventana indicada, sin tocar el teclado real.
param([int]$Id, [int]$Tecla)
Add-Type 'using System;using System.Text;using System.Runtime.InteropServices;public class T{public delegate bool F(IntPtr h,IntPtr l);[DllImport("user32.dll")]public static extern bool EnumChildWindows(IntPtr p,F f,IntPtr l);[DllImport("user32.dll",CharSet=CharSet.Unicode)]public static extern int GetClassName(IntPtr h,StringBuilder s,int n);[DllImport("user32.dll")]public static extern bool PostMessage(IntPtr h,uint m,IntPtr w,IntPtr l);[DllImport("user32.dll")]public static extern bool IsWindowVisible(IntPtr h);}'
$n = 0
[void][T]::EnumChildWindows((Get-Process -Id $Id).MainWindowHandle, { param($h, $l) $s = New-Object Text.StringBuilder 99; [void][T]::GetClassName($h, $s, 99); if ($s.ToString() -eq 'Chrome_WidgetWin_1' -and [T]::IsWindowVisible($h)) { [void][T]::PostMessage($h, 0x100, $Tecla, 1); [void][T]::PostMessage($h, 0x101, $Tecla, 0xC0000001); $script:n++ }; $true }, 0)
"teclas: $n"
