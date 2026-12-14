# Run after :app:assembleRelease. Keep secrets out of Gradle, arguments and source.
[CmdletBinding()]
param(
    [string]$SigningDirectory = "$env:LOCALAPPDATA\old-tablet-display\signing",
    [string]$BuildTools = "$env:ANDROID_HOME\build-tools\35.0.0"
)
$ErrorActionPreference = 'Stop'
$release = Join-Path $PSScriptRoot 'app\build\outputs\apk\release'
$metadata = Get-Content -Raw -LiteralPath "$release\output-metadata.json" | ConvertFrom-Json
if ($metadata.applicationId -ne 'org.oldtabletdisplay.viewer' -or
    $metadata.variantName -ne 'release' -or $metadata.elements.Count -ne 1 -or
    $metadata.elements[0].outputFile -ne 'app-release-unsigned.apk') {
    throw 'Build a regular unsigned release without -PdesignPreview.'
}
$signer = Join-Path $BuildTools 'apksigner.bat'
$apk = Join-Path $release 'viewer.apk'
$temporary = Join-Path $release 'viewer.pending.apk'
$lock = Get-Content -Raw -LiteralPath "$PSScriptRoot\..\desktop\viewer.lock.json" | ConvertFrom-Json
$expected = $lock.certificateSha256
$secret = Get-Content -LiteralPath "$SigningDirectory\password.dpapi" | ConvertTo-SecureString
try {
    $env:OTD_VIEWER_SIGN_PASS = [Net.NetworkCredential]::new('', $secret).Password
    & $signer sign --ks "$SigningDirectory\viewer.p12" --ks-key-alias viewer --ks-pass env:OTD_VIEWER_SIGN_PASS --v4-signing-enabled false --out $temporary "$release\app-release-unsigned.apk"
    if ($LASTEXITCODE) { throw 'Signing failed.' }
} finally {
    Remove-Item Env:OTD_VIEWER_SIGN_PASS -ErrorAction SilentlyContinue
    $secret.Dispose()
}
$result = & $signer verify --verbose --print-certs $temporary
if ($LASTEXITCODE -or $result -notcontains "Signer #1 certificate SHA-256 digest: $expected") {
    throw 'APK verification failed or release certificate changed.'
}
$result
Move-Item -LiteralPath $temporary -Destination $apk -Force
$hash = Get-FileHash -LiteralPath $apk
$hash | Format-List
if ($hash.Hash -ne $lock.sha256) {
    Write-Warning 'Different APK bytes. Review version and digest before updating desktop/viewer.lock.json.'
}
