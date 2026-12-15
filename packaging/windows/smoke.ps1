# Run after package.py --test --previous-test and package.py --test.
$ErrorActionPreference = 'Stop'
$fixtures = Join-Path $PSScriptRoot '..\..\desktop\target\packaging-test'
$folder = Join-Path $env:LOCALAPPDATA 'Programs\OldTabletDisplayPackagingTest'
$key = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\OldTabletDisplayPackagingTest'
$links = @('DesktopDirectory','Programs') | ForEach-Object {
    Join-Path ([Environment]::GetFolderPath($_)) 'Old Tablet Display Packaging Test.lnk'
}
foreach ($path in @($folder,$key) + $links) {
    if (Test-Path -LiteralPath $path) { throw "Existing test installation at $path" }
}
function Invoke-TestSetup($file) {
    $process = Start-Process -FilePath $file -WindowStyle Hidden -ArgumentList '/S' -Wait -PassThru
    if ($process.ExitCode) { throw "Setup returned $($process.ExitCode)" }
}
$sentinel = Join-Path $folder 'unrelated-test.txt'
foreach ($version in '1.0.0-rc.0','1.0.0-rc.1') {
    Invoke-TestSetup "$fixtures\$version\old-tablet-display-$version-setup.exe"
    if ((Get-ItemProperty -LiteralPath $key).DisplayVersion -ne $version) { throw 'Wrong version' }
    foreach ($file in @("$folder\tools\adb\adb.exe","$folder\tools\viewer.apk","$folder\tablet-display-desktop.exe","$folder\THIRD-PARTY.txt") + $links) {
        if (!(Test-Path -LiteralPath $file)) { throw "Missing $file" }
    }
    if ($version -eq '1.0.0-rc.0') { Set-Content -LiteralPath $sentinel -Value 'keep' }
    if ((Get-Content -LiteralPath $sentinel) -ne 'keep') { throw 'Upgrade damaged unrelated file' }
    Write-Output "Installed $version"
}
Invoke-TestSetup "$folder\Uninstall.exe"
foreach ($path in @($key, "$folder\Uninstall.exe","$folder\tools","$folder\tablet-display-desktop.exe") + $links) {
    if (Test-Path -LiteralPath $path) { throw "Uninstall left $path" }
}
if ((Get-Content -LiteralPath $sentinel) -ne 'keep') { throw 'Uninstaller damaged unrelated file' }
Remove-Item -LiteralPath $sentinel
[IO.Directory]::Delete($folder, $false)
Write-Output 'Uninstall and unrelated file preservation passed'
