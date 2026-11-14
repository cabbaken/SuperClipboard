# SuperClipboard

SuperClipboard is a local clipboard manager built with **Vue 3, TypeScript, Tauri 2, Rust, and SQLite**. It captures copies as blocks, keeps portable archives, synchronizes history between approved computers on a LAN, and transfers referenced files on demand.

The desktop code targets Windows, macOS, and Linux. Windows has build and native-runtime validation. The macOS universal build, package checks and core tests have passed; macOS desktop behavior and Linux still need platform testing. The browser edition shares the interface and archive format, with the clipboard access allowed by a browser.

## Try the Windows portable build

Extract `build/releases/SuperClipboard-0.1.14-windows-x64.zip` into a writable folder, then run `SuperClipboard-0.1.14.exe`. Keep these files together:

```text
SuperClipboard-0.1.14-windows-x64/
  SuperClipboard-0.1.14.exe
  WebView2Loader.dll
  portable.flag
```

Windows must have the **Microsoft Edge WebView2 Runtime** installed. The package contains the loader DLL, not the runtime itself. This prototype is unsigned.

The `portable.flag` file makes the app store its history at `data/history.sqlite3` beside the executable. SQLite may also create journal files in that directory while the app runs. Quit through the tray menu before moving or backing up the whole folder. Use **Export history** to create a single archive while the app is running.

If `portable.flag` is absent, the app uses Tauri's normal application-data directory. `SUPERCLIPBOARD_DATA_DIR` overrides either location when set.

## Try the macOS build

Extract `build/releases/SuperClipboard-0.1.14-macos-universal.zip` on a Mac, then move `SuperClipboard.app` into Applications. The app includes Apple Silicon and Intel executables. History is stored in the macOS app-data folder outside the app bundle.

This is an ad-hoc signed build for personal testing, without Developer ID signing or notarization. The ZIP's architecture, version, signature, checksum and executable permissions after extraction were verified. Native desktop/clipboard acceptance is still pending.

## What works now

- **History blocks:** desktop capture of plain text, available HTML/RTF representations, images saved as PNG, and ordered file/folder references. Every capture creates an event; identical payload bytes are shared in storage.
- **Image and file sizes:** both panels show saved PNG sizes, individual file sizes, and file totals. Missing sizes are labeled; totals with unknown file or folder sizes are marked partial.
- **Search and filters:** literal, case-insensitive substring search over complete plain text and file names/paths; filter by content type, source app, or pinned state. There is no image OCR or full-text token index yet.
- **Pinning and retention:** pinned clips survive automatic retention and “Clear unpinned history.” The default limit is 1,000 unpinned clips; setting it to `0` keeps them without a count limit.
- **Portable history:** export and import versioned `.scclip` SQLite archives. Imported events merge with existing history and appear in timestamp order.
- **Desktop access:** tray menu, single running instance, configurable global shortcut, and copying a selected block back to the clipboard.
- **Start at sign-in:** an optional desktop setting starts SuperClipboard in the tray when you sign in. It is off by default and belongs to this computer's user account.
- **Appearance:** neutral light and dark themes with a blue accent, stronger text contrast, and larger labels; system appearance and a background image processed locally.
- **Capture controls:** pause/resume and source-app exclusions. On Windows, the capture worker also respects supported clipboard markers that ask history managers to exclude content.
- **Browser edition:** manual text creation, image uploads, Paste/Read clipboard actions, local history, pinning, search, and the same import/export format.

The desktop worker listens for clipboard changes rather than continuously polling. Desktop database and payload work runs outside the UI thread. These are implementation choices; RAM usage, startup time, and capture latency have not been benchmarked.

## Using the app

1. Start SuperClipboard, then copy text, an image, or files in another app.
2. Open the compact **side panel** with **Ctrl+Shift+Space** on Windows/Linux or **Cmd+Shift+Space** on macOS. The tray menu also opens it if the shortcut is unavailable. Starting with 0.1.14, each opening returns to the top of Recent, selects the newest clip, and focuses search. Use **Open main panel** for the full library, preferences, and archive tools.
3. Search, then click a clip or press **Enter** to copy it and close the side panel. Use **Ctrl+Enter** for plain text. Paste normally in your target app. The shortcut toggles the side panel; Escape and clicking another window also dismiss it.

The side panel opens beside the editing caret on Windows when the active app exposes one; otherwise it opens beside the mouse pointer. It opens above or to the left when needed and stays within the monitor work area. It follows the saved appearance. The main panel keeps its full library layout. Export cancellation leaves no success notification; successful desktop saves show **History exported**, while the browser edition reports **History download started**.

Closing either desktop window hides it. Choose **Quit** from the tray menu to stop capture and exit. Use **Ctrl+Enter** (Cmd+Enter on macOS) to copy the selected clip as plain text when it has a text representation. Right-click a clip for Copy, Copy plain text, and Pin/Unpin; the main panel also offers Delete. Image clips show thumbnails directly in the list. Theme changes preview immediately in Preferences; Save preferences keeps the choice, and Cancel restores the saved appearance.

**Change the global shortcut:** open Preferences in the main panel, click the current shortcut, and press the new key combination. Include Ctrl, Alt, or the Windows/Command key. For combinations such as Alt+Space that open a native window menu during recording, click **Type shortcut** and enter the text `Alt+Space` instead. Click **Save preferences** to apply it immediately; Cancel keeps the saved shortcut. **Reset default** restores Ctrl/Cmd+Shift+Space. If registration fails, Preferences stays open with an error and the previous working shortcut stays active.

**Start automatically:** open **Preferences → System**, enable **Start SuperClipboard when I sign in**, and click **Save preferences**. It starts in the tray at sign-in; open either panel through the tray or global shortcut. Turn the option off and save to stop automatic launching. Cancel discards the change. On Windows this uses the current user's [Run entry](https://learn.microsoft.com/en-us/windows/win32/setupapi/run-and-runonce-registry-keys), with a quoted executable path and Task Manager's startup state. It starts after you sign in, rather than running as a system service before sign-in.

After moving or updating a portable build, run the executable you want, open Preferences, leave startup checked and save again to update the startup path. There is one SuperClipboard startup entry per Windows user. History import/export does not change it. Startup-check failures leave the rest of Preferences available; a failed save keeps the dialog open. macOS/Linux use the [Tauri autostart plugin](https://v2.tauri.app/plugin/autostart/) and still need platform runtime validation.

Both panels support Ctrl/Cmd+K for search and arrow keys to browse results. In the side panel, Down after the last loaded clip selects **Load more clips**; Enter loads the next page, selects its first clip, and keeps the panel open. Activating Load more returns keyboard focus to search immediately and keeps it there after loading, so you can type a new query without clicking the search box. The main panel also supports Ctrl/Cmd+N for a new clip and Ctrl/Cmd+, for preferences.

“Read clipboard” requests a capture explicitly. At startup, the desktop app can capture existing clipboard content, but the original copy time is unknown; that block is marked as a startup observation and ordered by the time it was observed.

Copying a history block keeps its original event and source metadata. Version 0.1.10 also filters matching clipboard rewrites from GameViewer and recognized RustDesk/TeamViewer owners for two seconds after a history Copy. Ordinary copies remain separate events. GameViewer's clipboard sharing can still create events on both computers when you copy in another app; disable that sharing or exclude GameViewer from capture if you do not want those events. See [history Copy and clipboard forwarding](docs/LAN-sync-protocol.md#history-copy-and-clipboard-forwarding) for the filter's limits.

### Files and folders

History stores references to the original locations, including file metadata when available. Displayed file sizes are recorded when copied; folder contents are not measured. Image sizes describe the saved PNG bytes. History does **not** embed file or folder contents. On desktop, **Copy files** publishes local references so a file manager can paste them. For a synced remote clip, it first transfers files to a verified local cache. It reports missing or changed sources rather than silently substituting different content. **Copy paths** remains available for copying original paths as text.

Synced or imported remote file references retain their source device and original path. Uncached transfer requires the originating approved device to be available; an archive alone does not contain those files.

### Source apps

Windows attribution uses the clipboard owner's process where the OS allows it. It can be unavailable, and the owner may be a helper process rather than the app name the user expects. Source-app filtering and exclusions operate on the recorded source identifier.

macOS and Linux capture currently records **Unknown** for the source app. Manually created clips and browser actions have their own explicit source labels.

## History and archives

The desktop database stores events separately from content payloads. Payloads use SHA-256 identifiers derived from their MIME type and bytes. This lets repeated copies remain separate blocks without storing the same payload repeatedly.

An exported `.scclip` file contains event metadata, pin/local-only flags, file references, and saved text/image payloads. It excludes application preferences and the receiving device's identity. Archives are ordinary, **unencrypted SQLite files**; someone with the file can read their contents.

Import validates the archive format, payload hashes, references, and supported limits before merging in a transaction. Re-importing the same event IDs does not create duplicate events. An existing local event wins, including its current pin and local-only state. The receiving device's retention setting applies after import, so old unpinned events may immediately be removed.

The **Local only** flag excludes a clip from LAN synchronization. Manual export still includes these clips. A previously shared clip sends a withdrawal on the next sync when made local-only; this does not erase backups or content already copied elsewhere.

Current limits:

| Item | Limit |
| --- | --- |
| Saved content representation | 32 MiB |
| Image dimensions | 50 million pixels |
| Imported archive | 256 MiB |
| Imported records | 100,000 events and 400,000 payloads |
| Default retention | 1,000 unpinned clips |

Content that exceeds a capture limit is rejected rather than deliberately truncated. These limits govern accepted data; they are not guarantees about peak memory during image decoding or archive validation.

## LAN connection and sync

Open **Devices & sync** from the main-panel toolbar on both desktop computers. Under **This computer**, choose a name, enable LAN sharing, and choose **Save LAN settings**. Under **Add a computer**, select **Create a code** on one computer and **Use a code** on the other. Share the code, approve the request on the source, then choose **Finish pairing** on the receiver. New copies then sync automatically to approved computers. Both computers need **0.1.9 or later** for automatic sending in both directions; **Sync now** remains available to check for missed history.

Starting with **0.1.11**, pairing joins a shared sync group. With A paired to B and B paired to C, A and C become paired automatically and appear in **Paired computers**. Introduced members show **Added through B** and support direct sync/file transfer when reachable. Update all group computers to 0.1.11 or later. **Remove** revokes a computer locally and blocks automatic reintroduction here; explicit approved pairing restores it. Other computers keep their own approvals and can still relay its history. See [automatically paired groups](docs/LAN-sync-protocol.md#automatically-paired-groups).

**Network settings** contains the port and **Sync existing history on startup** option. The checked default catches up retained history at launch; new copies sync automatically even when this option is unchecked. Enabling sharing or adding a paired computer also starts a catch-up exchange. Peer address changes are under **Connection details**; firewall/Tailscale guidance and discovery are under **Connection help & nearby discovery**. **Back to clips** or Escape returns to your previous filters and selection.

Accepted copies, pin/local-only changes, shared deletions and added archive records schedule a history exchange. Rapid changes are combined while an exchange is running. Offline peers retry with increasing delays up to roughly 30 seconds; idle sync workers do not repeatedly poll peers. Received changes can relay to other paired computers without creating duplicate events. Disabling sharing stops exchanges on this computer. Removing a peer stops direct connections here; other approved members can still relay shared history in either direction. Pending retry state is in memory; after restarting with startup catch-up unchecked, use **Sync now** or make another shared change to catch up retained history. Delivery latency over physical networks has not been benchmarked.

Connections are encrypted and tied to approved device keys. Nearby discovery does not grant trust. Use address entry when discovery is blocked, and update a paired device's address after its IP changes. Default ports are TCP `45877` and UDP `45878`; allow the app through the firewall on the private network. Sharing is disabled by default.

For Tailscale, update both computers to **0.1.7 or later** and enter numeric Tailscale IPv4 addresses with the configured TCP port, for example `100.101.102.103:45877`. The address check accepts the shared `100.64.0.0/10` range; older builds reject it. Pair by code with manual address entry, or update an existing peer's saved address. The current listener uses IPv4; MagicDNS hostnames are not accepted. See [Tailscale setup](docs/LAN-sync-protocol.md#tailscale-and-virtual-lans).

Text, HTML/RTF, PNG images and file references sync with their original event IDs and provenance. The current OS clipboard stays unchanged. Pin changes reconcile deterministically. Normal deletion, Clear Unpinned and retention stay local; **Delete on paired devices** retains a permanent deletion record for offline peers. Already received private copies stay protected.

History sync does not transfer file/folder bytes. **Copy files** requests them on demand and publishes local cache paths after verification. In the main panel, **Download** lets you choose a folder and saves a separate copy inside a new `SuperClipboard-<time>-<uuid>` subfolder. It preserves existing files and does not change the clipboard. Both actions show progress and support cancellation. Verified cache entries work offline. Copy's cache is limited to 2 GiB of file bytes and 100,000 entries; Download supports up to 16 GiB per transfer outside that cache.

Both computers need 0.1.6 or later for file transfer. The originating paired computer or an approved replacement must be online for uncached files. **Copy paths** and **Copy plain text** bypass transfer. See [LAN sync](docs/LAN-sync-protocol.md) and [Download, Copy, cache and transfer rules](docs/LAN-file-transfer.md). Browser companion connections remain unimplemented.

Starting with **0.1.12**, **Recover this device** under This computer restores an original database's ID/key at restart while keeping current history. If the original identity is lost, review and select specific local file clips, then approve this replacement separately on each paired computer. Old clip IDs/origins remain intact; names/IPs do not establish ownership and ordinary history import does not restore credentials. See [device recovery](docs/device-recovery.md).

## Development environment

Project dependencies, locally installed toolchains, dependency caches, test browsers, and temporary files live in **`env/`**. Compilation caches, build output, release packages, and test results live in **`build/`**. The root `node_modules` entry is a Windows junction, or a Unix symlink, to `env/node_modules`. Setup refuses to replace an unrelated existing dependency directory.

```text
env/
  node_modules/       JavaScript dependencies
  pnpm-store/         pnpm package store
  pnpm-cache/         pnpm cache
  pnpm-state/         pnpm state
  cargo/              Cargo downloads and tools
  rustup/             project-local Rust toolchains
  mingw64/            optional portable Windows GNU compiler
  playwright/         test browsers
  tmp/                temporary build files
build/
  target/             Rust compilation cache and output
  vite-cache/         Vite and Vitest cache
  dist/               production web interface
  releases/           portable release packages and checksums
  test-results/       browser test output
  screenshots/        visual inspection output
```

Node.js and pnpm are host prerequisites. This workspace used Node.js 24 and pnpm 11.19. The setup scripts install Rust into `env/` when requested and do not modify the user's PATH permanently. They do not install operating-system GUI libraries, WebView runtimes, or the MSVC toolchain.

## How to build

Run all commands below from the repository root. Install **Node.js 24** and **pnpm 11.19** first; these match the CI configuration. Check that both commands are available:

```text
node --version
pnpm --version
```

Desktop builds also need Rust and the platform's native build tools. The setup commands below install Rust into `env/` when requested. Browser builds only need Node.js and pnpm.

### Windows desktop

Use PowerShell. Set up the JavaScript dependencies and project-local Rust toolchain once:

```powershell
.\scripts\setup.ps1 -Rust
```

The standard build requires **MSVC C++ build tools and the Windows SDK**. For the portable GNU compiler alternative, install 7-Zip and run:

```powershell
.\scripts\setup-gnu.ps1
```

When `env/mingw64/bin/gcc.exe` exists, the development/build script automatically selects the GNU compiler and `stable-x86_64-pc-windows-gnu` Rust toolchain.

Build the release executable:

```powershell
.\scripts\dev.ps1 -Build
```

This command checks version consistency, type-checks the Vue/TypeScript source, builds the frontend into `build/dist/`, and compiles the desktop executable into `build/target/release/`. At version `0.1.11`, the executable is `build/target/release/SuperClipboard-0.1.11.exe`. Running the Windows app requires Microsoft Edge WebView2 Runtime.

### Package a Windows portable release

Choose an unused stable version **before building a new distributed release**. Existing packages are preserved, so the next-release example uses `0.1.15`:

```powershell
pnpm version:set 0.1.15
.\scripts\dev.ps1 -Build
.\scripts\package.ps1
```

`version:set` updates `package.json`, the Cargo manifest and lockfile, the Tauri version, and the executable name together. Rebuild after changing the version; the packager verifies the executable's embedded version. Use `pnpm version:check` to check the metadata separately.

The example produces:

```text
build/target/release/SuperClipboard-0.1.15.exe
build/releases/SuperClipboard-0.1.15-windows-x64/
build/releases/SuperClipboard-0.1.15-windows-x64.zip
build/releases/SuperClipboard-0.1.15-windows-x64.zip.sha256
```

The portable folder contains the executable, `WebView2Loader.dll`, `portable.flag`, and usage instructions. Packaging includes program files only and refuses to overwrite an existing release folder, ZIP, or checksum. The package is unsigned.

To update an existing portable installation, quit from the tray, copy the new executable and support files into the existing folder, and start the new versioned executable. Keep its `data/` folder. Use Export history to back up the database while the app runs.

The observed GNU release build emits a warning about multiple manifests in `.rsrc`; earlier Windows releases passed the isolated native smoke fixture. Release resource cleanup and signing remain future work.

### macOS desktop

On macOS, install the **Xcode Command Line Tools**:

```bash
xcode-select --install
```

Wait for installation to finish. Install Node.js 24 and pnpm 11, then run from an extracted source folder:

```bash
bash scripts/setup.sh --rust
bash scripts/build-macos.sh
```

The default builds a universal app for Apple Silicon and Intel. Use `bash scripts/build-macos.sh apple-silicon` or `bash scripts/build-macos.sh intel` for a single architecture. The script installs the needed Rust targets, builds `SuperClipboard.app`, checks its architecture/version/signature, and creates `build/releases/SuperClipboard-<version>-macos-universal.zip` plus its SHA-256 file. Existing release ZIPs are preserved. Extract the ZIP on a Mac and move `SuperClipboard.app` into Applications. History uses the macOS app-data folder outside the app bundle.

This build is **ad-hoc signed for personal testing**, without a Developer ID certificate or notarization. Public distribution needs the appropriate signing/notarization setup. The [Tauri macOS bundle](https://v2.tauri.app/distribute/macos-application-bundle/) and [signing](https://v2.tauri.app/distribute/sign/macos/) guides explain those options.

Windows can prepare the source and start a build on a remote Mac or macOS CI runner. It cannot create this native macOS bundle using the supported Windows toolchain. The `.app` build must run on macOS. The existing CI matrix compiles for its Mac runner; it does not upload downloadable app artifacts. The universal build and package checks passed on an Apple Silicon Mac on November 4. After a universal build, run `bash tests/macos-package.sh` to check the extracted ZIP, including rejection of a missing Intel slice. Desktop/clipboard runtime acceptance remains pending.

### Linux desktop

On Ubuntu 22.04, install the native libraries used by the CI configuration:

```bash
sudo apt-get update
sudo apt-get install -y libwebkit2gtk-4.1-dev libayatana-appindicator3-dev librsvg2-dev libxdo-dev libxcb1-dev
```

Then install the project dependencies and build:

```bash
bash scripts/setup.sh --rust
bash scripts/dev.sh --build
```

The frontend is written to `build/dist/`; the standalone desktop executable is written to `build/target/release/SuperClipboard-<version>`. The portable packaging script above targets Windows x64.

The source includes a Windows/macOS/Linux CI build matrix. Linux builds and native runtime behavior remain unvalidated. Linux clipboard behavior and global shortcuts, particularly on Wayland, still need platform testing.

### Browser build

On Windows:

```powershell
.\scripts\setup.ps1
.\scripts\dev.ps1 -Web -Build
```

On macOS/Linux:

```bash
bash scripts/setup.sh
pnpm build
```

Both paths type-check the frontend and write its production files to `build/dist/`. To serve that build locally:

```text
pnpm preview --port 1421
```

Open `http://127.0.0.1:1421/` for the main panel or `http://127.0.0.1:1421/?panel=side` for the side panel.

### Build cache and output

Rust compilation caches and binaries live in `build/target/`; Vite/Vitest cache lives in `build/vite-cache/`. `.cargo/config.toml` also sends direct Cargo commands to `build/target/`. Use the supplied scripts for desktop builds so the project-local toolchain and compiler environment are selected consistently.

## Development and tests

On Windows:

```powershell
.\scripts\dev.ps1          # desktop development
.\scripts\dev.ps1 -Web     # browser development at 127.0.0.1:1420
.\scripts\dev.ps1 -Test    # TypeScript and Rust tests
```

On macOS/Linux:

```bash
bash scripts/dev.sh         # desktop development
bash scripts/dev.sh --web   # browser development at 127.0.0.1:1420
bash scripts/dev.sh --test  # TypeScript and Rust tests
```

### Browser tests

Install the test browser into the project environment once:

```powershell
$env:PLAYWRIGHT_BROWSERS_PATH = Join-Path $PWD 'env/playwright'
pnpm exec playwright install chromium
pnpm test:e2e
```

On macOS/Linux:

```bash
export PLAYWRIGHT_BROWSERS_PATH="$PWD/env/playwright"
pnpm exec playwright install chromium
pnpm test:e2e
```

Playwright builds the production interface and serves it on `127.0.0.1:1421`. Test output stays in `build/test-results`. The October 9 validation for **0.1.3** passed **21 TypeScript tests, 14 Rust tests, and 32 Playwright tests**, followed by a Windows release build and package/checksum checks. The tests cover event/payload behavior, search, pins and retention, archive integrity, text/image/file-reference round trips, shortcuts, size labels, and keyboard pagination. Browser tests cover user flows, persistence, HTML display, and repeated concurrent writes from two tabs. If parallel browser startup times out, run `pnpm test:e2e --workers=1 --timeout=60000` with `PLAYWRIGHT_BROWSERS_PATH` set as above.

The **0.1.4** search-focus correction passed all **34 Playwright tests**, including typing after Load more, typing while a page is pending, stale-page rejection, and failure/retry focus. The Windows release build and executable/ZIP/checksum checks passed; all 39 previous release files retained their hashes. The native fixture was not repeated for this correction while the user's 0.1.3 app was running.

The packaged **0.1.3** executable previously passed an isolated native fixture with capture paused: saved PNG bytes and file sizes matched both panels, Down/Enter loaded 50 → 100 → 125 clips, and each page selected and focused its first new clip. Its package validation checked executable version, Windows x64 architecture, ZIP contents, checksum, and unchanged hashes for 33 previous release files. Release ZIPs contain program files only.

Earlier Windows builds passed the native smoke fixture for Tauri IPC, Rust SQLite operations, Unicode/source search, pinning, pause, browser/native archive interoperability, and portable data placement. These checks do not establish native clipboard fidelity for every source application; interactive copy/paste checks remain necessary.

October 11 LAN validation passed **21 TypeScript tests and 25 Rust tests**. A full **38-case browser run** passed, followed by all **five LAN browser regressions**, covering 39 distinct cases including the new LAN-error recovery case. Rust tests use actual encrypted TCP between isolated stores; browser tests mock native IPC. Light/dark LAN screens were visually inspected. Physical LAN/firewall/VPN behavior and macOS/Linux runtime remain unverified.

The **0.1.5 Windows release build and package checks passed**: matching executable versions, x64 architecture, four program-only ZIP entries and a matching SHA-256 checksum. All 12 pre-existing release program/archive files retained their hashes. The running 0.1.4 app/history was preserved, so the packaged native IPC/clipboard fixture was not rerun.

October 11 on-demand transfer validation passed **21 TypeScript tests, 41 Rust tests, and all 44 browser cases**. Actual encrypted TCP fixtures cover files/folders, integrity failures, source changes and privacy, cancellation/retry including cancellation before native job startup, offline/restart reuse, cache eviction/clipboard protection and owned crash cleanup. A Windows batch regression preserves mixed file/image representations. Browser IPC mocks cover both actions, publication failure/retry and side-panel completion. Light main-panel and dark side-panel progress layouts were inspected. Physical LAN, large-transfer/disk-exhaustion runtime and fresh packaged native clipboard paste remain unverified.

The **0.1.6 Windows release build and package checks passed**: matching executable versions, x64 architecture, four program-only ZIP entries and checksum `66efd89ad664854496e178a75e42cd51723c70d656dbc89ca9fd13dfd2ea9c6e`. All 18 pre-existing release program/archive/checksum files retained their hashes. The running 0.1.4 app/history was preserved.

The **0.1.7 Tailscale correction** passed 42 Rust, 21 TypeScript and all 44 browser cases. The new regression reproduced the old rejection, then verified shared-range boundaries, rejection of neighboring public ranges and invitation encoding. The Windows release build and package checks passed, with four program-only entries and matching versions/x64 architecture/checksum; all 24 earlier release files retained their hashes. Browser address-entry checks use mocked IPC; actual tailnet routing, firewall/access rules and native paste remain unverified.

The **0.1.8 interface cleanup** passed all 49 browser cases, 21 TypeScript tests and 42 Rust tests on October 12. Regressions reproduced the default preview overflow and single source-app row before the fixes. The final layout fits file actions at 1160×780 and 1160×748, with at least three complete source-app rows. Devices & sync tests cover grouped settings, pairing tabs/instructions, live approval, address/port changes, preserved forms/history filters, keyboard focus and 740×560 scrolling without horizontal overflow. Light/default and dark/minimum layouts were inspected. Device tests mock native IPC; packaged native/DPI acceptance remains unverified.

The **0.1.8 Windows release build and package checks passed**: matching executable versions, x64 architecture, four program-only ZIP entries and a matching SHA-256 checksum. All 30 previous release program/archive/checksum files retained their hashes. Running apps, history and the OS clipboard were preserved.

The **0.1.9 automatic sync** passed 47 Rust tests, 21 TypeScript tests and all 49 browser cases on October 12. New encrypted TCP fixtures use three isolated stores to check burst copies, mixed image/file references, relaying, idle quiescence, pin/local-only changes, shared deletion, offline retry, a stalled handshake, corrected peer addresses, LAN disable/re-enable, archive import and private-item exclusion. These tests do not require manual sync and do not touch the user's clipboard. Browser device IPC remains mocked; physical LAN/Tailscale latency and native clipboard acceptance remain unverified.

The **0.1.9 Windows release build and package checks passed**: matching executable versions, x64 architecture, four program-only ZIP entries and checksum `04a84e578df6356d29ee971b35b0c5e5067dde949ce44a8481c9572c5cc5218c`. All 36 earlier release program/archive/checksum files retained their hashes. Running apps, history and the OS clipboard were preserved.

The **0.1.10 history-Copy echo fix** passed 53 Rust tests, 21 TypeScript tests and all 49 browser cases on October 12. Pure regressions simulate synced-block Copy, markerless GameViewer text/image rewrites, equivalent PNG pixels, repeated echoes, expiry, ordinary identical copies, changed content, stale/foreign markers and explicit Read clipboard. Publication preparation covers plain text, original paths, images and mixed cached-file representations. Actual GameViewer/native clipboard behavior was not exercised; the running app, history and OS clipboard were preserved.

The **0.1.10 Windows release build and package checks passed**: matching executable versions, x64 architecture, four program-only ZIP entries and checksum `1d2e16fd45845f71cb0e2f10a037ccf4ad17cbfacc4b495380987574573ce643`. All 42 previous release program/archive/checksum files retained their hashes.

The **0.1.11 automatically paired groups** passed 65 Rust tests, 21 TypeScript tests and all 52 browser cases on October 14. Real encrypted fixtures discover complete groups of three/four computers without any clips and verify direct A–C history/file transfer after B goes offline. Tests cover metadata-only startup/name changes, persistent local removal and explicit re-pairing, key conflicts, saved addresses, old JSON frames and idle settling. Browser IPC mocks check introduced C's own actions/source label, legacy peers, preserved forms and long names. Default/minimum layouts were visually inspected. These tests preserve the user's running app, history and clipboard; physical LAN/Tailscale group behavior and native file paste remain unverified.

The **0.1.11 Windows release build and package checks passed**: matching executable versions, x64 architecture, four program-only ZIP entries and checksum `576eed0b9c8d93666938a46816e6820c8e10fbf492aa8e0c37518be7c4c0a3f8`. All 48 previous release program/archive/checksum files retained their hashes.

The **0.1.12 device recovery** passed 75 Rust, 21 TypeScript and 58 browser cases on October 14, followed by the Windows release build. Tests cover selective/paginated file grants, immutable references, private clips, credentials and restart preparation, preserved history, original-key reconnection with a changed port, independent replacement approvals, uncached transfers after restart and revocation mid-transfer. Browser IPC remains mocked; physical recovery, native restart and clipboard/file paste remain unverified. See [recovery validation](docs/device-recovery.md#validation).

The **0.1.12 Windows package checks passed**: matching executable versions, x64 architecture, four program-only ZIP entries and checksum `ac724bc272cf9ae18febac6ae0dd575954ec7775fc42c35f41aadb60e50ddd45`. All 54 prior release program/archive/checksum files retained their hashes.

The **0.1.13 sign-in startup option** passed 85 Rust tests, 21 TypeScript tests and all 66 browser cases on October 24. Startup tests use a mocked registry and desktop bridge to cover enabling/disabling, quoted Unicode/space-containing Windows paths, portable target refresh, Task Manager overrides, exact rollback after partial registration or failed persistence, Save/Cancel, keyboard use, read/save errors and the minimum window size in both themes. The desktop compile check passed. Real Windows sign-in and macOS/Linux startup remain unverified; the running app, history, OS clipboard and Windows startup entries were preserved.

The **0.1.13 Windows release build and package checks passed**: matching executable versions, x64 architecture, four program-only ZIP entries and checksum `04e3ed8c4a56d16b8fe9e301fe4dd84bc135389ca4da926879e34b9cd0a95d7c`. All 60 prior release program/archive/checksum files retained their hashes.

The **0.1.13 macOS universal build** passed on November 4 with 79 Rust tests (65 library + 7 store + 7 sync), 21 TypeScript tests, the production frontend and release compilation for ARM64 and x86_64. Native package tests verified the version/identifier, both architectures, an intentionally missing Intel slice, the ad-hoc signature and executable permissions after ZIP extraction, and exclusion of local history/build data. ZIP size is 8,700,812 bytes; SHA-256 is `826e3187fab9ba16b6fac39f1ea4e99640e5c546d54015ff547816e9cf1be6b4`. The app was not launched; clipboard, tray, shortcut, real LAN/file paste and startup behavior on macOS remain unverified. Windows release ZIP checksums were rechecked; Windows application suites were not rerun.

The **0.1.14 Windows side-panel fix** passed both regressions (retained scroll and a focus/refresh race), all 68 browser cases, and 21 TypeScript tests. The Windows build and portable package checks passed; ZIP SHA-256 is `1e8f5d9fc7b39726ab70b437fcdfc1c24b2edf63559b64caed9ae83a4d3b8b64`. Existing Windows and Mac release files retained their hashes. The physical hotkey was not retested, and the Mac package remains at 0.1.13.

The **0.1.14 macOS universal build** passed native compilation and extracted-package checks. The ZIP is 8,711,313 bytes, SHA-256 `fc4e7b144c58db2ae07dc11309e570ead1b2efbc988d39705a9e5a48942051ea`. Both copies were verified and the temporary build directory on the Mac was removed. No app runtime or core suites were rerun on macOS for this package.

## Browser behavior

The browser edition uses SQL.js for the SQLite format and persists database snapshots in IndexedDB. Writes are serialized with Web Locks; BroadcastChannel refreshes other open tabs. A current browser with these capabilities is required.

Browser clipboard reads need an explicit user action and a secure context, such as localhost during development. There is no background capture, global shortcut, or ability to publish real filesystem references. Browser storage can be cleared by the user or the browser, so export an archive when you need a durable backup.

## Implementation layout

| Location | Responsibility |
| --- | --- |
| `src/App.vue`, `src/style.css` | panel, blocks, preview, preferences, keyboard interaction |
| `src/domain/` | shared types, SQLite schema, browser history logic |
| `src/adapters/` | browser and Tauri storage/clipboard interfaces |
| `src-tauri/src/lan.rs`, `src-tauri/src/sync.rs`, `src-tauri/src/live_sync.rs`, `src/components/LanDevices.vue` | paired encrypted LAN transport, reconciliation, automatic scheduling and Devices UI |
| `src-tauri/src/transfer.rs`, `src/adapters/transfers.ts`, `src/components/FileTransferProgress.vue` | streamed file/folder Download, cached Copy, cancellation and cache protection |
| `src-tauri/src/store.rs` | native SQLite, retention, validation, import/export |
| `src-tauri/src/native.rs` | clipboard notifications, capture, native publishing |
| `src-tauri/src/desktop.rs` | Tauri commands, tray, shortcut, data location |
| `tests/`, `src-tauri/tests/` | browser and storage verification |
| `scripts/` | environment setup, development, native smoke fixture |

The original product and research documents remain design references. The current LAN implementation is documented separately in `docs/LAN-sync-protocol.md`.

## Next stages

Paired automatic history sync, manual/startup catch-up and on-demand file/folder Download and Copy are implemented. Physical LAN, native file-paste and cross-OS runtime validation remain necessary. Exact historical file snapshots, partial-transfer resume and encryption at rest are not implemented. Protocol 1 is a custom SuperClipboard protocol; it does not interoperate with LocalSend.

Other unfinished areas include native iOS/iPadOS integration, Wayland support, stronger source attribution outside Windows, encryption at rest, automatic paste into a target application, signed installers, and measured performance targets. The mobile web interface is a browser view, not a native background clipboard manager.
