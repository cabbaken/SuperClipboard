param([switch]$Web, [switch]$Build, [switch]$Test)
$ErrorActionPreference = 'Stop'
$projectRoot = Split-Path -Parent $PSScriptRoot
$projectEnv = Join-Path $projectRoot 'env'
$env:CARGO_HOME = Join-Path $projectEnv 'cargo'
$env:RUSTUP_HOME = Join-Path $projectEnv 'rustup'
$env:CARGO_TARGET_DIR = Join-Path $projectRoot 'build/target'
$env:PLAYWRIGHT_BROWSERS_PATH = Join-Path $projectEnv 'playwright'
New-Item -ItemType Directory -Force -Path (Join-Path $projectEnv 'tmp') | Out-Null
$env:TEMP = Join-Path $projectEnv 'tmp'
$env:TMP = $env:TEMP
$env:PATH = "$(Join-Path $env:CARGO_HOME 'bin');$env:PATH"
if (Test-Path (Join-Path $projectEnv 'mingw64\bin\gcc.exe')) {
  $env:PATH = "$(Join-Path $projectEnv 'mingw64\bin');$env:PATH"
  $env:RUSTUP_TOOLCHAIN = 'stable-x86_64-pc-windows-gnu'
}
Set-Location -LiteralPath $projectRoot
if ($Test) {
  pnpm test
  if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
  cargo test --manifest-path src-tauri/Cargo.toml --no-default-features --lib --test store --test sync
}
elseif ($Web -and $Build) { pnpm build }
elseif ($Web) { pnpm dev }
elseif ($Build) { pnpm desktop:build }
else { pnpm desktop:dev }
exit $LASTEXITCODE
