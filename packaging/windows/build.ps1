# Build distributable Windows binaries without embedding the build user's paths.
$ErrorActionPreference = 'Stop'
$root = (Resolve-Path "$PSScriptRoot/../..").Path
$homeDir = [Environment]::GetFolderPath('UserProfile')
$cargoDir = if ($env:CARGO_HOME) { (Resolve-Path $env:CARGO_HOME).Path } else { Join-Path $homeDir '.cargo' }
$previous = $env:CARGO_ENCODED_RUSTFLAGS
$flags = @()
if ($previous) {
    $flags += $previous.Split([char]31)
} elseif ($env:RUSTFLAGS) {
    $flags += $env:RUSTFLAGS -split '\s+' | Where-Object { $_ }
}
# rustc uses the last matching prefix. Keep more specific roots last.
foreach ($entry in @(@($homeDir,'/user'), @($root,'/project'), @($cargoDir,'/cargo'))) {
    $flags += "--remap-path-prefix=$($entry[0])=$($entry[1])"
    $flags += "--remap-path-prefix=$($entry[0].Replace('\','/'))=$($entry[1])"
}
try {
    $env:CARGO_ENCODED_RUSTFLAGS = $flags -join [char]31
    foreach ($project in 'host','desktop') {
        cargo build --locked --release --manifest-path "$root/$project/Cargo.toml"
        if ($LASTEXITCODE) { throw "$project release build failed" }
    }
} finally {
    $env:CARGO_ENCODED_RUSTFLAGS = $previous
}
