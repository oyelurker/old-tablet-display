$ErrorActionPreference = 'Stop'
$framework = Join-Path $env:WINDIR 'Microsoft.NET\Framework64\v4.0.30319'
$root = (Resolve-Path "$PSScriptRoot\..\..\..").Path
$out = Join-Path $root 'host\target\design'
New-Item -ItemType Directory -Force -Path $out | Out-Null
$refs = 'PresentationCore','PresentationFramework','WindowsBase' | ForEach-Object { "/r:$framework\WPF\$_.dll" }
& "$framework\csc.exe" /nologo /codepage:65001 /optimize+ /target:exe @refs "/r:$framework\System.Xaml.dll" "/win32icon:$root\assets\windows\app.ico" "/out:$out\Material.exe" "$PSScriptRoot\Material.cs"
if ($LASTEXITCODE) { throw 'Material preview build failed' }
