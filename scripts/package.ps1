$ErrorActionPreference = 'Stop'
$projectRoot = Split-Path -Parent $PSScriptRoot
$version = (Get-Content -LiteralPath (Join-Path $projectRoot 'package.json') -Raw | ConvertFrom-Json).version
if ($version -notmatch '^\d+\.\d+\.\d+([.-][A-Za-z0-9.-]+)?$') { throw 'Invalid package version.' }
$release = Join-Path $projectRoot 'env/target/release'
$packageName = "SuperClipboard-$version-windows-x64"
$destination = Join-Path $projectRoot "env/build/$packageName"
foreach ($filename in @('superclipboard.exe', 'WebView2Loader.dll')) {
  if (!(Test-Path -LiteralPath (Join-Path $release $filename))) { throw "Missing $filename. Run scripts/dev.ps1 -Build first." }
}
New-Item -ItemType Directory -Force -Path $destination | Out-Null
Copy-Item -LiteralPath (Join-Path $release 'superclipboard.exe') -Destination $destination
Copy-Item -LiteralPath (Join-Path $release 'WebView2Loader.dll') -Destination $destination
[IO.File]::WriteAllText((Join-Path $destination 'portable.flag'), '')
$instructions = @'
SuperClipboard 0.1.0 - Windows x64 portable prototype

Extract this entire directory into a writable folder, then run superclipboard.exe.
Keep WebView2Loader.dll and portable.flag beside the executable.
Microsoft Edge WebView2 Runtime is required (normally already installed on Windows).

History is saved in data/history.sqlite3 beside the executable. Move the whole
directory to move the app and its history. Quit from the tray before moving it.
Ctrl+Shift+Space opens the panel. Closing the window leaves capture running.
Use the tray menu's Quit command to exit. Select a clip, Copy, then paste in your app.

Export creates one .scclip SQLite archive. Import merges it with your history.
Archives and the local database are unencrypted. File and folder clips contain
references, not file contents; those paths must still be available on this computer.

This Stage 1 prototype includes local history, text/images/file references, search,
pins, app filters, themes/backgrounds, pause/exclusions, and archive import/export.
LAN sharing, network file transfer, native mobile apps, and automatic paste are future work.
See the source README.md for setup, platform limitations, and validation coverage.
'@
[IO.File]::WriteAllText((Join-Path $destination 'README.txt'), $instructions, [Text.UTF8Encoding]::new($false))
$archive = Join-Path $projectRoot "env/build/$packageName.zip"
Compress-Archive -LiteralPath $destination -DestinationPath $archive -Force
$checksum = (Get-FileHash -LiteralPath $archive -Algorithm SHA256).Hash.ToLowerInvariant()
[IO.File]::WriteAllText("$archive.sha256", "$checksum  $packageName.zip`n", [Text.UTF8Encoding]::new($false))
Write-Host "Portable package: $archive"
