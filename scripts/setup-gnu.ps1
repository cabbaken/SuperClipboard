$ErrorActionPreference = 'Stop'
$projectRoot = Split-Path -Parent $PSScriptRoot
$projectEnv = Join-Path $projectRoot 'env'
$env:CARGO_HOME = Join-Path $projectEnv 'cargo'
$env:RUSTUP_HOME = Join-Path $projectEnv 'rustup'
$env:PATH = "$(Join-Path $env:CARGO_HOME 'bin');$env:PATH"
rustup toolchain install stable-x86_64-pc-windows-gnu --profile minimal
if ($LASTEXITCODE -ne 0) { throw 'GNU Rust toolchain installation failed.' }
$archive = Join-Path $projectEnv 'winlibs.7z'
$assetUrl = 'https://github.com/brechtsanders/winlibs_mingw/releases/download/16.2.0posix-14.0.0-ucrt-r2/winlibs-x86_64-posix-seh-gcc-16.2.0-mingw-w64ucrt-14.0.0-r2.7z'
if (!(Test-Path -LiteralPath $archive)) { Invoke-WebRequest $assetUrl -OutFile $archive }
$checksumFile = Join-Path $projectEnv 'winlibs.sha256'
Invoke-WebRequest ($assetUrl + '.sha256') -OutFile $checksumFile
$expected = (Get-Content -LiteralPath $checksumFile -Raw).Split(' ')[0].Trim()
$actual = (Get-FileHash -LiteralPath $archive -Algorithm SHA256).Hash
if ($actual -ne $expected) { throw 'MinGW checksum mismatch.' }
$sevenZip = Get-Command 7z -ErrorAction SilentlyContinue
if ($sevenZip) { $sevenZip = Get-Item -LiteralPath $sevenZip.Source }
if (!$sevenZip -and (Test-Path 'D:\Tools\7-Zip\7z.exe')) { $sevenZip = Get-Item 'D:\Tools\7-Zip\7z.exe' }
if (!$sevenZip) { throw '7-Zip is required to extract the portable MinGW toolchain.' }
& $sevenZip.FullName x $archive "-o$projectEnv" -y -bsp0 -bso0
if ($LASTEXITCODE -ne 0) { throw 'MinGW extraction failed.' }
Write-Host 'Portable GNU toolchain installed in env/. No system compiler installation was changed.'
