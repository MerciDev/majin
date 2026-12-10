# Títulos de las ventanas visibles de un proceso y de sus hijos.
param([int]$Id)
Add-Type @'
using System;using System.Text;using System.Collections.Generic;using System.Runtime.InteropServices;
public static class V{delegate bool F(IntPtr h,IntPtr p);[DllImport("user32.dll")]static extern bool EnumWindows(F f,IntPtr p);[DllImport("user32.dll")]static extern bool IsWindowVisible(IntPtr h);
[DllImport("user32.dll")]static extern uint GetWindowThreadProcessId(IntPtr h,out uint p);[DllImport("user32.dll",CharSet=CharSet.Unicode)]static extern int GetWindowText(IntPtr h,StringBuilder s,int n);[DllImport("user32.dll",CharSet=CharSet.Unicode)]static extern int GetClassName(IntPtr h,StringBuilder s,int n);
public static List<string> L(HashSet<uint> ids){var l=new List<string>();EnumWindows((h,p)=>{uint i;GetWindowThreadProcessId(h,out i);if(ids.Contains(i)&&IsWindowVisible(h)){var a=new StringBuilder(200);var b=new StringBuilder(200);GetWindowText(h,a,200);GetClassName(h,b,200);l.Add(a+" ["+b+"]");}return true;},IntPtr.Zero);return l;}}
'@
$ids=[Collections.Generic.HashSet[uint32]]::new(); [void]$ids.Add($Id)
$t=Get-CimInstance Win32_Process -Property ProcessId,ParentProcessId
1..3|%{ foreach($p in $t){ if($ids.Contains([uint32]$p.ParentProcessId)){ [void]$ids.Add([uint32]$p.ProcessId) } } }
[V]::L($ids) -join ' | '
