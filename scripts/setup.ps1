param([switch]$Rust)
$ErrorActionPreference = 'Stop'
$projectRoot = Split-Path -Parent $PSScriptRoot
$projectEnv = Join-Path $projectRoot 'env'
New-Item -ItemType Directory -Force -Path $projectEnv | Out-Null
New-Item -ItemType Directory -Force -Path (Join-Path $projectEnv 'tmp') | Out-Null
$env:TEMP = Join-Path $projectEnv 'tmp'
$env:TMP = $env:TEMP
$env:CARGO_HOME = Join-Path $projectEnv 'cargo'
$env:RUSTUP_HOME = Join-Path $projectEnv 'rustup'
$env:CARGO_TARGET_DIR = Join-Path $projectRoot 'build/target'
$env:PLAYWRIGHT_BROWSERS_PATH = Join-Path $projectEnv 'playwright'
$env:PATH = "$(Join-Path $env:CARGO_HOME 'bin');$env:PATH"
Set-Location -LiteralPath $projectRoot
if ($Rust -and !(Test-Path (Join-Path $env:CARGO_HOME 'bin\cargo.exe'))) {
  $installer = Join-Path $projectEnv 'rustup-init.exe'
  Invoke-WebRequest 'https://win.rustup.rs/x86_64' -OutFile $installer
  & $installer -y --no-modify-path --profile minimal --default-toolchain stable
  if ($LASTEXITCODE -ne 0) { throw 'Rust installation failed.' }
}
$dependencyLink = Join-Path $projectRoot 'node_modules'
if (!(Test-Path -LiteralPath $dependencyLink)) {
  New-Item -ItemType Directory -Force -Path (Join-Path $projectEnv 'node_modules') | Out-Null
  New-Item -ItemType Junction -Path $dependencyLink -Target (Join-Path $projectEnv 'node_modules') | Out-Null
}
$link = Get-Item -LiteralPath $dependencyLink
if ($link.LinkType -ne 'Junction' -or [IO.Path]::GetFullPath($link.Target) -ne [IO.Path]::GetFullPath((Join-Path $projectEnv 'node_modules'))) {
  throw 'node_modules must be a junction to env/node_modules. Move any existing dependency directory yourself, then rerun setup.'
}
pnpm install --config.confirmModulesPurge=false --store-dir ./env/pnpm-store --modules-dir ./node_modules --virtual-store-dir ./node_modules/.pnpm
if ($LASTEXITCODE -ne 0) { throw 'Dependency installation failed.' }
Write-Host 'Dependencies and toolchain live in env/. Run scripts/dev.ps1 to start the desktop app.'
