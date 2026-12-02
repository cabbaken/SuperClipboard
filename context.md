## Project Overview

SuperClipboard is a portable clipboard manager. Each copy is a block that can retain text, HTML/RTF, a PNG image, and ordered file/folder references together. Users retrieve blocks through search, app/type filters, pins, and a compact invocation panel. The selected stack is Vue 3 + TypeScript + Tauri 2 + Rust + SQLite; the browser edition uses SQL.js with the same archive format.

Context updated 2026-12-03, Asia/Shanghai. Repository branch: `main`; current source metadata and macOS universal release are `v0.1.15`, while the latest packaged Windows x64 release remains `v0.1.14`. Version 0.1.15 hides the macOS Dock icon (`LSUIElement = true` + `ActivationPolicy::Accessory`), switches the macOS menu bar icon to a 44×44 monochrome template image (`ed43c18`), and reduces WebView memory usage via binary IPC (`tauri::ipc::Response`), server-side downscaled PNG previews with a bounded LRU cache, offscreen thumbnail revocation, visible-window-only event delivery, and on-demand main/side WebView lifecycles with 60-second side-panel idle reclaim (`de1efbf`; release metadata `8ec7198`). Version 0.1.14 resets the side panel to the newest clip on each opening (`c2dd7a7`); 0.1.13 introduced optional start-at-sign-in (`f2708bf`). It retains 0.1.12 Recover this device: original ID/key restoration at restart or selected local-file recovery with separately approved replacement routes. Recovery core/tests: `726c58e`; UI: `0a9a3d2`; release metadata: `3cc436f`. It retains 0.1.11 automatically paired groups: A–B and B–C introduce A–C with normal paired history/file access. Group core/tests: `757452f`; UI/instructions: `7787032`; release metadata: `b7962ed`. It retains the 0.1.10 GameViewer history-Copy echo filter (`8d59f12`, release metadata `b6712dd`), automatic history sync from 0.1.9, the 0.1.8 main/Devices layout cleanup, Tailscale IPv4 connections and on-demand file/folder Download and cached Copy. Automatic sync core/tests are committed at `53f8117`, with UI instructions at `db733a4`; the original LAN core is at `db3e7b0`, with desktop UI/IPC at `072eb31`. Existing packaged releases 0.1.3–0.1.14 remain preserved. The earlier implementation release is `v0.1.2` at `cdbce1bf53298ff94dba0b6713270dd5b4493c90`. Image/file-size labels, side-panel keyboard pagination, separate build folder, build instructions, and the 0.1.4 search-focus correction remain complete. Current engineering objective: validate the delivered macOS 0.1.15 app at runtime (Dock absence, monochrome menu bar icon, WebView memory, shortcut, clipboard), package Windows 0.1.15 when Node/pnpm is available on Windows, and validate sign-in startup, recovery, automatic groups, clipboard forwarding, history sync, on-demand transfers and native file paste on physical desktop devices.

Source precedence: November 4 native macOS build/package/core-test evidence supersedes the earlier absence of a Mac build, while macOS desktop runtime remains unverified. Current code and October 24 startup validation supersede older startup behavior. October 14 group validation, October 12 echo-filter/automatic-sync/UI validation and October 11 LAN/transfer validation supersede the dated October 4–5 commits and initial October 3 implementation report where they differ. Historical results below remain attributed to their original run or commit; October 9 results identify the fresh suites, release build, and native/package checks. October 10 inspection confirmed Git history, release availability, version agreement, and ZIP hashes; no application tests, builds, or native QA were rerun for that October 10 documentation refresh. October 11 adds LAN history sync in 0.1.5, on-demand file transfer in 0.1.6 and the Tailscale IPv4 address correction in 0.1.7. October 12 adds the 0.1.8 main/Devices layout cleanup, 0.1.9 automatic history sync and 0.1.10 clipboard-forwarder echo filter. October 14 adds 0.1.11 automatically paired groups; explicit per-pair approval is superseded by approved-member introductions, while code-based pairing still bootstraps approval.

## Background

### Repository and Structure

Repository: `D:\01\MyProjects\SuperClipboard`. The user requested Git management; repository-local commit identity is `Cabbaken Qiu <cabbaken@outlook.com>`.

The October 9 work is split into eight focused commits: `53fb59e` image/file sizes, `e1599a2` keyboard pagination, `c2b9b50` build-folder migration, `b18619f` 0.1.3 metadata, `3bc8d26` build instructions, `5262fd8` search-focus fix with regressions, `a99e360` 0.1.4 metadata, and `72083cc` release history/automatic commit workflow. Root `AGENTS.md` records the user's instruction to commit completed, validated, authorized work automatically; keep independent features, fixes, build changes, and documentation separate.

| Area | Responsibility |
| --- | --- |
| [README.md](D:/01/MyProjects/SuperClipboard/README.md) | Build instructions, user behavior, packaging, current validation, and capability limits. |
| [Product design](D:/01/MyProjects/SuperClipboard/docs/SuperClipboard-product-design-2026-10-02.md) | Confirmed requirements, platform roles, staged delivery, proposed LAN/transfer design, and acceptance scenarios. |
| [docs](D:/01/MyProjects/SuperClipboard/docs) | Three additional competitor/research/feature-addition reports dated October 1; research references rather than current implementation status. |
| [main.ts](D:/01/MyProjects/SuperClipboard/src/main.ts), [App.vue](D:/01/MyProjects/SuperClipboard/src/App.vue), [SidePanel.vue](D:/01/MyProjects/SuperClipboard/src/SidePanel.vue) | Select main/side UI, full library/preferences, and compact recovery panel. Native selection uses the window label; browser preview uses `?panel=side`. |
| [domain](D:/01/MyProjects/SuperClipboard/src/domain), [adapters](D:/01/MyProjects/SuperClipboard/src/adapters) | Shared types/schema, browser SQLite operations, shortcut recording, browser/native bridges. |
| [components](D:/01/MyProjects/SuperClipboard/src/components) | Lazy image previews/thumbnails and shortcut editor. Object URLs are released when replaced/unmounted. |
| [style.css](D:/01/MyProjects/SuperClipboard/src/style.css), [side-panel.css](D:/01/MyProjects/SuperClipboard/src/side-panel.css) | Shared light/dark tokens, text sizing, selection, hover, error, and compact-panel layout. ShortcutEditor and App also contain scoped control/error styles. |
| [store.rs](D:/01/MyProjects/SuperClipboard/src-tauri/src/store.rs), [models.rs](D:/01/MyProjects/SuperClipboard/src-tauri/src/models.rs) | Native SQLite, payloads, search, retention, preferences, archive validation/import/export. |
| [native.rs](D:/01/MyProjects/SuperClipboard/src-tauri/src/native.rs), [capture_guard.rs](D:/01/MyProjects/SuperClipboard/src-tauri/src/capture_guard.rs), [publication.rs](D:/01/MyProjects/SuperClipboard/src-tauri/src/publication.rs), [desktop.rs](D:/01/MyProjects/SuperClipboard/src-tauri/src/desktop.rs) | Clipboard worker, publication identity/echo filtering, source attribution, Tauri IPC, tray, singleton, global shortcut, windows, data location. |
| [caret.rs](D:/01/MyProjects/SuperClipboard/src-tauri/src/caret.rs), [panel_layout.rs](D:/01/MyProjects/SuperClipboard/src-tauri/src/panel_layout.rs) | Windows editing-caret detection; monitor/work-area/DPI-aware side-panel placement. |
| [LAN protocol](D:/01/MyProjects/SuperClipboard/docs/LAN-sync-protocol.md), [lan.rs](D:/01/MyProjects/SuperClipboard/src-tauri/src/lan.rs), [group.rs](D:/01/MyProjects/SuperClipboard/src-tauri/src/group.rs), [sync.rs](D:/01/MyProjects/SuperClipboard/src-tauri/src/sync.rs), [live_sync.rs](D:/01/MyProjects/SuperClipboard/src-tauri/src/live_sync.rs), [LanDevices.vue](D:/01/MyProjects/SuperClipboard/src/components/LanDevices.vue) | Protocol 1, paired encrypted transport, trusted group introductions/local removals, reconciliation, separate history/group scheduling, and Devices UI. |
| [File transfer](D:/01/MyProjects/SuperClipboard/docs/LAN-file-transfer.md), [transfer.rs](D:/01/MyProjects/SuperClipboard/src-tauri/src/transfer.rs), [transfers.ts](D:/01/MyProjects/SuperClipboard/src/adapters/transfers.ts), [FileTransferProgress.vue](D:/01/MyProjects/SuperClipboard/src/components/FileTransferProgress.vue) | Shared streaming service for durable Download and verified cached Copy, job cancellation, safe folder manifests and clipboard-cache protection. |
| [Startup](D:/01/MyProjects/SuperClipboard/src-tauri/src/startup.rs), [startup_windows.rs](D:/01/MyProjects/SuperClipboard/src-tauri/src/startup_windows.rs), [StartupPreference.vue](D:/01/MyProjects/SuperClipboard/src/components/StartupPreference.vue) | Save/rollback transaction, per-user Windows Run/StartupApproved values, quoted portable executable, tray-only login arguments and settings control. Non-Windows startup uses pinned Tauri autostart 2.5.1. |
| [Recovery guide](D:/01/MyProjects/SuperClipboard/docs/device-recovery.md), [recovery.rs](D:/01/MyProjects/SuperClipboard/src-tauri/src/recovery.rs), [DeviceRecovery.vue](D:/01/MyProjects/SuperClipboard/src/components/DeviceRecovery.vue) | Deferred credential restoration, selected file grants, independent pinned replacement approvals and immutable clip origins. |
| [scripts](D:/01/MyProjects/SuperClipboard/scripts), [tests](D:/01/MyProjects/SuperClipboard/tests), [Rust tests](D:/01/MyProjects/SuperClipboard/src-tauri/tests) | Environment setup, build/package/version commands, paused native fixture, storage and UI validation. |

Storage schema 1 has `meta`, `payloads`, `events`, and `settings`. Event IDs remain distinct for repeated copies; payloads deduplicate using SHA-256 of MIME type + a NUL separator + original bytes. Search is a case-insensitive literal substring over full plain text and file names/paths, including short Chinese/punctuation queries; it is not OCR or FTS5. Ordering uses `COALESCE(captured_at,observed_at)` descending with an ID tie-breaker. Startup observations have no invented original capture time.

### Build

Run from the repository root. Windows:

```powershell
.\scripts\setup.ps1 -Rust
# If MSVC C++ tools/Windows SDK are unavailable; requires 7-Zip:
.\scripts\setup-gnu.ps1
.\scripts\dev.ps1 -Web -Build
.\scripts\dev.ps1 -Build
.\scripts\package.ps1
```

Normal Windows builds need MSVC C++ build tools and Windows SDK. This workspace uses the portable GNU alternative in `env/mingw64`; the development script selects `stable-x86_64-pc-windows-gnu` when that compiler exists. All Rust artifacts go to `build/target`; `.cargo/config.toml` also sets this default for direct Cargo commands. Vite/Vitest cache goes to `build/vite-cache`, the production frontend to `build/dist`, and portable release packages to `build/releases`. These paths were migrated on October 9 at the user's request. Release size settings: `opt-level = "s"`, thin LTO, stripping, one codegen unit. Library crate type is only `rlib`; adding `cdylib`/`staticlib` is not a completed mobile integration.

macOS/Linux:

```bash
bash scripts/setup.sh --rust
bash scripts/dev.sh --build
```

macOS needs Xcode Command Line Tools. Ubuntu CI prerequisites: `libwebkit2gtk-4.1-dev libayatana-appindicator3-dev librsvg2-dev libxdo-dev libxcb1-dev`. The Windows/macOS/Ubuntu 22.04 CI matrix exists, but its execution is not established by this context.

Release versions must agree across `package.json`, Cargo package/lockfile, Tauri config, and `mainBinaryName`. `pnpm version:check` validates them; `pnpm desktop:build` checks before building. The version command accepts stable `X.Y.Z` values without prefixes or prerelease suffixes. Current metadata is 0.1.15; for the next distributed version, use `pnpm version:set 0.1.16`, then build/package. Packaging rejects stale executable metadata and existing release directories/ZIPs/checksums; use a new version instead of overwriting a release.

### Run

Windows development: `.\scripts\dev.ps1`; browser development: `.\scripts\dev.ps1 -Web`. macOS/Linux: `bash scripts/dev.sh` or `bash scripts/dev.sh --web`. Vite development port is `127.0.0.1:1420`; production preview is `pnpm preview --port 1421`. Browser side-panel preview: `http://127.0.0.1:1420/?panel=side`.

Current portable release: [SuperClipboard-0.1.14-windows-x64.zip](D:/01/MyProjects/SuperClipboard/build/releases/SuperClipboard-0.1.14-windows-x64.zip). Extract into a writable folder and run `SuperClipboard-0.1.14.exe`. Keep `WebView2Loader.dll` and `portable.flag` beside it. The Windows package needs Microsoft Edge WebView2 Runtime and is unsigned. `portable.flag` selects `data/history.sqlite3` beside the executable; `SUPERCLIPBOARD_DATA_DIR` overrides this, otherwise Tauri app-data storage is used. Live SQLite WAL/SHM sidecars are expected. Export a snapshot instead of copying a live DB. Quit from the tray before moving/updating the portable installation, and preserve its `data/` folder.

The user's terminology is **side panel** for the compact shortcut interface and **main panel** for the full library/settings interface. The default `CommandOrControl+Shift+Space` toggles the side panel. In 0.1.14 each opening resets to the top of Recent, selects its first clip, and focuses search. Click/Enter copies and closes it only after successful clipboard publication; Escape or losing focus dismisses it. The side panel is 400×540 logical pixels, opens beside a Windows editing caret when exposed, falls back to the pointer, and clamps/flips within the monitor work area. Other platforms currently use pointer fallback. The main window is 1160×780, minimum 740×560; a left click on the tray icon opens it. Closing either window hides it; tray Quit exits.

Main panel provides the library, preferences, archive tools, app/type filters, deletion, and local-only flags. Devices & sync opens from its toolbar into a dedicated page with This computer, Paired computers, and Add a computer sections. Pairing has Create a code / Use a code tabs and a three-step guide; port/startup, peer address, override and discovery options are expandable. Back to clips/Escape preserves history filters/selection; Ctrl+K returns to search. Forms remain mounted when switching pages. The default frame fits preview actions and several source-app rows; long lists/content still scroll. Both panels provide right-click Copy, Copy plain text, and Pin/Unpin actions on the clicked block; the main menu also provides Delete and Download for remote file clips. Download selects a folder and creates a separate `SuperClipboard-<time>-<uuid>` subfolder without changing the clipboard. Normal remote-file Copy transfers uncached content to `data/file-cache` before publishing verified local references. Both actions show progress/cancellation; Copy paths/plain text bypass transfer. Images render inline as list thumbnails and in the main detail pane. Both panels support search/arrows. Enter performs normal Copy; Ctrl/Cmd+Enter invokes Copy plain text only when that representation exists, and does nothing for an image-only block. Copy in the main panel leaves the library open; successful copy in the side panel closes it.

Preferences previews Dark/Light immediately; Cancel restores saved appearance. The global shortcut is editable with a physical-key recorder, **Type shortcut**, and **Reset default**. Use Type shortcut for combinations such as `Alt+Space` that native window menus intercept during recording. Save applies the new registration immediately; errors remain visible in Preferences and leave the previous working shortcut available. Cancelling editing retains saved settings.

Both panels show image/file sizes. Image size is the stored PNG payload length, exposed by browser/native queries without loading the image bytes into each result. File sizes come from recorded metadata; zero-byte files remain `0 B`, unavailable file/folder sizes are explicit, and incomplete totals are marked partial. The side panel includes Load more clips in arrow-key selection: Down after the last loaded clip focuses the button, Enter loads the next 50 clips without copying or hiding, and the first new clip receives selection. Activating Load more returns keyboard focus to search immediately; it stays there during loading, after success, and after failure. Selection still drives Down/Enter actions. Duplicate page requests are guarded and a failed load remains selected for retry. Storage/archive schema remains 1.

For macOS, build from the current source checkout or extract the matching tracked-source archive (0.1.14: `build/qa/macos-0.1.14/SuperClipboard-0.1.14-macos-source.tar.gz`) on a Mac, install Xcode Command Line Tools, Node.js 24 and pnpm 11, then run `bash scripts/setup.sh --rust` and `bash scripts/build-macos.sh`. The latter defaults to a universal Apple Silicon/Intel `.app` and ZIP; `apple-silicon` and `intel` select one architecture. It checks architecture, bundle version and code signature, preserves existing release ZIPs, and writes the ZIP/checksum under `build/releases`. `src-tauri/tauri.macos.conf.json` enables app bundling and ad-hoc signing on macOS only. The app uses normal app-data storage outside the bundle. This is a personal-test build path; Developer ID signing/notarization remain future work.

The compiled macOS release is `build/releases/SuperClipboard-0.1.15-macos-universal.zip`, also copied to the Mac's `~/Downloads/`. Extract it on a Mac and move `SuperClipboard.app` to Applications. The ZIP contains both ARM64 and x86_64 slices, has `LSUIElement = true` in `Info.plist`, uses a 44×44 monochrome menu bar template icon, is ad-hoc signed for testing, and has no bundled history. Its app has not been launched for desktop/clipboard runtime acceptance.

### Validation

```powershell
.\scripts\dev.ps1 -Test
$env:PLAYWRIGHT_BROWSERS_PATH = Join-Path $PWD 'env/playwright'
pnpm exec playwright install chromium
pnpm test:e2e
pnpm version:check
```

Unix storage tests: `bash scripts/dev.sh --test`; set `PLAYWRIGHT_BROWSERS_PATH="$PWD/env/playwright"` before browser installation/tests. Direct Rust core command, after setting the project-local Cargo/Rustup/toolchain environment: `cargo test --manifest-path src-tauri/Cargo.toml --no-default-features --lib --test store --test sync`.

The original context update counted **17 TypeScript tests** (9 history, 3 export, 5 shortcut), **14 Rust tests** (7 store, 7 placement), and **27 Playwright cases** (5 app, 7 side panel, 7 UX, 8 shortcut). The image/file-size and keyboard-pagination changes add 4 TypeScript tests and 5 Playwright cases; all 21 TypeScript, 14 Rust, and 32 Playwright cases passed for 0.1.3. The 0.1.4 search-focus fix adds 2 browser regressions; all **34 Playwright cases** passed. For 0.1.4, core suite counts were unchanged and the last core run was for 0.1.3; later LAN/transfer/echo validation is recorded below. Playwright uses the production interface on port 1421, resets traces/results under `build/test-results`, and may reuse a local server; keep the served build current. Native IPC mocks test UI command behavior, not actual OS clipboard fidelity.

Recorded results, preserving chronology:

- October 3 initial prototype: 9 TS + 7 Rust + 5 browser tests passed; isolated native IPC/SQLite/Unicode/source search/pins/pause/browser-native archive interoperability and portable data placement passed. Capture was paused during that fixture. The Vite development watcher fix was also exercised.
- October 4 commit `d13e114`: reports 17 TS, 24 browser, 14 Rust tests, production build, and native Windows shortcut alias/conflict/startup-retry/replacement/restart checks. Commit `0976a27`: reports 17 TS, 27 browser tests, and typed `Alt+Space` native activation/restart checks.
- October 5 `v0.1.1` commit `6d3204e`: reports 17 TS tests, version-update/mismatch/invalid-input fixtures, stale-binary/overwrite rejection, production and Windows builds, and archive/checksum verification; all 18 previous release files retained their hashes.
- October 5 `v0.1.2` commit `cdbce1b`: reports 17 TS and all 27 browser tests; 74 computed text-contrast checks with minimum 4.65:1 in sampled states, including hover; side/narrow-main/context-menu/preferences/theme-preview/Cancel visual checks; production and Windows release builds; executable/ZIP/checksum validation; all 27 previous release files retained their hashes. These are commit-recorded results, not fresh runs on October 9 or proof of universal accessibility.
- October 9 before the feature release: `pnpm version:check` passed for 0.1.2; package executable FileVersion/ProductVersion are 0.1.2; ZIP contents and SHA-256 match. ZIP contains only the versioned executable, loader, flag, and README, with no history. Executable is 7,447,552 bytes; ZIP is 3,360,518 bytes. These sizes exclude the installed WebView runtime and do not measure RAM.
- October 9 `v0.1.3`: fresh 21 TypeScript + 14 Rust + 32 Playwright cases passed. The browser rerun used `--workers=1 --timeout=60000` and project-local browsers after initial navigation timeouts during concurrent Rust compilation. Production frontend and Windows GNU release build passed; the known resource-manifest warning remains nonfatal. The packaged executable's FileVersion/ProductVersion are 0.1.3 and its PE architecture is x64. Executable is 7,450,112 bytes; ZIP is 3,361,553 bytes. ZIP SHA-256 is `7392f46d681b125b341a08c065863776fb070fbb9d8af10e486451b7f16c05c9`; its four program entries match the release folder and contain no history. All 33 previous release program/archive files retained their hashes.
- October 9 native 0.1.3 fixture: launched a ZIP-extracted test copy with an isolated paused store and hidden windows. Real native queries/labels matched a 70-byte PNG, 1.5 KB file, zero-byte file, and unavailable folder size. Down/Enter loaded 50 → 100 → 125 clips and focused the first new clip on each page. History count and pause remained intact. Screenshots were inspected; the owned test process was stopped. This did not exercise OS clipboard publication.
- October 9 `v0.1.4`: two new regressions failed against the prior focus behavior, then all 34 browser cases passed after the correction with `--workers=1 --timeout=60000`. Production frontend and Windows GNU release build passed, with the same nonfatal resource warning. Packaged FileVersion/ProductVersion are 0.1.4, architecture x64, executable 7,450,112 bytes, ZIP 3,361,579 bytes. ZIP SHA-256 is `7034827ec8784b1923bd6de0d78732f71057c7243954a9464a95615a55846df4`; its four entries match the program folder and contain no history. All 39 previous release files retained their hashes at packaging. Native QA was not repeated because the user's 0.1.3 instance was running at that time; it was left running with its history intact.
- October 9 final commit-split verification: eight focused commits, 30 unchanged working files, six unchanged available 0.1.3 program/archive files, and the unchanged 0.1.4 ZIP. Feature implementation and search-focus fix were verified as separate commits. The verifier recorded 33 older 0.1.0–0.1.2 program/archive files as absent; the cause and timing of their removal are unknown.
- October 10 context inspection: version check passed for 0.1.4; both available ZIPs still match the SHA-256 values recorded above. `build/releases` contains only the 0.1.3 and 0.1.4 release directories, ZIPs, and checksum files. Earlier preservation checks describe their dated packaging runs, not current availability of every historical release.

No performance baseline exists. Proposed design targets, not achieved measurements: warm panel opening and first-page search p95 ≤200 ms; baseline 10,000 text events + 100 image events with documented payload sizes. Measure release builds including WebView/helper processes, hidden/visible panels, peak capture memory, idle CPU/writes, and retention/cleanup cycles. Use an isolated store with retention high enough to retain the benchmark dataset.

The native smoke helper `node scripts/native-smoke.mjs --prepare` writes a paused fixture under `env/qa/native`; its normal mode connects to WebView2 CDP on port 9225. Launch a separate test copy with matching isolated data, `SUPERCLIPBOARD_START_HIDDEN=1`, `WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=--remote-debugging-port=9225`, and a separate `WEBVIEW2_USER_DATA_FOLDER`. The helper is not a standalone launcher; prepare only after stopping the prior fixture process and resolving its test-only WAL files. Never use it against the user's production history or replace/read their clipboard for unrelated tests.

Local QA evidence is under ignored `env/tmp/` and may not survive another checkout. `manual-shortcut-fix-20261004/native-restart-result.json` records successful typed Alt+Space saving, invalid-input rollback, physical activation without the native menu, and restart persistence. Its `input.ps1` checks the owned test process is foreground, holds keys for 80 ms, and releases them in `finally`. `theme-review-20261005/release-contrast-report.json`, `release-visual-checks.json`, and `release-screenshots/` cover the compiled 0.1.2 interface; `preview.html` is the earlier before/after review gallery. Wait for CSS transitions to finish before measuring hover contrast. These historical artifacts supplement the dated results above; they were not rerun for 0.1.3.

The 0.1.3 fixture scripts and prior-release hash baseline are under `env/tmp/release-0.1.3`, isolated native data/profile under `env/qa/release-0.1.3`, and native screenshots under `build/screenshots/release-0.1.3`. Its JSON reports were written under `build/test-results`, which subsequent Playwright runs reset. The prepare command refuses an existing fixture database; its launcher verifies an existing QA executable matches the package and stops only its owned process. The 0.1.4 package verifier/baseline are under `env/tmp/release-0.1.4`; its transient report is `build/test-results/release-package-0.1.4.json`. Final commit-split checks and the absent historical artifact list are recorded in `env/tmp/commit-split-20261009/verification.json`.

October 11 LAN validation: 21 TypeScript and 25 Rust tests passed. The 38-case full browser suite and subsequent five-case LAN suite passed, covering 39 distinct cases. Rust tests exercised real encrypted TCP between isolated stores, startup/restart, key changes, revocation, large text, images and file references. Reconciliation regressions cover duplicate sync, concurrent pins, exclusions/withdrawal, offline deletion/restart/archive import, local retention, corruption and cached payloads. Browser IPC mocks establish UI behavior. Light/dark LAN layouts were inspected. Physical LAN, firewall/VPN and cross-OS runtime are not established by this evidence.

October 11 Windows release: production frontend and GNU release build passed, retaining the known nonfatal resource-manifest warning. The 0.1.5 executable reports matching FileVersion/ProductVersion and x64 architecture; it is 8,057,856 bytes. ZIP is 3,606,057 bytes, SHA-256 `900071dd2ffcb8727a5d62557bbf59b12385459408a04088569143f0955c3a06`. All four ZIP entries match the program folder; no history is packaged. All 12 pre-existing 0.1.3/0.1.4 program/archive/checksum files retained their hashes. The user's running 0.1.4 instance/history was left intact; packaged native IPC/clipboard QA was not repeated.

October 11 on-demand file-transfer validation: 21 TypeScript, 41 Rust (27 library + 7 store + 7 sync), and all 44 browser cases passed. Real encrypted TCP fixtures cover ordered Unicode/multi-frame files, empty folders, duplicate roots, durable downloads, offline/restart reuse, source changes/exclusions, malformed manifests, reparse points, corrupted cache/wire checksums, cancellation of both actions, early cancellation before native job startup, retry, protected-cache pressure and owned crash-partial cleanup. A cache-rejection test exposed a brief source-operation release race; explicit decline/acknowledgment removes that race before retry. Clipboard write errors/timeouts retain conservative protection because publication may partially succeed. A Windows batch regression preserves files, text/HTML, registered PNG and the publication marker together. Browser IPC remains mocked and covers publication failure/retry; native core publication uses a completion callback. Light main-panel and dark side-panel progress layouts were inspected. Physical LAN, large transfer/disk exhaustion and new packaged native clipboard paste remain unverified while the user's 0.1.4 instance runs.

The full desktop debug test executable exited before its harness with Windows loader status `0xc0000139`; no test result was obtained from that executable. Extracting pure clipboard publication preparation into `publication.rs`, with a Windows-only test dependency, allows its regression to run in the passing core suite without loading Tauri. This does not establish desktop runtime paste behavior.

October 11 final 0.1.6 package: production frontend and Windows GNU release build passed, retaining the known nonfatal resource-manifest warning. The executable reports FileVersion/ProductVersion 0.1.6 and x64 architecture, with 8,287,232 bytes. ZIP is 3,697,271 bytes, SHA-256 `66efd89ad664854496e178a75e42cd51723c70d656dbc89ca9fd13dfd2ea9c6e`. Its four program-only entries match the release directory. All 18 pre-existing 0.1.3–0.1.5 program/archive/checksum files retained their hashes, and the user's 0.1.4 process remained running. Focused commits: `8d50dfa` transfer/cache core and tests, `672252e` desktop/UI and browser tests, `5ac63aa` normal Windows shell paths, `7c396e7` cache hint after publication errors, `b617401` mixed clipboard publication and regression, `7ee8e95` release metadata/package instructions.

October 11 Tailscale correction: the updated code passed 42 Rust, 21 TypeScript and all 44 browser cases, including an initially failing address-range/invitation regression and Tailscale address entry through mocked IPC. Production frontend and Windows GNU release build passed. The 0.1.7 executable has matching FileVersion/ProductVersion, x64 architecture and 8,287,232 bytes. ZIP is 3,697,532 bytes, SHA-256 `a19d800409d87494bd5dc81705ee79867581ac792256449457f7c3d3c3624987`. Its four program entries match the release directory; all 24 pre-existing 0.1.3–0.1.6 program/archive/checksum files retained their hashes. Fix commit: `2fbe367`; release metadata/instructions: `33b9b24`. Running apps/history were not modified. Actual tailnet routing/firewall/access-rule and native clipboard acceptance were not exercised in this pass.

October 12 UI validation: all 49 browser cases, 21 TypeScript tests and 42 Rust tests (28 library + 7 store + 7 sync) passed. Layout regressions first reproduced preview overflow and a single visible source-app row. The final tests cover 1160×780 and 1160×748 viewports, reserving 32 pixels for native chrome, with zero frame/preview overflow, five visible file actions and at least three complete source rows. Device tests cover 740×560 width/scrolling, grouped network settings and invitation-port updates, keyboard tabs, incoming approval while the joining tab is open, disabled sync with sharing off, preserved forms/history filters and focus, and preventing hidden-history copying. Light/default and dark/minimum screenshots were inspected and preserved in `build/qa/ui-0.1.8/`. These are production-frontend browser fixtures with mocked native IPC; the user's running app/history and OS clipboard were not changed. Commits: `bb3e6b2` main/source layout, `9001a92` Devices page/instructions/navigation.

October 12 release: production frontend and Windows GNU release build passed, with the known nonfatal resource-manifest warning. The 0.1.8 executable reports matching FileVersion/ProductVersion and x64 architecture; it is 8,290,304 bytes. ZIP is 3,700,395 bytes, SHA-256 `6fab9d974335858f763c238549cff0e4fd1ce28e619e0f995baf1eee28df35d9`. Its four program-only entries match the release directory. All 30 pre-existing 0.1.3–0.1.7 program/archive/checksum files retained their hashes. Package evidence: `build/qa/verify-ui-release.ps1`, `ui-release-baseline.json` and `ui-release-verified.json`. Release metadata/package instructions: `090aef9`. Packaged native clipboard/DPI acceptance was not repeated.

October 12 automatic-sync validation: all 47 Rust tests (33 library + 7 store + 7 sync), 21 TypeScript tests and 49 browser cases passed. New encrypted TCP fixtures use production-configured LAN instances and three isolated stores to check 50-copy bursts, mixed PNG/file references without file-byte transfer, relaying, pin/local-only updates, shared deletion and idle quiescence. Additional fixtures cover offline retry without another copy, a stalled handshake without blocking reachable peers, saved-address correction without stale-error overwrite, LAN disable/re-enable, imported events, never-shared private clips and peer removal. Scheduler regressions cover coalesced pending generations, concurrency bounds/backoff and stale completions. Browser IPC remains mocked; updated default/minimum screenshots were inspected and retained under `build/qa/live-0.1.9/`. Core/UI commits: `53f8117`, `db733a4`. Physical LAN/Tailscale latency, cross-OS behavior and native clipboard acceptance remain unverified; user's app/history/clipboard were preserved.

October 12 automatic-sync release: production frontend and Windows GNU release build passed, with the known nonfatal resource-manifest warning. The 0.1.9 executable reports matching FileVersion/ProductVersion and x64 architecture; it is 8,321,536 bytes. ZIP is 3,715,946 bytes, SHA-256 `04a84e578df6356d29ee971b35b0c5e5067dde949ce44a8481c9572c5cc5218c`. Its four program-only entries match the release directory. All 36 pre-existing 0.1.3–0.1.8 program/archive/checksum files retained their hashes. Package evidence: `build/qa/verify-live-release.ps1`, `live-release-baseline.json` and `live-release-verified.json`. Release metadata/package instructions: `1c476dd`. Packaged native QA was not launched.

October 12 history-Copy echo validation: all 53 Rust tests (39 library + 7 store + 7 sync), 21 TypeScript tests and 49 browser cases passed. Five new capture-guard regressions cover original synced-event retention, markerless GameViewer text/image rewrites, equivalent PNG pixels, repeated echoes, expiry, normal identical copies, changed content, stale/foreign markers and explicit Read clipboard. One new publication-preparation regression covers plain text, original paths, images and mixed cached-file formats. Pure helpers and isolated stores avoid OS clipboard access; actual GameViewer/native clipboard runtime behavior remains unverified. Fix/tests: `8d59f12`.

October 12 history-Copy echo release: production frontend and Windows GNU release build passed, retaining the known nonfatal resource-manifest warning. Version 0.1.10 has matching executable FileVersion/ProductVersion and x64 architecture; executable is 8,333,312 bytes. ZIP is 3,720,317 bytes, SHA-256 `1d2e16fd45845f71cb0e2f10a037ccf4ad17cbfacc4b495380987574573ce643`. Its four program-only entries match the release directory. All 42 pre-existing 0.1.3–0.1.9 program/archive/checksum files retained their hashes. Package evidence: `build/qa/verify-copy-echo-release.ps1`, `copy-echo-release-baseline.json` and `copy-echo-release-verified.json`. Metadata/package instructions: `b6712dd`. Packaged native QA was not launched; user's running app/history/clipboard were preserved.

October 14 group validation: all 65 Rust tests (51 library + 7 store + 7 sync), 21 TypeScript tests and 52 browser cases passed. New encrypted fixtures form complete three/four-computer groups with no clips, verify idle settling, and stop B before direct A–C history/file transfer. Additional cases cover startup/name-only exchanges without retained payloads, removal blocks across restart, explicit re-pairing, conflicting keys, preserved address overrides and old client/server JSON frames. Pure scheduler tests separate history/group generations and reject stale completions after same-key reapproval. Member validation covers bounds, duplicate IDs and invalid endpoints/keys. Self-address suggestions initially failed on this host's disallowed public interface; snapshots now choose an allowed address or loopback fallback, while third-party introductions retain saved peer endpoints. Browser cases check introduced C's own controls, live source labels, legacy/missing introduction hints, preserved drafts and long-name wrapping. Default/minimum light/dark layouts were inspected; four screenshots are preserved under `build/qa/group-0.1.11/`. No native clipboard, production history or running app was used. Physical LAN/Tailscale group behavior and native file paste remain unverified.

October 14 group release: production frontend and Windows GNU release build passed, with the known nonfatal resource-manifest warning. Version 0.1.11 has matching executable FileVersion/ProductVersion and x64 architecture; executable is 8,380,928 bytes. ZIP is 3,739,216 bytes, SHA-256 `576eed0b9c8d93666938a46816e6820c8e10fbf492aa8e0c37518be7c4c0a3f8`. Its four program-only entries match the release directory. All 48 pre-existing 0.1.3–0.1.10 program/archive/checksum files retained their hashes. Package evidence: `build/qa/verify-relay-devices-release.ps1`, `relay-devices-release-baseline.json` and `relay-devices-release-verified.json`. Implementation/UI/build commits: `757452f`, `7787032`, `b7962ed`. Packaged native QA was not launched.

October 14 re-pair investigation: all 66 Rust tests (52 library + 7 store + 7 sync) passed after adding `b4e1463`. The encrypted regression verifies uncached Copy before removal, the exact missing-origin-peer error while removed, uncached Copy after explicit same-identity re-pair, and Copy/Download after reopening both stores with persisted IDs/keys. Each attempt uses a fresh cache. Only a test changed; application code and the packaged 0.1.11 release remain unchanged. No frontend suites, release build, production data or OS clipboard were used in this investigation. The user then confirmed the failure is on the source computer itself after using a new folder or importing history; old clip origins do not become local to its new installation ID.

October 14 recovery validation: all 75 Rust tests (61 library + 7 store + 7 sync), 21 TypeScript tests and 58 browser cases passed. Storage tests cover staged/cancelled credential recovery, corrupt-key rejection, startup failure rollback, both histories preserved, selected/paginated file grants, exact-reference permission binding, stale previews, later imports, reused IDs and private offers. Encrypted fixtures verify original-key reconnection after a changed port, unchanged old/new origins, independent replacement approvals, uncached Copy/Download after restart, local private-file Download, source withdrawal and mid-transfer route revocation without publication/partials. The existing idle fixture now waits for pending busy retries to settle before observing quiescence. Browser IPC mocks cover original database selection/confirmation/restart, file selection/pages, approvals, errors and minimum light/dark layouts; screenshots are under `build/qa/recovery-0.1.12/`. No production history, clipboard or native app was used. Physical recovery, app restart and native file paste remain unverified.

October 14 recovery release: the production frontend and Windows GNU release build passed in 1m 52s, with the known nonfatal resource-manifest warning. Version 0.1.12 has matching embedded versions and x64 architecture; executable is 8,657,408 bytes. ZIP is 3,827,456 bytes, SHA-256 `ac724bc272cf9ae18febac6ae0dd575954ec7775fc42c35f41aadb60e50ddd45`. Four program-only entries match the release directory; all 54 prior 0.1.3–0.1.11 program/archive/checksum files retained their hashes. Evidence: `build/qa/verify-recovery-release.ps1`, `recovery-release-baseline.json`, `recovery-release-verified.json`. Core/UI/build commits: `726c58e`, `0a9a3d2`, `3cc436f`.

October 24 startup validation: all 85 Rust tests (71 library + 7 store + 7 sync), 21 TypeScript tests and 66 browser cases passed; desktop compile check passed. Ten startup tests use pure argument helpers and an in-memory registry to exercise quoted Unicode/space-containing paths, the Windows 260-character command limit, Task Manager enable/disable states, portable target refresh, idempotent disable and exact restoration of old Run/StartupApproved values after partial writes or failed preference persistence. Browser IPC is mocked and covers Save/Cancel/Escape, keyboard toggling, fresh OS-state reads, read failure/retry, save failure/correction, loading guards, browser omission and 740×560 light/dark layout. Screenshots in `build/qa/startup-0.1.13/` were visually inspected. Startup is separate from stored/exported preferences; pause/capture updates do not touch OS startup. Real sign-in/reboot, packaged tray/singleton behavior and macOS/Linux startup were not exercised; the running app, history, clipboard and Windows startup registration were preserved. Feature/tests: `f2708bf`.

October 24 startup release: production frontend and Windows GNU release build passed in 2m 34s with the known nonfatal resource-manifest warning. Version 0.1.13 reports matching embedded versions and x64 architecture; executable is 8,679,936 bytes. ZIP is 3,837,135 bytes, SHA-256 `04e3ed8c4a56d16b8fe9e301fe4dd84bc135389ca4da926879e34b9cd0a95d7c`. Its four program-only entries match the release directory. All 60 prior 0.1.3–0.1.12 program/archive/checksum files retained their hashes. QA: `build/qa/verify-startup-release.ps1`, `startup-release-baseline.json` and `startup-release-verified.json`. Release metadata/instructions: `155b752`. No packaged runtime or real sign-in test was performed.

November 3 macOS build preparation: Git Bash syntax/help, non-Mac rejection, invalid-target/excess-argument guards, JSON parsing and source-version agreement passed on Windows. No native Mac binary, architecture/signature verification, packaging execution or macOS runtime result is established. SSH to the user-supplied Mac reached the server but key authentication was rejected; the user chose to run the build on the Mac. A tracked-source archive excludes Windows dependencies, build caches, `.git`, history and credentials. Existing Windows releases remain the distributed binaries.

November 4 native Mac validation: SSH authentication succeeded and all work ran in a fresh `/Users/cabbaken/SuperClipboard-build.fZqD4uS6/SuperClipboard-0.1.13-macos-source` folder. Node 24.22.2, pnpm 11.19.0 and Rust 1.99.1 were installed under that project's `env/`, without changing global tools or shell profiles. On macOS 27.2 / SDK 27.2 / ARM64, 21 TypeScript and all 79 Rust tests (65 library + 7 store + 7 sync) passed. The production frontend and both release targets compiled. Apple lipo accepted only one architecture per `-verify_arch` call; `ff11a48` checks each slice separately and adds `tests/macos-package.sh`. The package test passed against the actual ZIP, checking both slices, rejection of a deliberately ARM64-only executable, bundle version/identifier, strict ad-hoc signature verification, executable permissions and program-only contents after extraction. Universal executable: 24,815,200 bytes; ZIP: 8,700,812 bytes; SHA-256 `826e3187fab9ba16b6fac39f1ea4e99640e5c546d54015ff547816e9cf1be6b4`. The ZIP/checksum were copied to the Mac's Downloads folder and this workspace, and the downloaded hash matches. Source was `fc92c26` plus the packaging fix. Evidence: `build/qa/macos-0.1.13/{build,package-retry,verification,package-test}.log` and `build/qa/verify-native-macos-release.sh`. No GUI app was launched and no OS clipboard/startup registration was changed. Existing Windows ZIP checksums still match; Windows suites were not rerun.

November 15 side-panel validation/release: the two new browser regressions failed before `c2dd7a7` (scrollTop remained 1369; restored older focus captured selection during an overlapping history refresh). Both passed after the fix, with all 68 Playwright cases and 21 TypeScript tests. Existing Arrow/Enter pagination and search focus tests passed. Production frontend and Windows GNU release build passed (3m 54s native compile, known nonfatal resource-manifest warning). Windows 0.1.14 x64 executable is 8,679,936 bytes, with matching FileVersion/ProductVersion; the four-entry program ZIP is 3,837,100 bytes, SHA-256 `1e8f5d9fc7b39726ab70b437fcdfc1c24b2edf63559b64caed9ae83a4d3b8b64`. All 72 earlier program/archive/checksum files, including the Mac 0.1.13 ZIP and source kits, retained their hashes. Build metadata: `b841df5`. Package evidence: `build/qa/verify-side-reopen-release.ps1`, `side-reopen-release-baseline.json`, and `side-reopen-release-verified.json`. Playwright used mocked native IPC; actual Windows hotkey and clipboard behavior were not retested. Rust was compiled but its unchanged core test suite was not rerun. No new Mac app was built during the Windows release pass; the macOS build is recorded below.

November 15 macOS 0.1.14 build: committed source `2f6464b` was archived and built via strict SSH in a new `/private/tmp` directory. The Mac used macOS/SDK 27.2, Node 24.22.2, pnpm 11.19.0 and Rust 1.100.0 (0ef1bc386 2026-11-09). Both ARM64 and x86_64 compiled, and `tests/macos-package.sh` passed ZIP contents, version/identifier, architecture (including a missing Intel slice), executable permissions and strict signature verification on the extracted ad-hoc signed bundle. Executable: 24,811,760 bytes; ZIP: 8,711,313 bytes; SHA-256 `fc4e7b144c58db2ae07dc11309e570ead1b2efbc988d39705a9e5a48942051ea`. Identical ZIP copies were verified in this workspace and the Mac Downloads folder before the temporary directory was deleted and verified absent. The app was not launched; core suites were not rerun. Evidence: `build/qa/macos-0.1.14/`.

December 3 macOS Dock/menu bar/WebView memory 0.1.15 validation and macOS build: `ed43c18` adds `src-tauri/Info.plist` (`LSUIElement = true`), `ActivationPolicy::Accessory`, and `src-tauri/icons/tray-template.png` (44×44 pure-black alpha mask loaded with `.icon_as_template(true)`), plus a monochrome template unit test and `LSUIElement` check in `tests/macos-package.sh`. `de1efbf` switches `read_payload` to binary `tauri::ipc::Response`, adds `read_image_preview` with server-side PNG downscaling (480×280 thumbnails, 1600×1200 detail) and a 32-entry/4 MiB LRU cache, keeps `ImagePreview`'s `IntersectionObserver` active to revoke offscreen thumbnail `blob:` URLs, restricts `history-changed`/`lan-changed`/`file-transfer-progress` to visible windows, clears `SidePanel` items on `side-panel-hidden`, removes static `side` startup creation, skips creating WebViews on login autostart, destroys `main` on close (keeping the tray app alive via `ExitRequested`), and reclaims hidden `side` after 60 seconds idle (`IdleReclaim`). Windows desktop `cargo check` and all 93 Windows Rust tests (79 lib + 7 store + 7 sync) passed. On `cabbaken@192.168.2.3` (macOS 27.2.1 / SDK 27.2 / ARM64, project-local Node 24.22.2, pnpm 11.19.0, Rust 1.100.1) inside a temporary `/private/tmp` directory: `pnpm build`, 21 TypeScript unit tests, all 87 macOS Rust tests (73 lib + 7 store + 7 sync), and macOS desktop `cargo check` passed with zero warnings. Playwright ran on macOS Chromium: 63/70 cases passed, including both new WebView memory regressions (bounded binary preview requests + offscreen thumbnail revocation, and `side-panel-hidden` clip clearing/reload); the 7 failures were pre-existing `shortcut.spec.ts` (6) and `ux.spec.ts` (1) assertions expecting Windows `Ctrl` labels where macOS Chromium correctly rendered `Cmd`/`⌘`. Committed `0.1.15` source (`8ec7198`) built the macOS universal app and passed `tests/macos-package.sh` (including `LSUIElement=true`, `arm64`/`x86_64`, missing-Intel rejection, executable permissions, and strict ad-hoc signature verification). Executable: 25,213,376 bytes; ZIP: 8,820,170 bytes; SHA-256 `c68765e3704e57539d2ab800924e54b6188b1a17f412123e8c97a972dd80e06d`. Identical ZIP copies were verified in `build/releases/` and the Mac's `~/Downloads/`, and the temporary `/private/tmp` folder was deleted and verified absent. Windows `0.1.15` was not packaged in this session because Node.js/pnpm was not present on the Windows host. Live macOS GUI launch, Dock/menu-bar visual inspection, and runtime RSS measurements remain pending. Evidence: `build/qa/macos-0.1.15/`.

### Environment and Constraints

- November 4 verified Windows host tools: Node.js `v24.22.1`, pnpm `11.25.0`, Rust `1.99.0 (b940084d7 2026-09-28)`. The Mac build used project-local Node.js `v24.22.2`, pnpm `11.19.0`, Rust `1.99.1 (58cf8f9c3 2026-10-13)` and SDK `27.2`. Cargo manifest specifies edition 2021 and `rust-version = "1.85"`; the minimum-version build is not independently verified. Native clipboard library is `clipboard-rs 0.3.5`; rusqlite uses bundled SQLite and backup support.
- The user requested a separate root `build/` folder on October 9 for compilation caches, frontend/native output, release packages, test results, and screenshots. Dependencies, package/cache/state stores, Cargo/Rustup/GNU toolchains, browsers, native QA profiles, and temporary files remain in `env/`. Root `node_modules` must be a junction/symlink to `env/node_modules`. pnpm 11 configuration uses `pnpm-workspace.yaml`, `nodeLinker: hoisted`, and `allowBuilds: { esbuild: true }`; do not restore the broken isolated-link layout or rely solely on legacy `.npmrc`/`onlyBuiltDependencies` settings. Host Node/pnpm and OS GUI prerequisites remain external.
- October 11 execution-runtime pnpm was 11.25.0. After the version-only manifest change, its dependency-before-run check tried an automatic install and aborted with `ERR_PNPM_ABORTED_REMOVE_MODULES_DIR_NO_TTY`; installed dependency bytes were not replaced. The already validated unchanged dependencies were used with the per-process `$env:pnpm_config_verify_deps_before_run = 'false'` for `scripts/dev.ps1 -Build`. `pnpm --config.verifyDepsBeforeRun=false run version:check` also passed. Do not use this workaround to conceal actual dependency changes or mutate global tooling.
- Preserve `CARGO_HOME`, `RUSTUP_HOME`, `CARGO_TARGET_DIR`, and `PLAYWRIGHT_BROWSERS_PATH` settings established by scripts. TEMP/TMP/TMPDIR and Vite cache are project-local. Setup does not permanently change the user's PATH or replace unrelated dependency directories.
- Capture uses notifications plus a bounded 32-request worker queue. Persistent clipboard context supports ownership lifetime; DB/payload operations run off the UI thread. Queue overflow can skip an update and reports that state. Search is still a linear substring scan; browser persistence reloads/saves SQLite snapshots rather than incrementally persisting rows.
- Limits: 32 MiB per accepted representation, 50 million image pixels, 256 MiB archive import, 100,000 imported events / 400,000 payloads. Default retention is 1,000 unpinned clips; `0` means no count limit. Pins survive retention and Clear Unpinned. Oversize rejection is not a peak-decoding-memory guarantee.
- Windows source attribution uses the clipboard owner's process, which can be a helper or unavailable. macOS/Linux attribution currently records Unknown. Browser capture is explicit/user initiated, requires browser capabilities/secure context for clipboard APIs, and cannot publish real filesystem references or register a global shortcut.
- User requires approval before editing existing files; explicit feature, build-layout, README, and release requests authorize the necessary scoped changes. Original product/research documents remain design references. Keep replies direct and concrete; distinguish implemented behavior, reported evidence, proposals, and unverified platform behavior.
- Commit completed, validated, user-authorized work automatically, with relevant tests alongside each implementation/fix. Keep unrelated user edits out of these commits. This project preference is recorded in root `AGENTS.md`.
- Builds do not establish which executable the user is currently running. Preserve the user's running app/history during QA; use an owned isolated fixture. To use a new portable release, quit the installed app from its tray and preserve `data/` when updating program files.

## Current Status

- macOS universal app compilation, core tests and extracted-package checks passed on the Mac. The verified ZIP is delivered in this workspace and the Mac's Downloads folder; native desktop/clipboard acceptance remains pending.
- Current source and Windows release metadata is v0.1.14. Reopening the side panel starts at its first Recent clip, with search focused and the list scrolled to the top. macOS 0.1.14 has the same side-panel fix and passed the native package test. Version 0.1.13 added Preferences → System → Start SuperClipboard when I sign in. The option defaults off; Save applies it to the current OS user and executable location, Cancel discards edits, and automatic launches remain in the tray. It retains Recover this device with original credentials or selected local-file grants and independently approved replacements. It retains automatically paired groups with normal peer controls and Added through hints, the history-Copy forwarder echo filter, automatic history sync, a compact main preview/source list and a Devices & sync page inside the main panel. Image/file-size labels and side-panel Down/Enter pagination keep search focused during and after Load more. Build caches/output/releases live under `build/`, and README documents how to build. Implementation, build, documentation, release metadata, and fixes are committed separately.
- Windows builds/runtime and specific shortcut behavior have recorded validation. macOS build/package/core tests are verified on ARM64; macOS desktop behavior, Intel runtime execution, Linux, the full source-app clipboard matrix, and performance budgets remain unverified. The all-desktop Stage 1 acceptance gate is therefore not established.
- The 0.1.10 GameViewer echo filter passes pure regressions; live two-computer remote-control validation remains pending.
- No active source/build blocker is recorded. GNU resource-manifest warning remains nonfatal. Platform validation needs additional environments.
- Protocol-1 LAN pairing, encrypted connections, discovery/address fallback, automatic two-way history sync with manual/startup catch-up, local-only exclusion, pin revisions and permanent shared-deletion records are implemented. Version 0.1.6 adds one reusable on-demand file/folder transfer service behind main-panel Download and automatic cached Copy in both panels. Verified caches work offline, including after restart or a LAN initialization failure. Original foreign paths remain provenance; completed local references reach the clipboard. Next milestone is physical multi-device and native file-paste validation. Native mobile, automatic paste, encryption at rest and signed installers remain unfinished.

Desktop Devices & sync enables LAN sharing explicitly; default ports are TCP 45877 / UDP 45878. Pairing invitations expire after five minutes and require source approval plus receiver completion. `snow` 0.9.6 provides Noise XX with pinned static keys. Sharing and authorization are checked between payload frames. Version 0.1.9 schedules automatic exchanges after committed capture, pin/local-only updates, shared deletion, added imports and received changes; equal revisions quiesce. One pending generation per peer coalesces bursts, with at most four background connections across listener restarts. Connection/handshake occurs before the shared operation guard, avoiding offline-peer blockage. Busy operations retry shortly; other errors back off from 500 ms to 30 seconds plus up to 199 ms jitter. Idle workers sleep without peer polling. New pairing or enabled/restarted sharing catches up; **Sync existing history on startup** controls only launch catch-up (default checked). Retry state is in memory; with startup catch-up unchecked after restart, the next shared change or Sync now initiates retained-history exchange. Both peers need 0.1.9 for automatic sending in both directions; protocol 1 remains compatible. File-content transfer needs a 0.1.6-capable originating paired device. Network errors leave local retrieval/capture available. History inventory bounds are 100,000 advertised revisions, 400,000 hashes and 32 MiB JSON; each of up to four representations is at most 32 MiB. Shared metadata/tombstones are retained indefinitely, and per-event validation loads bytes in memory.

Version 0.1.7 accepts shared IPv4 `100.64.0.0/10` for Tailscale/overlay VPN connections through the existing invite, pairing, peer-address, incoming-connection, sync and file-transfer validator. Public IPv4 outside the allowed LAN/link-local/loopback/shared ranges remains rejected. Both peers need the fix because older builds also reject incoming shared-range addresses. Use numeric Tailscale IPv4 endpoints with a port; the listener remains IPv4-only, and MagicDNS names are not parsed. Manual pairing/address update avoids dependence on broadcast discovery. Invitation secrets and pinned device keys still authorize peers; the IP range does not prove VPN membership.

Transfers use bounded streaming buffers and SHA-256 checks, with in-memory manifests: at most 256 roots, 100,000 entries, 128 levels, 32 MiB JSON/receipts and 16 GiB file bytes. Copy's cache has a separate 2 GiB byte/100,000-entry budget plus metadata/filesystem overhead. LRU eviction excludes active and clipboard-protected content; protection persists across restart and conservatively retains prior/attempted publications on write errors/timeouts. A later successful copy releases old protection. Cleanup recognizes owned staging directories and checks immediate-parent confinement. Links/reparse points, special files, unsafe names, path traversal and internal case collisions fail explicitly. Duplicate selected root names get deterministic suffixes; empty folders and zero-byte files survive. Recorded root and streamed-file metadata plus final folder re-enumeration detect common changes, not exact copy-time snapshots. Permissions/attributes/timestamps and cut/move semantics are not replicated.

## Problems

### Reopening the side panel retained a lower clip or scroll position

- **Status:** resolved in 0.1.14 source and Windows package; native hotkey retest pending.
- **Observed:** The user sometimes saw the bottom card highlighted on Ctrl+Shift+Space.
- **Investigation:** Two mocked desktop event regressions reproduced retained list scroll even with the first clip selected, and restored focus on an old card winning while a reopen query was still pending.
- **Root cause:** The retained WebView did not reset its list scroll. Clip focus handlers could restore the old selection before the latest query applied.
- **Resolution:** `c2dd7a7` invalidates old queries on opening, restores search focus and top scroll, and selects the first clip from the winning refresh. In-session navigation and pagination keep their existing behavior.
- **Result:** Both new regressions and all 68 Playwright cases passed, along with 21 TypeScript tests.
- **Remaining:** Verify the physical Windows shortcut against the updated installed app.
- **Blocked by:** None

### macOS package architecture verification failed

- **Status:** resolved
- **Observed:** The universal app compiled and signed, but packaging stopped with `lipo: -verify_arch requires exactly one input file`.
- **Investigation:** On SDK 27.2, each single-architecture check passed; passing both architecture names together failed.
- **Root cause:** The packager assumed the host lipo accepted multiple values in one verification call.
- **Resolution:** `ff11a48` verifies each required architecture separately and adds a native package regression.
- **Result:** The actual ZIP passed architecture, extracted-signature/permission and metadata checks; an ARM64-only fixture correctly failed Intel verification.
- **Remaining:** None identified
- **Blocked by:** None

### Imported file clips lost local ownership in a new data folder

- **Status:** monitoring
- **Observed:** Old file clips fail on the source computer itself after it is removed and added again, although its files remain. The user confirmed using a new folder or importing history. Exact error: "The original source device is not paired. Pair it and sync before downloading."
- **Investigation:** `Lan::with_files` raises this error before connecting, when no saved peer ID matches the clip's immutable `origin_device`. Same-installation direct re-pair preserves the ID/key and restores uncached Copy/Download in the encrypted regression, including after store reopen. Group gossip does not delete saved peers.
- **Root cause:** A fresh data folder creates a new `Store.device`; archive import preserves old immutable clip origins and excludes installation identity. `desktop::copy_block` therefore routes these formerly local file clips to remote transfer, which cannot find their old origin in the paired list. A computer name or the presence of the same local path does not restore ownership.
- **Resolution:** The user requested Recover this device. Version 0.1.12 restores original credentials at restart from a read-only original database while preserving current history, or grants selected reviewed file clips local access and offers independently approved pinned replacements to peers. Grants bind IDs and exact file references; future/unselected/changed clips stay unauthorized. Original IDs/origins/paths are not rewritten, keys are not exported, and old identities are retired locally on explicit replacement approval. Current-file source/privacy checks still apply. Using the original complete data folder or copying files again in File Explorer remain alternatives.
- **Result:** The initial 66-test diagnostic regression is `b4e1463`. Recovery passes 75 Rust, 21 TypeScript and 58 browser cases plus Windows build/package validation. Core/UI/build: `726c58e`, `0a9a3d2`, `3cc436f`. User data/app/clipboard and 54 earlier release files remain preserved.
- **Remaining:** Physical recovery/restart/clipboard validation. Replacement offers/routes require 0.1.12 on both sides and separate approval on each receiver; original restoration does not automatically import old history or clear removal blocks.
- **Blocked by:** None for implementation; actual user runtime confirmation remains pending.

### Relayed computers were absent from Paired computers

- **Status:** resolved
- **Observed:** In A–B–C, A received C's relayed history but Devices & sync omitted C; C's origin appeared as Another device. The user chose one automatically paired group instead of an indirect-only display.
- **Investigation:** History relay retained immutable origin IDs, while the panel, authorization and file transfer used saved peers. Inventories carried no other members' keys, names or endpoints, so history delivery did not establish A–C approval.
- **Root cause:** Pairing was per connection; no trusted member introduction or membership-only scheduling existed.
- **Resolution:** Exchange optional validated member inventories through approved Noise channels; pin introduced peers as normal computers and record introducedBy. Preserve existing keys and saved addresses. Separate membership/history generations, support legacy framing and metadata-only startup, and signal only meaningful changes. Local Remove saves a persistent block that explicit approved pairing can clear. Show group instructions and Added through labels without removing normal peer actions.
- **Result:** All 65 Rust, 21 TypeScript and 52 browser cases pass, including automatic empty-group convergence, direct A–C history/file transfer with B offline, persistence/re-pair, key conflicts and idle settling. Windows release/package checks pass for 0.1.11.
- **Remaining:** Update all group computers to 0.1.11 or later and validate actual LAN/Tailscale reachability. Direct file transfer needs the source's reachable saved address; file bytes are not routed through another member. Removal stays local and other approved peers may still relay the removed computer's history.
- **Blocked by:** None

### History Copy echoed by remote-control clipboard sharing

- **Status:** monitoring
- **Observed:** The user reports that copying a synced text/image block creates another block attributed to GameViewer; file Copy does not create that duplicate. GameViewer also forwards ordinary copies to both OS clipboards, producing independent events with different source apps.
- **Investigation:** Windows suppression relied on the publication sequence, while other platforms had a single recent marker check. Forwarder rewrites can change the sequence and omit custom markers. The reported behavior was not reproduced with a live GameViewer session.
- **Root cause:** A rewritten history Copy was indistinguishable from a new automatic capture after the immediate self-publication check.
- **Resolution:** Add local publisher/block/content markers and a two-second recent-publication filter for markerless GameViewer/RustDesk/TeamViewer owners. Match every observed representation against published content, allowing omitted rich-text formats and comparing image pixels. Preserve ordinary identical copies, explicit Read clipboard and original synced provenance. Keep the immediate sequence fast path; empty clipboard transitions do not clear the pending echo filter.
- **Result:** Five new pure capture-guard regressions and one publication-preparation regression pass in the 53-test Rust core suite. The existing 21 TypeScript and 49 browser cases also pass; none reads or replaces the user's clipboard. Windows release and package checks pass for 0.1.10.
- **Remaining:** Verify actual GameViewer text/image Copy with the new package. Markerless rewrites with unknown owners, expired echoes or changed content remain captures; a genuinely new identical copy from a recognized forwarder inside two seconds can also be skipped. Initial ordinary copies forwarded to both devices remain distinct events.
- **Blocked by:** Physical remote-control/native clipboard runtime validation

### New copies needed manual history sync

- **Status:** resolved
- **Observed:** A copy on one paired computer did not reach another until manual sync or app startup; the user requires automatic delivery.
- **Investigation:** Store commits did not notify LAN work, and sync started only from manual/startup paths. The outgoing connection previously held the shared operation guard before connecting.
- **Root cause:** No event-driven scheduling or offline retry mechanism; a stalled connection could block other work while holding the guard.
- **Resolution:** Signal committed history changes after releasing the DB lock; run a bounded background coordinator while sharing is enabled, preserving in-flight changes and retrying pending peers. Relay received changes using existing immutable IDs/revisions. Connect/handshake before the operation guard, and avoid stale job results overwriting corrected peer addresses. Clarify initial startup catch-up in Devices.
- **Result:** All 47 Rust, 21 TypeScript and 49 browser cases pass, including three-device automatic delivery and stalled/offline recovery. Windows release/package checks pass for 0.1.9.
- **Remaining:** Measure real-network latency and idle/load overhead; validate LAN/Tailscale and cross-OS acceptance. File bytes remain on demand; receiving OS clipboard remains unchanged.
- **Blocked by:** None

### Default main layout and device settings were crowded

- **Status:** resolved
- **Observed:** The default main window showed a preview scrollbar and only one source-app row. Devices & sync occupied sidebar space and opened a crowded settings dialog without a clear pairing sequence.
- **Investigation:** A mixed remote-file fixture reproduced 92 pixels of preview overflow and one fully visible source row. Fixed padding/action rows and sidebar controls exhausted the available height; LAN setup, pairing, peer controls and discovery shared one modal flow.
- **Root cause:** Layout did not budget for all file actions or flexible source-list space at the default size. Device controls lacked separate tasks and instructions.
- **Resolution:** Compact vertical spacing, use a two-column preview-action grid and a flexible source list. Move Devices & sync to a dedicated main-panel page; group local settings, paired computers and code-based pairing, with steps and expandable connection options. Preserve page/form state and keyboard focus.
- **Result:** All 49 browser cases pass, including default/title-bar-adjusted layout checks and narrow-device navigation. Pairing, sync, file actions, preferences and side-panel regressions remain passing.
- **Remaining:** Native rendering across DPI/OS configurations remains part of desktop runtime acceptance.
- **Blocked by:** None

### Tailscale IPv4 connections rejected

- **Status:** resolved
- **Observed:** The user reported "Only private LAN and loopback addresses are supported" while connecting over Tailscale.
- **Investigation:** All connection entry points share `lan::address()`. Rust's private-IPv4 classification excludes the shared `100.64.0.0/10` range that Tailscale uses.
- **Root cause:** The allowed-address predicate omitted RFC 6598 shared address space; UI guidance also directed users away from VPN addresses.
- **Resolution:** Add precisely `100.64.0.0/10` to the IPv4 predicate and explain manual Tailscale IPv4 address entry. Retain existing pairing/key checks and reject public addresses outside the allowed ranges. Fix and regressions are committed at `2fbe367`.
- **Result:** The new regression failed against the old predicate, then all 42 Rust (28 library + 7 store + 7 sync), 21 TypeScript, and 44 browser cases passed. Boundary tests reject neighboring public ranges and zero ports; invitation encoding accepts the Tailscale endpoint. Browser IPC mocks exercise invitation, override and saved-peer address entry. Existing encrypted loopback sync/file-transfer and key-revocation tests pass.
- **Remaining:** Real tailnet/firewall/access-rule and cross-device runtime acceptance. IPv6 listeners and hostname resolution remain unimplemented.
- **Blocked by:** None

### Sync failed while Tailscale was offline

- **Status:** resolved
- **Observed:** With both computers running 0.1.9 over Tailscale, one reported "Sync failed: failed to fill whole buffer" and the other "Sync failed: Source offline or blocked by firewall: connection timed out".
- **Investigation:** The user subsequently identified Tailscale being offline. These error strings alone did not establish a protocol or firewall defect.
- **Root cause:** Offline Tailscale connectivity, confirmed by the user.
- **Resolution:** The report was identified as an environment issue; no source-code or firewall-setting change was made for it.
- **Result:** User-confirmed cause; successful physical tailnet exchange was not independently verified by the agent.
- **Remaining:** For similar failures, check Tailscale connectivity and saved peer IP/port before changing protocol or firewall code. Broader physical-network validation remains pending.
- **Blocked by:** None

### Windows GNU linking and release resources

- **Status:** monitoring
- **Observed:** Host MSVC installation lacked usable C++ compiler/SDK; GNU linking of a `cdylib` hit an export-ordinal failure. Successful release builds still warn `.rsrc merge failure: multiple non-default manifests`.
- **Investigation:** Portable GNU toolchain allowed native compilation; removing unnecessary library export targets eliminated the linker failure.
- **Root cause:** Missing host prerequisites and excessive DLL exports; duplicate non-default resource manifests remain an observed linker warning.
- **Resolution:** Project-local GNU setup; retain `crate-type = ["rlib"]` for the desktop prototype.
- **Result:** Windows release/runtime passed initial validation; later Windows builds are reported successful through v0.1.2, and the October 9 v0.1.3 release build/native feature fixture passed.
- **Remaining:** Clean release resources; separately assess library targets for native mobile packaging.
- **Blocked by:** None

### Windows archive flush failed

- **Status:** resolved
- **Observed:** Native archive export failed during final flush.
- **Investigation:** The snapshot existed; flushing a read-only file handle was the failing operation.
- **Root cause:** `sync_all()` used a handle opened without write access on Windows.
- **Resolution:** Open the completed temporary snapshot with read/write access, flush, then publish without removing an existing destination. Existing archive destinations require a new filename.
- **Result:** Store round trips and initial real native/browser archive interoperability passed.
- **Remaining:** None identified
- **Blocked by:** None

### Browser cross-tab writes lost or closed the active database

- **Status:** resolved
- **Observed:** BroadcastChannel reload could close/replace History during asynchronous capture/import, causing failed queries or loss of a successful mutation.
- **Investigation:** Reload initially waited separately from mutations and closed before awaiting IndexedDB load.
- **Root cause:** Reload/mutation operations did not share the same local queue and cross-tab Web Lock.
- **Resolution:** Enqueue both operations before acquiring the lock; construct replacement history after loading, then swap/close. Roll back failed persistence to the previous snapshot.
- **Result:** Repeated concurrent writes from two browser tabs passed; regression remains in the current suite.
- **Remaining:** None identified
- **Blocked by:** None

### Sensitive-content checks covered the wrong clipboard update

- **Status:** resolved
- **Observed:** A clipboard change between privacy-marker reads and sequence sampling could save newly excluded content.
- **Investigation:** Privacy/source reads were outside the Windows sequence window.
- **Root cause:** Sequence was sampled after sensitive-content checks.
- **Resolution:** Sample before marker/source/payload reads; reject an inconsistent end sequence. Original self-publication suppression used Windows sequence IDs and a bounded recent-write marker check on other platforms. Version 0.1.10 adds content-validated publication markers and the forwarder echo guard described above.
- **Result:** Fix compiled in the Windows release; paused fixture validated capture refusal. A deterministic native race stress test was not recorded.
- **Remaining:** Cross-platform coherent-snapshot/marker fidelity testing.
- **Blocked by:** None

### Capture could commit after pause or app exclusion changed

- **Status:** resolved
- **Observed:** Settings could be saved during payload hashing, followed by an unwanted capture commit.
- **Investigation:** Initial preferences check released the DB lock before validation/hashing and insertion.
- **Root cause:** The capture transaction did not recheck current preferences.
- **Resolution:** Check pause/source exclusion again inside the insertion transaction before writing payloads/events.
- **Result:** Store tests and reviewed native build passed; no deterministic concurrency stress result is recorded.
- **Remaining:** Targeted runtime stress validation if the capture pipeline changes.
- **Blocked by:** None

### Imported events lacked a usable representation

- **Status:** resolved
- **Observed:** Native import accepted image/file/text blocks without content matching their kind, producing uncopyable blocks.
- **Investigation:** Hash/reference checks alone did not enforce the content-kind contract; the browser importer already enforced it.
- **Root cause:** Missing native kind/content validation before merge.
- **Resolution:** Require the appropriate image, nonempty file list, or plain/rich-text representation before the merge transaction.
- **Result:** Regressions pass for all three invalid kinds without changing retained history; HTML-only text remains accepted.
- **Remaining:** Preserve browser/native validation parity when schemas change.
- **Blocked by:** None

### Linux file URIs mishandled special characters

- **Status:** monitoring
- **Observed:** Bare file paths could publish `#`, `%`, or newline characters as malformed/different URI references.
- **Investigation:** clipboard-rs X11 implementation prefixes bare paths with `file://` without escaping.
- **Root cause:** URI encoding was left to a library path that did not perform it.
- **Resolution:** Linux publication uses `Url::from_file_path()`; other platforms retain their native file representation path.
- **Result:** Source fix present; Linux runtime paste verification is not recorded.
- **Remaining:** Test special-character files/folders in the supported Linux file managers.
- **Blocked by:** Linux runtime validation environment

### Vite watched locked build and WebView files

- **Status:** resolved
- **Observed:** Development server crashed with `EBUSY` while watching native QA WebView files; generated build HTML also caused irrelevant reloads.
- **Investigation:** Custom project-local environment sat inside Vite's watched tree.
- **Root cause:** `env/` was not excluded from watching.
- **Resolution:** Preserve `server.watch.ignored: ['**/env/**', '**/build/**']` in Vite config so neither environment files nor moved build output enter the development watcher.
- **Result:** Development server and Vue compilation passed with environment writes ignored.
- **Remaining:** None identified
- **Blocked by:** None

### Native menus intercepted shortcut recording

- **Status:** resolved
- **Observed:** Recording `Alt+Space` could open the Windows native window menu instead of capturing the desired combination.
- **Investigation:** Key recording alone cannot reliably intercept every OS/window shortcut. A local RegisterHotKey probe established Alt+Space availability at that time and immediately unregistered its successful registration; availability can change. Error 1409 indicates an unavailable/reserved combination, not its owner. Native activation was checked in an isolated app and after restart; test input needs readiness and a held key press rather than instantaneous down/up events.
- **Root cause:** Native key handling precedes or consumes the relevant WebView event.
- **Resolution:** Add Type shortcut alongside the physical-key recorder; preserve Reset, Cancel, and native validation on Save. Enter while editing must not trigger an app action.
- **Result:** October 4 commit and `native-restart-result.json` report typed Alt+Space activation without the native menu and persistence after restart; browser regressions cover manual entry and errors.
- **Remaining:** Supported shortcut matrix on other platforms.
- **Blocked by:** None

### Shortcut aliases and failed replacement disturbed preferences

- **Status:** resolved
- **Observed:** Different spellings of one combination could be treated as replacements; startup registration failures could obstruct unrelated settings or lose the old working shortcut.
- **Investigation:** String comparison differed from parsed native hotkey identity.
- **Root cause:** Registration/persistence needed canonical identity and failure rollback.
- **Resolution:** Compare parsed Shortcut IDs, register the candidate first, persist settings, unregister the previous distinct shortcut only after success, and release a newly registered candidate if persistence fails. Retry unavailable startup registration without blocking unrelated preferences.
- **Result:** October 4 commit reports alias/conflict/replacement/startup-retry/restart checks; UI tests keep Preferences open for correction.
- **Remaining:** None identified
- **Blocked by:** None

### Export cancellation could imply success

- **Status:** resolved
- **Observed:** Clicking Export history showed "History exported" even after cancelling the native save dialog.
- **Investigation:** Export adapters/UI required an explicit outcome rather than treating every resolved call as a save.
- **Root cause:** Missing distinction between cancellation, completed file write, and initiated download.
- **Resolution:** Return `cancelled`, `exported`, or `download-started`; cancel is silent, native success follows completed writing, and write failures remain errors.
- **Result:** Three unit cases and side-panel export browser coverage are present; later commit validation includes them.
- **Remaining:** None identified
- **Blocked by:** None

### Theme text and action states lacked readable contrast

- **Status:** resolved
- **Observed:** Earlier green-tinted palettes and small labels needed stronger contrast; primary-button hover and danger text required consistent treatment.
- **Investigation:** Sampled main/side/preferences/menu states were inspected against the compiled UI. Earlier light-theme secondary text (`#849086`) was around 3:1 against its surfaces; primary text was already readable. Hover checks waited for transitions to finish rather than sampling the normal button state.
- **Root cause:** Weak secondary-text contrast and small labels; generic hover mixing could lighten primary fills too far, and one danger token could not serve both readable text and filled buttons.
- **Resolution:** v0.1.2 uses neutral light/dark surfaces and blue accents, with 15 px base text, generally 13 px metadata, 16 px detail text, and smaller 11–12 px compact hints. Light secondary text is `#526079`; dark secondary text is `#a8b5ca`. Separate primary/hover and danger text/fill tokens keep action states readable.
- **Result:** Commit reports 74 computed checks, minimum 4.65:1, plus visual and preview/Cancel checks.
- **Remaining:** Accessibility audit across custom backgrounds, assistive tools, and platform rendering.
- **Blocked by:** None

### Distributed builds needed immutable versioned artifacts

- **Status:** resolved
- **Observed:** The executable was unversioned and successive builds reused 0.1.0 with date/feature suffixes on ZIPs, making releases hard to distinguish and risking stale packaging or overwritten distribution/history.
- **Investigation:** Metadata, executable names, and package paths required one synchronized version contract.
- **Root cause:** Release naming/version validation was not enforced across components.
- **Resolution:** Since v0.1.1, version commands synchronize all metadata; packager checks embedded versions and writes a fresh program-only package without overwriting prior release paths.
- **Result:** Commit reports mismatch/stale/overwrite fixtures and prior-release hash preservation. October 9 verification confirmed 0.1.4 metadata, PE architecture, ZIP bytes/entries, and checksum; 39 earlier release files retained their hashes at packaging. October 10 reconfirmed version agreement and both remaining ZIP hashes; historical artifact availability is recorded under Validation.
- **Remaining:** Signed distribution and installer/runtime deployment policy.
- **Blocked by:** None

### Moved Cargo cache retained absolute build-script paths

- **Status:** resolved
- **Observed:** After moving `env/target` to `build/target`, native builds failed to read Tauri plugin permission files still pointing to `env/target/.../out`.
- **Investigation:** Cached build-script outputs contained absolute paths; checking the regenerated outputs confirmed the new `build/target` location. Debug cleanup did not clear the release profile.
- **Root cause:** Relocated generated dependency output retained its original absolute paths.
- **Resolution:** Validate the absolute `build/target` path stays inside the workspace, then clean the affected packages for the profile being built. Release command: `cargo clean --offline --locked --release --manifest-path src-tauri/Cargo.toml --target-dir <absolute build/target> -p tauri -p tauri-plugin-dialog -p tauri-plugin-global-shortcut -p tauri-plugin-fs -p webview2-com-sys -p libsqlite3-sys`. Regenerate through `scripts/dev.ps1 -Build`; preserve `build/releases` and portable data.
- **Result:** Debug/native checks and the 0.1.3 Windows release build passed after the corresponding profile cleanup.
- **Remaining:** None identified
- **Blocked by:** None

### Search stopped receiving typing after loading another page

- **Status:** resolved
- **Observed:** In 0.1.3, activating Load more clips moved keyboard focus away from search, so subsequent typing did not filter history.
- **Investigation:** Two browser regressions reproduced lost focus after mouse activation and while a page request was pending. Successful loading explicitly focused the new clip's Copy button.
- **Root cause:** Pagination coupled logical selection to button focus instead of keeping the search input active.
- **Resolution:** Focus search immediately when loading starts; scroll the selected result or retry button without moving keyboard focus. Keep the first new clip selected for Down/Enter navigation. Native/core storage behavior is unchanged.
- **Result:** All 34 browser cases pass, including typing after loading, typing during a pending page with stale-result rejection, keyboard pagination, and failure/retry focus.
- **Remaining:** None identified
- **Blocked by:** None

## Pending and External Dependencies

### macOS desktop acceptance

- **Status:** waiting
- **Waiting for:** Native desktop acceptance of the delivered universal app. Mac compilation, core tests and package integrity are complete; SSH access was verified on November 4.
- **Owner:** User
- **Why it matters:** Build/package checks do not establish GUI, clipboard or real multi-device behavior, and Intel runtime was not exercised on the ARM64 host.
- **Next action:** Verify app launch, clipboard capture/copy, tray, shortcut, LAN/file paste and startup on macOS; keep those results separate from the completed build checks.

### GameViewer clipboard runtime validation

- **Status:** waiting
- **Waiting for:** A two-computer GameViewer session using the 0.1.10 build, with actual text/image history Copy and source-owner observations.
- **Owner:** Unknown
- **Why it matters:** Pure helpers establish the filter's decisions, but not the forwarder's actual clipboard formats, ownership or timing.
- **Next action:** Verify repeated history Copy, normal independent copies and the two-second boundary; record the runtime outcome in the existing history-Copy problem before changing its monitoring status.

### Additional desktop runtime environments

- **Status:** waiting
- **Waiting for:** macOS desktop acceptance and Linux runners/devices covering the eventual supported OS, compositor, and file-manager matrix. The Mac build/core/package checks are complete.
- **Owner:** Unknown
- **Why it matters:** Windows evidence does not establish cross-platform capture, file paste, shortcut, focus, or deployment correctness.
- **Next action:** Run CI/core suites and native acceptance cases on those environments; publish actual capabilities and gaps. Test X11 and Wayland separately.

## Decisions and Constraints

- Product targets Windows/macOS/Linux together; Windows is the validated host, not a decision to make the product Windows-first. A shared visual direction is desired for mobile/web. Fast/small/low overhead remains a preference, but is not the overriding product priority; functionality, portability, and usable UI matter.
- Preserve complete accepted representations together in one block. File/folder history stores original paths/metadata, not file contents or a historical file snapshot; missing/changed sources produce actionable errors. Copy paths is a fallback. No silent text truncation.
- Default activation copies to the OS clipboard; the user pastes into the target app. The user chose successful Copy and close for the side panel; the main panel stays available. Place shortcut invocation near the editing caret or pointer. Automatic paste/focus restoration is future work. Pinned clips retain chronological ordering in All, with a separate Pinned view.
- `.scclip` is a versioned standalone SQLite snapshot, not a copied live WAL file. It carries events/payloads/pin/local-only flags but excludes preferences and the local device-identity setting. Import validates before transactional merge; existing local event IDs and flags win. Receiving retention applies after import. Storage and archives are currently unencrypted; manual export includes local-only blocks.
- Browser storage is local IndexedDB plus SQL.js snapshots, with Web Locks/BroadcastChannel. Browser capabilities are deliberately explicit; mobile web UI is not a native background clipboard manager.
- Stage 2 implementation: each peer keeps its own DB; pair/trust approved devices and automatically synchronize new copies and shared changes, retaining Sync now and initial startup catch-up. Synchronize text/images eagerly and transfer file/folder bytes on demand. Show device/source provenance; an IP alone is not stable identity or authorization. Do not synchronize live DB files or automatically mirror another device's current OS clipboard.
- The user selected automatically paired groups on October 14. Approval of one member permits its validated introductions, merging connected groups into normal pinned peers. Existing pins and saved endpoints survive gossip. Local Remove prevents automatic reintroduction only here; explicit approved re-pair clears its persistent block. Group-wide removal/admin roles are not implemented. All members need 0.1.11 for automatic introductions; protocol-1 history/file framing and archive schema remain compatible with older builds.
- Protocol 1 uses stable event IDs, MIME-scoped payload hashes, exchanged per-item logical revisions and `(counter, actor)` conflict resolution. Shared deletion wins permanently. Local removal/retention retains knowledge of shared revisions and does not delete on peers or repeatedly redownload equal revisions. Local-only changes send content-free withdrawals for previously shared items; never-shared private IDs remain excluded. Sync metadata and keys live in namespaced settings rows and are excluded from schema-1 archives. Tombstone retirement/reset is unimplemented.
- Download and Copy are separate entry points to the same on-demand transfer service. Download saves a durable user copy; Copy caches verified content, then publishes local references. Neither action changes the stored original paths or embeds files in archives. Requests identify a shared clip ID rather than a remote filesystem path; its originating approved device or an explicitly approved replacement serves uncached bytes. Cached content remains reusable offline. Folder manifests, source checks, integrity, cancellation/retry, owned-partial cleanup and cache policy are implemented; exact LocalSend interoperability is not decided.
- Recovery is explicit and preserves history origins. Original ID/key restoration keeps current history/settings and applies only at startup; only one installation may run that identity. Lost-key recovery grants selected file clips and exact references to the current installation, with separately approved origin-to-pinned-source routes on each peer. Group introductions do not approve replacements. Old identities remain locally retired/blocked; removed routes are checked between encrypted frames. Recovery metadata and credentials remain excluded from archives; already received caches cannot be recalled. No automatic matching by name, IP or hardware ID is used.
- Native iOS/iPadOS is a later companion edition with explicit/user-initiated capture/copy; desktop-style continuous capture is not a promised mobile capability. Encryption at rest, native mobile, Wayland integration, exact historical file snapshots, and transfer resume are not implemented.
- Preserve older releases and user data. Do not run the packager again at an existing version to replace its files; increment the version for another distributed build. Do not mutate global toolchains/settings as a substitute for the project-local environment.

## Next Actions

1. Verify GameViewer text/image history Copy with 0.1.10, including ordinary independent copies, repeated echoes and expiry. Validate text/HTML/RTF/image/file/folder copy and paste, busy clipboard behavior, source exclusions, privacy markers, and shortcut/panel behavior across representative Windows source apps and elevation/DPI/monitor configurations. Reuse isolated fixtures.
2. Obtain macOS/Linux runtime evidence, including file URLs with special characters, X11/Wayland behavior, deployment prerequisites, and source-attribution capabilities; establish the published support matrix.
3. Collect the release performance baseline and large-item/retention/storage stress results before promising latency, RAM, or disk budgets. Keep proposed targets separate from measurements.
4. Update an A–B–C installation to 0.1.11 and verify group discovery without new copies, direct A–C sync/file transfer with B offline, saved-address reachability, local removal/re-pair and startup opt-out. Continue physical LAN/firewall/VPN and cross-OS validation, real file-manager paste, large transfers, disk exhaustion, shutdown/retry and clipboard-protected cache pressure. Separate measured results from native-core and browser IPC evidence.
5. Validate Recover this device on physical computers with 0.1.12: preserved current/old clips, original-data restoration and restart, local file Copy/Download, independent replacement approvals, removals and private clips. Use 0.1.15 or another unused version for subsequent distribution. Preserve 0.1.14 and earlier releases. Address signing/resource warnings as release hardening proceeds.

6. Validate 0.1.13 automatic startup at real Windows sign-in: enable/disable, tray-only launch, manual reopen/singleton behavior, portable move/version update and paths with spaces/Unicode. Exercise macOS/Linux startup separately.

## Open Questions and Conflicts

- Product/distribution name and licensing: a Microsoft Store product already uses SuperClipboard; the working project name does not settle public naming or legal availability.
- Minimum OS versions/architectures/Linux environments and first public mobile/web scope remain undecided. Browser edition standalone versus desktop companion is also open.
- Protocol 1 and pin conflict rules are implemented and tested; both peers need a protocol-1 build, and file transfer needs 0.1.6 capability on the origin. Physical cross-OS validation, tombstone/retired-peer policy, tuning the implemented transfer/cache limits, encryption at rest and exact LocalSend interoperability remain open. Prototype archive import retains local-wins flags, with a tombstone check preventing archive restoration of shared-deleted IDs.
- The design still lists default shortcut, retention, archive extension/schema, and capture limits as open; the prototype now has concrete defaults above. Treat them as implemented defaults, not immutable final product policy.

## Excluded or Low-Relevance Information

- Earlier C#/WinUI/Avalonia and other stack proposals are superseded by the selected Vue/Tauri/Rust/SQLite implementation; preserve the design goal rather than reopening stack selection.
- Detailed competitor/store claims and individual feedback remain in the research reports. They were not independently benchmarked and are not current product capability evidence.
- Initial absence of Git, fixed `superclipboard.exe` naming, and early 0.1.0-only delivery instructions are superseded by the current repository and versioned releases.
- Temporary usage-limit approval failures and already-finished test-process locks do not constitute active blockers. Credentials, personal clipboard contents, unrelated project memories, and transient process IDs are excluded.
