# SuperClipboard

SuperClipboard is a local clipboard manager built with **Vue 3, TypeScript, Tauri 2, Rust, and SQLite**. This is the Stage 1 prototype from the product design: capture copies as blocks, find them again, and move history between devices through a standalone archive.

The desktop code targets Windows, macOS, and Linux. The build and native runtime have been exercised on Windows in this workspace; macOS and Linux still need platform testing. The browser edition shares the interface and archive format, with the clipboard access allowed by a browser.

## Try the Windows portable build

Extract `env/build/SuperClipboard-0.1.2-windows-x64.zip` into a writable folder, then run `SuperClipboard-0.1.2.exe`. Keep these files together:

```text
SuperClipboard-0.1.2-windows-x64/
  SuperClipboard-0.1.2.exe
  WebView2Loader.dll
  portable.flag
```

Windows must have the **Microsoft Edge WebView2 Runtime** installed. The package contains the loader DLL, not the runtime itself. This prototype is unsigned.

The `portable.flag` file makes the app store its history at `data/history.sqlite3` beside the executable. SQLite may also create journal files in that directory while the app runs. Quit through the tray menu before moving or backing up the whole folder. Use **Export history** to create a single archive while the app is running.

If `portable.flag` is absent, the app uses Tauri's normal application-data directory. `SUPERCLIPBOARD_DATA_DIR` overrides either location when set.

## What works now

- **History blocks:** desktop capture of plain text, available HTML/RTF representations, images saved as PNG, and ordered file/folder references. Every capture creates an event; identical payload bytes are shared in storage.
- **Search and filters:** literal, case-insensitive substring search over complete plain text and file names/paths; filter by content type, source app, or pinned state. There is no image OCR or full-text token index yet.
- **Pinning and retention:** pinned clips survive automatic retention and “Clear unpinned history.” The default limit is 1,000 unpinned clips; setting it to `0` keeps them without a count limit.
- **Portable history:** export and import versioned `.scclip` SQLite archives. Imported events merge with existing history and appear in timestamp order.
- **Desktop access:** tray menu, single running instance, configurable global shortcut, and copying a selected block back to the clipboard.
- **Appearance:** neutral light and dark themes with a blue accent, stronger text contrast, and larger labels; system appearance and a background image processed locally.
- **Capture controls:** pause/resume and source-app exclusions. On Windows, the capture worker also respects supported clipboard markers that ask history managers to exclude content.
- **Browser edition:** manual text creation, image uploads, Paste/Read clipboard actions, local history, pinning, search, and the same import/export format.

The desktop worker listens for clipboard changes rather than continuously polling. Desktop database and payload work runs outside the UI thread. These are implementation choices; RAM usage, startup time, and capture latency have not been benchmarked.

## Using the app

1. Start SuperClipboard, then copy text, an image, or files in another app.
2. Open the compact **side panel** with **Ctrl+Shift+Space** on Windows/Linux or **Cmd+Shift+Space** on macOS. The tray menu also opens it if the shortcut is unavailable. Use **Open main panel** for the full library, preferences, and archive tools.
3. Search, then click a clip or press **Enter** to copy it and close the side panel. Use **Ctrl+Enter** for plain text. Paste normally in your target app. The shortcut toggles the side panel; Escape and clicking another window also dismiss it.

The side panel opens beside the editing caret on Windows when the active app exposes one; otherwise it opens beside the mouse pointer. It opens above or to the left when needed and stays within the monitor work area. It follows the saved appearance. The main panel keeps its full library layout. Export cancellation leaves no success notification; successful desktop saves show **History exported**, while the browser edition reports **History download started**.

Closing either desktop window hides it. Choose **Quit** from the tray menu to stop capture and exit. Use **Ctrl+Enter** (Cmd+Enter on macOS) to copy the selected clip as plain text when it has a text representation. Right-click a clip for Copy, Copy plain text, and Pin/Unpin; the main panel also offers Delete. Image clips show thumbnails directly in the list. Theme changes preview immediately in Preferences; Save preferences keeps the choice, and Cancel restores the saved appearance.

**Change the global shortcut:** open Preferences in the main panel, click the current shortcut, and press the new key combination. Include Ctrl, Alt, or the Windows/Command key. For combinations such as Alt+Space that open a native window menu during recording, click **Type shortcut** and enter the text `Alt+Space` instead. Click **Save preferences** to apply it immediately; Cancel keeps the saved shortcut. **Reset default** restores Ctrl/Cmd+Shift+Space. If registration fails, Preferences stays open with an error and the previous working shortcut stays active.

Both panels support Ctrl/Cmd+K for search and arrow keys to browse results. The main panel also supports Ctrl/Cmd+N for a new clip and Ctrl/Cmd+, for preferences.

“Read clipboard” requests a capture explicitly. At startup, the desktop app can capture existing clipboard content, but the original copy time is unknown; that block is marked as a startup observation and ordered by the time it was observed.

### Files and folders

History stores references to the original locations, including file metadata when available. It does **not** embed file or folder contents. On desktop, **Copy files** publishes those references so a file manager can paste them. It reports missing or changed files rather than silently substituting different content. **Copy paths** remains available for copying their text paths.

An archive imported on another computer can therefore show a file reference whose path is unavailable there. Transferring the underlying file is a future feature.

### Source apps

Windows attribution uses the clipboard owner's process where the OS allows it. It can be unavailable, and the owner may be a helper process rather than the app name the user expects. Source-app filtering and exclusions operate on the recorded source identifier.

macOS and Linux capture currently records **Unknown** for the source app. Manually created clips and browser actions have their own explicit source labels.

## History and archives

The desktop database stores events separately from content payloads. Payloads use SHA-256 identifiers derived from their MIME type and bytes. This lets repeated copies remain separate blocks without storing the same payload repeatedly.

An exported `.scclip` file contains event metadata, pin/local-only flags, file references, and saved text/image payloads. It excludes application preferences and the receiving device's identity. Archives are ordinary, **unencrypted SQLite files**; someone with the file can read their contents.

Import validates the archive format, payload hashes, references, and supported limits before merging in a transaction. Re-importing the same event IDs does not create duplicate events. An existing local event wins, including its current pin and local-only state. The receiving device's retention setting applies after import, so old unpinned events may immediately be removed.

The **Local only** flag records intent for future LAN sharing. All history currently remains local, and manual export includes clips carrying this flag. No network synchronization occurs in this version.

Current limits:

| Item | Limit |
| --- | --- |
| Saved content representation | 32 MiB |
| Image dimensions | 50 million pixels |
| Imported archive | 256 MiB |
| Imported records | 100,000 events and 400,000 payloads |
| Default retention | 1,000 unpinned clips |

Content that exceeds a capture limit is rejected rather than deliberately truncated. These limits govern accepted data; they are not guarantees about peak memory during image decoding or archive validation.

## Development environment

Project dependencies, locally installed toolchains, caches, builds, test output, and temporary files live in **`env/`**. The root `node_modules` entry is a Windows junction, or a Unix symlink, to `env/node_modules`. Setup refuses to replace an unrelated existing dependency directory.

```text
env/
  node_modules/       JavaScript dependencies
  pnpm-store/         pnpm package store
  pnpm-cache/         pnpm cache
  pnpm-state/         pnpm state
  cargo/              Cargo downloads and tools
  rustup/             project-local Rust toolchains
  mingw64/            optional portable Windows GNU compiler
  target/             Rust compilation output
  dist/               production web interface
  playwright/         test browsers
  test-results/       browser test output
  screenshots/        visual inspection output
  tmp/                temporary build files
  build/              portable release package
```

Node.js and pnpm are host prerequisites. This workspace used Node.js 24 and pnpm 11.19. The setup scripts install Rust into `env/` when requested and do not modify the user's PATH permanently. They do not install operating-system GUI libraries, WebView runtimes, or the MSVC toolchain.

### Windows

Run these from the project root in PowerShell:

```powershell
.\scripts\setup.ps1 -Rust
.\scripts\dev.ps1
```

The normal Windows build requires the MSVC C++ build tools and Windows SDK. If those are unavailable, the workspace also provides a portable GNU compiler setup. This path requires 7-Zip for extraction:

```powershell
.\scripts\setup-gnu.ps1
.\scripts\dev.ps1
```

The development script automatically selects the GNU Rust toolchain when `env/mingw64/bin/gcc.exe` exists. The observed GNU release build emits a warning about multiple manifests in `.rsrc`; it produces an executable that passed the isolated Windows native smoke test. Installer/signing and release resource cleanup remain future work.

Other commands:

```powershell
.\scripts\dev.ps1 -Web          # browser development server
.\scripts\dev.ps1 -Web -Build   # type-check and build browser assets
.\scripts\dev.ps1 -Build        # build the desktop executable
.\scripts\package.ps1          # package an existing Windows release build
.\scripts\dev.ps1 -Test         # TypeScript and Rust storage tests
```

The release executable is written to `env/target/release/SuperClipboard-0.1.2.exe`. Run `scripts/package.ps1` after the build to create `env/build/SuperClipboard-0.1.2-windows-x64/`, its ZIP, and a SHA-256 checksum. Packages contain program files only. The packager checks the executable's embedded version and refuses to overwrite an existing release folder or archive. Building alone does not create a signed installer.

Use a new version number for each distributed build. Before the next release, run `pnpm version:set 0.1.3`, then build and package again. This updates the JavaScript, Rust, Tauri, Cargo lockfile, and executable name together. `pnpm version:check` verifies they agree, and desktop builds run this check automatically.

To update an existing portable installation, quit from the tray, copy the new executable and support files into the existing folder, and start the new versioned executable. Keep the existing `data/` folder. Older releases are left in place; exporting history is the supported way to create a database backup.

### macOS and Linux

```bash
bash scripts/setup.sh --rust
bash scripts/dev.sh
```

Use `--web`, `--build`, or `--test` with `scripts/dev.sh` for the corresponding action. macOS needs the Xcode Command Line Tools. Linux needs the native Tauri/clipboard libraries; the CI configuration installs WebKitGTK 4.1, Ayatana AppIndicator, librsvg, libxdo, and libxcb development packages on Ubuntu 22.04.

The source includes a Windows/macOS/Linux CI build matrix. These macOS/Linux jobs have not been executed in this local session. Linux clipboard behavior and global shortcuts, particularly on Wayland, still require platform-specific validation and integration.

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

Playwright builds the production interface and serves it on `127.0.0.1:1421`. Test output stays in `env/test-results`. The current local run passed **9 TypeScript storage tests, 7 Rust storage tests, and 5 Playwright tests**. The storage tests cover event/payload behavior, search, pins and retention, archive integrity, and text/image/file-reference round trips. Browser tests cover user flows, persistence, HTML display, and repeated concurrent writes from two tabs.

The final Windows executable passed the isolated native smoke fixture, exercising Tauri IPC, Rust SQLite operations, Unicode/source search, pinning, pause, and browser/native archive interoperability. It also used `portable.flag` with a test database beside the executable. Capture stayed paused throughout this fixture, so it avoided reading or replacing the user's current clipboard. That check does not establish native clipboard fidelity for every source application; interactive copy/paste checks remain necessary.

## Browser behavior

The browser edition uses SQL.js for the SQLite format and persists database snapshots in IndexedDB. Writes are serialized with Web Locks; BroadcastChannel refreshes other open tabs. A current browser with these capabilities is required.

Browser clipboard reads need an explicit user action and a secure context, such as localhost during development. There is no background capture, global shortcut, or ability to publish real filesystem references. Browser storage can be cleared by the user or the browser, so export an archive when you need a durable backup.

## Implementation layout

| Location | Responsibility |
| --- | --- |
| `src/App.vue`, `src/style.css` | panel, blocks, preview, preferences, keyboard interaction |
| `src/domain/` | shared types, SQLite schema, browser history logic |
| `src/adapters/` | browser and Tauri storage/clipboard interfaces |
| `src-tauri/src/store.rs` | native SQLite, retention, validation, import/export |
| `src-tauri/src/native.rs` | clipboard notifications, capture, native publishing |
| `src-tauri/src/desktop.rs` | Tauri commands, tray, shortcut, data location |
| `tests/`, `src-tauri/tests/` | browser and storage verification |
| `scripts/` | environment setup, development, native smoke fixture |

The existing product and research documents remain the design references. This implementation adds source files without changing those documents.

## Next stages

The current version has no network service. The proposed LAN design—paired devices, manual/startup history synchronization, shared text/images, and LocalSend-style on-demand file/folder transfer—still needs protocol, authorization, conflict, and transfer implementation.

Other unfinished areas include native iOS/iPadOS integration, Wayland support, stronger source attribution outside Windows, encryption, automatic paste into a target application, signed installers, and measured performance targets. The mobile web interface is a browser view, not a native background clipboard manager.
