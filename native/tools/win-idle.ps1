Add-Type -TypeDefinition @"
using System;
using System.Runtime.InteropServices;
public static class NgcIdle {
    [StructLayout(LayoutKind.Sequential)] struct LII { public uint cbSize; public uint dwTime; }
    [DllImport("user32.dll")] static extern bool GetLastInputInfo(ref LII p);
    public static uint Seconds() {
        LII l = new LII(); l.cbSize = (uint)Marshal.SizeOf(l);
        if (!GetLastInputInfo(ref l)) return 999999;
        return ((uint)Environment.TickCount - l.dwTime) / 1000;
    }
}
"@
[NgcIdle]::Seconds()
