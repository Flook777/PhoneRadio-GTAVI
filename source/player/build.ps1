# Builds PhoneRadio.exe from PhoneRadio.cs with the compiler that is part of Windows. Downloads nothing.
$fx='C:\Windows\Microsoft.NET\Framework64\v4.0.30319'; $wm="C:\Program Files (x86)\Windows Kits\10\UnionMetadata\10.0.19041.0"
$refs=@("$fx\System.Runtime.dll","$fx\System.Runtime.InteropServices.WindowsRuntime.dll","$fx\System.Runtime.WindowsRuntime.dll","$fx\System.Threading.Tasks.dll","$wm\Windows.winmd","$PSScriptRoot\Microsoft.Web.WebView2.Core.dll","$PSScriptRoot\Microsoft.Web.WebView2.WinForms.dll",'System.Web.Extensions.dll','System.Windows.Forms.dll','System.Drawing.dll') | ForEach-Object {"/r:$_"}
$res='page.js','remote.html','Microsoft.Web.WebView2.Core.dll','Microsoft.Web.WebView2.WinForms.dll','WebView2Loader.dll' | ForEach-Object {"/resource:$PSScriptRoot\$_,$_"}
& "$fx\csc.exe" /nologo $res /codepage:65001 /target:winexe /platform:x64 "/out:$PSScriptRoot\PhoneRadio.exe" $refs "$PSScriptRoot\PhoneRadio.cs" "$PSScriptRoot\Ams.cs" "$PSScriptRoot\Player.cs" "$PSScriptRoot\Osd.cs" "$PSScriptRoot\Settings.cs" "$PSScriptRoot\Mod.cs"
"build exit $LASTEXITCODE"
