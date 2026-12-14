$ErrorActionPreference = 'Stop'
$dir = Join-Path ([IO.Path]::GetTempPath()) ([guid]::NewGuid().ToString())
New-Item -ItemType Directory -Path $dir | Out-Null
$exe = Join-Path $dir 'VirtualDriverControl-2.0.1-x64.exe'
try {
    $ProgressPreference = 'SilentlyContinue'
    Invoke-WebRequest -UseBasicParsing -TimeoutSec 180 -Uri 'https://github.com/VirtualDrivers/Virtual-Display-Driver/releases/download/26.12.3/VirtualDriverControl-2.0.1-x64.exe' -OutFile $exe
    $lock = [IO.File]::OpenRead($exe)
    try {
        if ((Get-FileHash $exe).Hash -ne '875b905fdc1b4b589f99bf96cdfa31cb3b813e7755738645326cee80e275f1cc') { throw 'Unexpected installer digest' }
        $sig = Get-AuthenticodeSignature -LiteralPath $exe
        if ($sig.Status -ne 'Valid' -or $sig.SignerCertificate.Subject -notlike 'CN=SignPath Foundation,*') { throw 'Unexpected publisher' }
        $process = Start-Process -FilePath $exe -WorkingDirectory $dir -PassThru
    } finally { $lock.Dispose() }
    $process.WaitForExit()
    if ($process.ExitCode -ne 0) { throw 'Setup cancelled or failed' }
} finally {
    if (Test-Path -LiteralPath $exe) { Remove-Item -LiteralPath $exe }
    Remove-Item -LiteralPath $dir
}
