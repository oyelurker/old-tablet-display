$ErrorActionPreference = 'Stop'
# Match the installed PnP package, never the user-editable friendly name.
$devices = @(Get-PnpDevice -Class Display -PresentOnly | Where-Object {
    $_.HardwareID -contains 'ROOT\MttVDD' -or $_.HardwareID -contains 'MttVDD'
})
if (!$devices.Count) { 'absent'; exit }
if ($devices.Count -ne 1) { 'ambiguous'; exit }
$d = $devices[0]
if ($d.ConfigManagerErrorCode -eq 22) { 'disabled'; exit }
if ($d.ConfigManagerErrorCode -ne 0) { 'fault'; exit }
$props = Get-PnpDeviceProperty -InstanceId $d.InstanceId -KeyName 'DEVPKEY_Device_DriverProvider','DEVPKEY_Device_DriverInfPath'
$provider = ($props | Where-Object KeyName -eq DEVPKEY_Device_DriverProvider).Data
$inf = ($props | Where-Object KeyName -eq DEVPKEY_Device_DriverInfPath).Data
if ($provider -ne 'MikeTheTech' -or $inf -notmatch '^oem\d+\.inf$') { 'unverified'; exit }
# Win32_PnPSignedDriver.IsSigned can be false for the SignPath catalog.
$hash = (Get-FileHash "$env:SystemRoot\INF\$inf").Hash
foreach ($file in Get-ChildItem "$env:SystemRoot\System32\DriverStore\FileRepository\mttvdd.inf_*\MttVDD.inf") {
    if ((Get-FileHash $file.FullName).Hash -ne $hash) { continue }
    $sig = Get-AuthenticodeSignature -LiteralPath (Join-Path $file.DirectoryName 'MttVDD.cat')
    if ($sig.Status -eq 'Valid' -and $sig.SignerCertificate.Subject -match '^CN=(SignPath Foundation|Microsoft Windows Hardware Compatibility Publisher),') {
        "ready $($d.InstanceId)"
        exit
    }
}
'unverified'
