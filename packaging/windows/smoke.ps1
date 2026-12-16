# Run after package.py --test --previous-test and package.py --test.
param([ValidateSet('1.0.0-rc.0','1.0.0-rc.1')][string]$PreviousVersion = '1.0.0-rc.0')
$ErrorActionPreference = 'Stop'
$lock = Get-Content -Raw "$PSScriptRoot/../../desktop/viewer.lock.json" | ConvertFrom-Json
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
foreach ($version in $PreviousVersion,'1.0.0-beta.1') {
    $setup = "$fixtures\$version\old-tablet-display-$version-setup.exe"
    if ($version -ne $PreviousVersion) {
        # Simulate the running-app event. Silent setup must default to Cancel.
        $created = $false
        $open = [Threading.EventWaitHandle]::new($false, [Threading.EventResetMode]::AutoReset,
            'Local\OldTabletDisplay.Open.v1', [ref]$created)
        try {
            if (!$created) { throw 'Close Old Tablet Display before this test.' }
            $oldHash = (Get-FileHash "$folder\tablet-display-desktop.exe").Hash
            $cancel = Start-Process -FilePath $setup -WindowStyle Hidden -ArgumentList '/S' -Wait -PassThru
            if (!$cancel.ExitCode -or (Get-ItemProperty -LiteralPath $key).DisplayVersion -ne $PreviousVersion -or
                (Get-FileHash "$folder\tablet-display-desktop.exe").Hash -ne $oldHash) {
                throw 'Silent upgrade changed the running installation'
            }
            Write-Output 'Silent upgrade cancelled while app event was present'
        } finally {
            $open.Dispose()
        }
    }
    Invoke-TestSetup $setup
    if ((Get-ItemProperty -LiteralPath $key).DisplayVersion -ne $version) { throw 'Wrong version' }
    foreach ($file in @("$folder\tools\adb\adb.exe","$folder\tools\viewer.apk","$folder\tablet-display-desktop.exe","$folder\THIRD-PARTY.txt") + $links) {
        if (!(Test-Path -LiteralPath $file)) { throw "Missing $file" }
    }
    if ($version -eq $PreviousVersion) {
        Set-Content -LiteralPath $sentinel -Value 'keep'
    } else {
        if ((Get-FileHash "$folder\tools\viewer.apk").Hash -ne $lock.sha256) { throw 'Stale viewer after upgrade' }
        $built = Join-Path $PSScriptRoot '../../desktop/target/release/tablet-display-desktop.exe'
        if ((Get-FileHash "$folder\tablet-display-desktop.exe").Hash -ne (Get-FileHash $built).Hash) {
            throw 'Stale desktop executable after upgrade'
        }
    }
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
