$ErrorActionPreference = 'Stop'
$projectRoot = Split-Path -Parent $PSScriptRoot
& node (Join-Path $PSScriptRoot 'version.mjs') check
if ($LASTEXITCODE -ne 0) { throw 'Release versions do not match.' }
$config = Get-Content -LiteralPath (Join-Path $projectRoot 'src-tauri/tauri.conf.json') -Raw | ConvertFrom-Json
$version = $config.version
$executableName = "$($config.mainBinaryName).exe"
$release = Join-Path $projectRoot 'build/target/release'
$packageName = "SuperClipboard-$version-windows-x64"
$destination = Join-Path $projectRoot "build/releases/$packageName"
$archive = Join-Path $projectRoot "build/releases/$packageName.zip"
foreach ($path in @($destination, $archive, "$archive.sha256")) {
  if (Test-Path -LiteralPath $path) { throw "Release already exists: $path. Use a new version number for the next release." }
}
foreach ($filename in @($executableName, 'WebView2Loader.dll')) {
  if (!(Test-Path -LiteralPath (Join-Path $release $filename))) { throw "Missing $filename. Run scripts/dev.ps1 -Build first." }
}
$executable = Get-Item -LiteralPath (Join-Path $release $executableName)
if ($executable.VersionInfo.ProductVersion -ne $version -or $executable.VersionInfo.FileVersion -ne $version) {
  throw "Executable version does not match $version. Rebuild before packaging."
}
# Create a fresh folder so a user's portable history is never included in a release.
New-Item -ItemType Directory -Path $destination | Out-Null
Copy-Item -LiteralPath $executable.FullName -Destination (Join-Path $destination $executableName)
Copy-Item -LiteralPath (Join-Path $release 'WebView2Loader.dll') -Destination $destination
[IO.File]::WriteAllText((Join-Path $destination 'portable.flag'), '')
$instructions = @"
SuperClipboard $version - Windows x64 portable

Extract this directory into a writable folder, then run $executableName.
Keep WebView2Loader.dll and portable.flag beside the executable.
Microsoft Edge WebView2 Runtime is required.

To update an existing portable installation, quit from the tray, copy the new
program files into the existing folder, and run $executableName. Keep the data
folder. This archive contains program files only; earlier builds remain in place.

The default Ctrl+Shift+Space opens the compact side panel. Click a clip or press
Enter to copy and close. Ctrl+Enter copies plain text. Escape dismisses the panel.
Each opening returns the list to the top, selects the newest clip, and focuses
search so you can type immediately or press Enter to copy the selected clip.
Use Up/Down to browse. After the last loaded clip, Down selects Load more clips;
Enter loads the next page and selects its first clip while keeping the panel open.
Search keeps keyboard focus during and after loading, so you can type immediately.
History Copy keeps the original block. Immediate matching GameViewer clipboard
echoes are filtered; normal copies from other apps still create separate blocks.
Both panels show saved PNG sizes and file sizes recorded when copied. Unavailable
sizes are labeled; totals with unknown file or folder sizes are marked partial.
Use Open main panel for the full library, Preferences, and archive tools.
Open Devices & sync from the main-panel toolbar on both computers. Under This
computer, enable optional LAN sharing and choose Save LAN settings. Under Add a
computer, choose Create a code on one computer and Use a code on the other.
Approve the request on the source, then choose Finish pairing on the receiver.
New copies sync automatically to approved computers while LAN sharing is on.
Pin/local-only changes and shared deletions also sync; offline peers retry.
Both computers need 0.1.9 or later for automatic sending in both directions.
Pairing joins a shared sync group. Approved computers introduce their other group
members automatically, so A-B and B-C also pairs A-C. Update all computers to
0.1.11 or later for group introductions. Members support direct sync and file
transfer when reachable. Remove stops sharing on this computer and blocks later
automatic introductions here; pair explicitly again to restore approval.
After using a fresh data folder or importing old history, open Recover this device
under This computer. Choose the original data/history.sqlite3 to restore its ID
and key at restart while keeping current history. Keep the old installation closed.
If its identity is lost, review and select specific local file clips, then approve
this replacement separately on each other computer. Both sides need 0.1.12 or
later for replacement recovery. Clip IDs and origins stay unchanged. A history
archive does not restore identity credentials or include file bytes.
Under Paired computers, Sync now checks for missed history. Network settings
contains the port and initial startup catch-up option. Connection details contains
each paired computer's address. Connection help & nearby discovery has setup
guidance. Back to clips or Escape returns to your history filters and selection.
Text/images and file references are shared. Copy a remote file/folder clip to
transfer its files to the local cache before copying. In the main panel, Download
saves a separate copy in a new folder under the location you choose. Both actions
show progress and support cancellation; verified cached files work offline.
Both computers need a build with file transfer. Local-only clips are excluded.
Allow the app through the firewall on your private network.
For Tailscale, use numeric 100.x IPv4 addresses with the configured TCP port
(default 45877). Enter addresses manually; both computers need 0.1.7 or later.
In Preferences, record a global shortcut or use Type shortcut for combinations
such as Alt+Space. Save preferences applies it; Cancel keeps the saved shortcut.
Under Preferences > System, turn on Start SuperClipboard when I sign in and
choose Save preferences. It starts in the tray when you sign in to Windows.
Startup is off by default. Turn it off and save to stop automatic launching.
After moving or updating a portable build, run the copy you want, leave startup
checked and save again to register its current executable location. This setting
applies to your Windows user and is not included in exported history.
Choose Quit from the tray menu to stop capture and exit.

History is saved in data/history.sqlite3 beside the executable. Use Export history
to create a single .scclip archive while the app runs. Import merges history.
Archives are unencrypted. File/folder clips reference the original locations.
"@
[IO.File]::WriteAllText((Join-Path $destination 'README.txt'), $instructions, [Text.UTF8Encoding]::new($false))
Compress-Archive -LiteralPath $destination -DestinationPath $archive
$checksum = (Get-FileHash -LiteralPath $archive -Algorithm SHA256).Hash.ToLowerInvariant()
[IO.File]::WriteAllText("$archive.sha256", "$checksum  $packageName.zip`n", [Text.UTF8Encoding]::new($false))
Write-Host "Portable package: $archive"
