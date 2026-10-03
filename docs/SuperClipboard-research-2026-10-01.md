# SuperClipboard: feasibility, comparable apps, and design advice

Research date: 1 October 2026. This is a proposal, not an implementation or an approved specification. Sources are official product documentation, project repositories, and first-person user reports. I have not installed or benchmarked these apps. Performance comparisons below are architectural judgments; numerical targets are proposed acceptance criteria.

## Recommendation

Build a Windows-first, local clipboard manager with a portable data format. Use SQLite for history, preserve each detected copy as a block, and store repeated payloads once. Keep capture, storage, and the UI separate so the main panel can load previews without loading the whole history.

For the strongest emphasis on package size and idle RAM, start with C++20, Win32, Direct2D/DirectWrite, and SQLite. This requires more UI work than a framework. If cross-platform delivery becomes an immediate requirement, C++/Qt and SQLite is the more established choice. Rust/Slint and SQLite is a credible alternative worth testing if Rust is preferred.

The product opportunity is a clear combination of compact previews, predictable paste behavior, portable history, and an explicit storage budget. Most individual features already exist in competitors. A block interface alone will not establish a strong advantage.

## 1. Are the proposed features feasible?

| Feature | Feasibility | Design detail |
| --- | --- | --- |
| Portable application and standalone history file | Yes | An executable or portable folder plus a SQLite data file. Keep settings and an optional background asset in that file if complete data portability is required. |
| Merge stored history with the current clipboard | Yes, with timestamp limits | Preserve saved timestamps. Newly observed content can be timestamped when captured; an item already present when the app starts has an unknown original copy time. |
| One block per copy | Yes, for detected clipboard updates | A block needs an identity, timestamp, preview, and several possible clipboard representations. Notifications are not a permanent log of all physical Copy commands. |
| Global shortcut | Yes | Use the OS hotkey service and detect shortcut conflicts. Restore the correct target before automatic paste. |
| Light/dark theme and custom image background | Yes | A static, resized background is straightforward. Decode it once and preserve text contrast. Large images and continuous visual effects increase memory or rendering work. |
| Small package, low RAM, low disk use | Achievable within a defined workload | The main limits come from retained payloads, decoded images, caches, indexes, and bundled runtimes. There is no bounded disk guarantee with indefinite unlimited capture. |
| Text, images, file references | Yes for common formats | Preserve text exactly, save image bytes, and store file lists as paths. File references do not transport the referenced files. |
| LAN sharing later | Yes | Give events stable IDs and an originating device ID now. Add pairing and transport after capture and paste are reliable. |

Windows provides [clipboard change listeners](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-addclipboardformatlistener), [sequence numbers](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-getclipboardsequencenumber), and [global hotkey registration](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-registerhotkey).

## 2. Comparable apps

The last column evaluates fit with SuperClipboard's goals. It is not an exhaustive list of missing features.

| App | Platform / distribution | Functions and advantages | Limitations or tradeoffs for this project |
| --- | --- | --- | --- |
| Windows Clipboard History | Built into Windows | Win+V, pins, text/HTML/bitmap history, account-based text synchronization. Useful baseline for effortless access. | Microsoft documents 25 history entries and 4 MB per item. Unpinned history clears on restart. It does not provide the proposed portable history archive. [Microsoft support](https://support.microsoft.com/en-gb/windows/apps/using-the-clipboard) |
| Ditto | Windows; official portable package | Stores text, images, HTML, and custom formats in a database; global shortcut and direct paste. The closest functional reference. Computer-to-computer sending already exists. | Much of the proposal overlaps with Ditto. SuperClipboard needs a clearer workflow or measurable resource advantage. Compare against its actual behavior before claiming an advantage. [Project](https://github.com/sabrogden/Ditto), [network settings in source](https://github.com/sabrogden/Ditto/blob/master/Debug/Language/English.xml) |
| CopyQ | Windows/macOS/Linux; Windows portable ZIP | Multiple formats, search, tabs, notes, tags, scripting, custom shortcuts, and appearance settings. Excellent reference for format handling. | Its extensive configuration is a different product direction from a minimal clipboard panel. Linux integration depends on the desktop environment. [Project](https://github.com/hluk/CopyQ), [known issues](https://copyq.readthedocs.io/en/latest/known-issues.html) |
| CLCL | Windows; ZIP distribution | Clipboard formats, templates, picture previews, popup menu, exclusions, and plugins. Official ZIP is listed as 537 KB, a useful package-size reference. | Menu-oriented interface; the official page's latest listed release is from December 2022. Archive size does not measure RAM, speed, or current compatibility. [Official page](https://nakka.com/soft/clcl/index_eng.html) |
| ClipClip | Windows | Text/image/file capture, saved folders, pins, previews, transformations, screenshots, and cloud-drive integration. Useful reference for organizing clips. | Broad productivity-tool scope adds interface complexity. Its current site advertises 1,000 automatic history clips. A portable standalone archive was not established from the reviewed pages. [Features](https://www.clipclip.com/features) |
| ClipboardFusion | Windows manager; companion sync clients | History, pins, search, hotkeys, triggers, C# macros, image handling, and account-based synchronization. Strong reference for automation. | Online sharing is a Pro feature. Its documented account-based sync differs from the proposed local LAN workflow. [Features](https://www.clipboardfusion.com/Features/), [Free/Pro comparison](https://www.clipboardfusion.com/Compare/) |
| Maccy | macOS | Native interface, keyboard search and selection, local storage, and deliberately narrow scope. Useful reference for quick access. | macOS only. Minimal UI does not itself prove a low resource ceiling; retained representations and cleanup still matter. [Official page](https://maccy.app/) |
| Paste | Mac/iPhone/iPad | Visual previews, search by time/app/device/type, pinboards, and private iCloud synchronization. Useful reference for recognizable content previews. | Apple ecosystem; paid plans currently include subscription and lifetime options. Its storage/sync model differs from a Windows portable archive. [Product guide](https://pasteapp.io/help/explore-paste), [pricing](https://pasteapp.io/pricing) |

Use Ditto as the functional baseline, CLCL as the package-size reference, CopyQ as the format and automation reference, and Maccy/Paste as interface references. Do not treat vendor speed descriptions as comparable benchmarks.

## 3. Feedback and what it implies

These examples identify useful failure cases. They are not a representative survey, and issue trackers overrepresent problems.

| Evidence | What was reported or documented | Implication for SuperClipboard |
| --- | --- | --- |
| [Public app discussion](https://www.reddit.com/r/macapps/comments/1m5s1tn/clipboard_manager_app_recommendations_whywhy_nots/) | Some users explicitly prefer Maccy's small scope and describe a clipboard manager as valuable when it stays simple. Other participants prefer richer organization or previews. | Make keyboard search and selection the default path. Put optional organization behind a small set of controls. |
| [Ditto issue #862](https://github.com/sabrogden/Ditto/issues/862) | A user wanted selection to copy without automatically pasting. The maintainer explained that the feature and setting already existed. | Distinguish Copy and Paste visibly. Discoverability matters even when the underlying feature is implemented. |
| [Ditto issue #794](https://github.com/sabrogden/Ditto/issues/794) | A February 2025 report described a five-second paste delay and was closed after the reporter identified antivirus scanning as the cause. | Measure paste latency on realistic machines. Keep file reads and expensive work away from the final paste action. This report does not establish a general Ditto performance defect. |
| [CopyQ's current memory guidance](https://github.com/hluk/CopyQ/blob/master/docs/faq.rst) | Loaded tabs retain smaller item data; larger separately stored data is loaded on demand. The documentation offers unload and storage-threshold controls. | Keep resident memory bounded independently of total history size. Expose cache and storage usage clearly. |
| [Maccy issue #1496](https://github.com/p0deje/Maccy/issues/1496) | An August 2026 report, open when checked, describes a 1.89 GB store despite a 100-item history limit, with orphaned payload records dominating usage. This is the reporter's diagnosis, not an independently reproduced result. | Evict payloads, thumbnails, and search records along with events. Test repeated insert/delete cycles, not just the number of visible items. |

The practical lessons are predictable paste behavior, bounded memory, explicit byte retention, and complete cleanup.

## 4. Windows first versus cross-platform from the start

| Dimension | Windows first | Windows/macOS/Linux from the start |
| --- | --- | --- |
| Development scope | One clipboard implementation, hotkey system, and packaging path. Earlier usable release. | Several platform integrations and packaging paths. More work before behavior is consistent. |
| Resource control | Can use Windows system libraries directly and avoid bundling a large UI runtime. | Shared UI frameworks reduce duplicate UI work, but may introduce additional deployment dependencies. A native cross-platform app can still be efficient. |
| Paste behavior | One focus and input model to validate. Elevated target applications still need a fallback. | Separate focus/input rules, macOS accessibility permission, and Linux desktop differences. |
| UI | Easier to follow Windows conventions. Direct custom rendering requires accessibility and text-input work. | Shared cards/themes are easier with a framework. Native appearance and behavior still vary. |
| File references | Windows paths and Explorer file copying are a clear initial target. | Windows paths, POSIX paths, file URLs, and shortcuts need platform-aware handling. |
| Testing | More time for payload fidelity, import/export, and performance on Windows. | Test each OS, package, and desktop integration; Linux X11/Wayland and compositor differences expand the matrix. |
| Future reach | Later ports require new integrations and potentially a new UI. A shared data format reduces that work. | Wider audience immediately; fewer opportunities to assume Windows-specific behavior in the core. |

CopyQ's [known issues](https://copyq.readthedocs.io/en/latest/known-issues.html) demonstrate actual macOS permission and Wayland/GNOME integration differences. A cross-platform UI toolkit does not eliminate them.

Recommendation: choose Windows first unless there is an immediate requirement to use SuperClipboard on another OS. Keep a platform-independent event model and storage layer. Put clipboard capture, hotkeys, target focus, and paste behind small platform interfaces. This preserves useful code without pretending that a later port is free.

Portable also needs two definitions: portable deployment means running without an installer; portable data means moving the saved archive. It does not mean that a Windows executable runs on macOS or that a saved Windows file path becomes valid there.

## 5. Technology options

The resource assessments are expectations from architecture, not measured rankings.

| Stack | Advantages | Disadvantages | Fit |
| --- | --- | --- | --- |
| C++20 + Win32 + Direct2D/DirectWrite | Direct OS access; close control of allocation and dependencies; strong candidate for a tiny Windows resident app. | Most manual UI work; memory safety requires care; custom controls need IME, keyboard, DPI, and accessibility support. | First choice if tiny footprint is the strongest constraint. |
| Rust + Slint + native clipboard integration | Memory safety in ordinary Rust code; declarative UI; native binaries for all three desktop platforms. | OS integrations still need platform code; toolkit behavior and resource use need a realistic prototype. | Good alternative if Rust is preferred and later portability matters. |
| C# + WPF | Mature Windows controls, binding, accessibility, and text input. Often faster to develop a polished Windows utility. | Self-contained deployment includes the .NET runtime; size and RAM targets may be harder than a direct native implementation. | Good if development speed is more important than minimum footprint. |
| C++ + Qt | Established cross-platform UI and clipboard APIs; shared UI and storage code. | Additional libraries and packaging work; platform-specific clipboard/paste issues remain. | First choice if all three OSes are required immediately. |
| Rust + Tauri + web UI | Convenient card layout and themes for a team familiar with web development; system WebView use can reduce application package size. | WebView runtime dependency complicates fully offline portability. A small app package is not a measurement of its complete runtime footprint. | Consider if web UI productivity outweighs the strictest footprint target. |
| Electron | Mature web UI workflow and broad ecosystem. | Bundles Chromium and Node.js; a substantial dependency baseline for this narrowly scoped resident utility. | Weak fit with the stated priority on tiny deployment. |

References: [Direct2D](https://learn.microsoft.com/en-us/windows/win32/direct2d/direct2d-overview), [DirectWrite](https://learn.microsoft.com/en-us/windows/win32/directwrite/direct-write-portal), [Slint desktop](https://slint.dev/desktop), [Qt](https://doc.qt.io/qt-6/qt-intro.html), [.NET deployment](https://learn.microsoft.com/en-us/dotnet/core/deploying/), [Tauri Windows deployment](https://v2.tauri.app/distribute/windows-installer/), [Electron architecture](https://www.electronjs.org/docs/latest/).

Tauri's current documentation estimates roughly 180 MB added when bundling a fixed WebView2 runtime. Using the installed runtime avoids that bundle, but makes it a prerequisite. That figure is a documentation estimate, not a SuperClipboard measurement.

Before selecting a stack permanently, test a release-build tray app with a global shortcut, 100 visible blocks, image thumbnails, a search field, and a background image. Measure both the hidden and open-panel states. Include all child processes, native dependencies, and decoded image memory.

## 6. Blocks, content formats, and timestamps

A block should represent one captured copy event. Its display type is a UI choice; its payload can contain multiple representations. Windows explicitly supports several [formats for the same copied content](https://learn.microsoft.com/en-us/windows/win32/dataxchg/clipboard-formats).

For example, a copied browser fragment may contain plain text, HTML, and an image. Store the supported representations together. Normal Paste republishes them; Paste as Plain Text republishes only the text. Keeping only the displayed preview can lose formatting or change what the target app receives.

Suggested logical structure:

```text
BlockEvent
  event_id              stable UUID; preserved on export/import
  origin_device_id      identifies the originating installation
  local_sequence        preserves local observation order
  captured_at_utc        observed copy time, or first observation on startup
  timestamp_provenance  live_capture / startup_observation / imported
  display_kind          text / image / files / mixed
  preview               bounded text or thumbnail reference
  representations       format name -> shared payload hash
  pinned                retention protection

Payload
  hash                  digest of format identity and exact encoded bytes
  format_name           stable name, not a machine-local registered number
  codec                 optional lossless storage compression
  raw_size
  encoded_bytes
```

Copying `hello` at 10:00 and again at 10:05 creates two events referencing the same payload. Re-importing the same archive creates no additional events because the event IDs already exist. Do not equate equal bytes with the same event.

Use captured UTC time for ordinary display ordering, with deterministic tie breakers. Keep a local sequence for clock changes. Across devices, wall-clock sorting is approximate when clocks disagree; an ID or timestamp alone cannot prove true global chronology.

The ordinary Win32 clipboard APIs provide current data and a change sequence, not a universal original-copy timestamp. Therefore, startup content first observed at 10:10 must not be presented as definitely copied at 10:10. Show its provenance or label it as current clipboard content. [Sequence-number API](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-getclipboardsequencenumber)

Register the listener before taking the startup snapshot and reconcile sequence changes. Avoid inventing another copy event every time the panel opens. Capture cannot recover content already overwritten while the app was stopped, and rapid updates or delayed rendering can prevent a complete snapshot. The promise should be to retain supported content successfully captured by the running app.

## 7. Handling each proposed content type

| Type | Store | Display / paste behavior |
| --- | --- | --- |
| Text | Full Unicode text without modifying whitespace, line endings, or code. Preserve common HTML/RTF representations when supported. | Bounded preview; full text on demand; normal paste and plain-text paste. Oversized content must be handled explicitly rather than silently truncated. |
| Image | Existing encoded image bytes where available; otherwise lossless encoding of supported bitmap data. | Small thumbnail; full image loaded for preview or paste. Verify transparency and color behavior. Avoid repeatedly storing synthesized equivalent bitmap formats. |
| File / folder | Ordered list of original paths and origin device. | File names, count, and existence status checked on demand. Recreate a real file-list clipboard representation for Explorer; provide Copy Path separately. |

Use paths as the internal representation rather than creating one `.lnk` for every copy. A shortcut is Windows-specific, adds filesystem objects, and does not embed the target file. It can be an optional export action.

The [Shell clipboard formats](https://learn.microsoft.com/en-us/windows/win32/shell/clipboard) distinguish existing file lists (`CF_HDROP`) from virtual file content (`CFSTR_FILEDESCRIPTOR` / `CFSTR_FILECONTENTS`). An email attachment may have no existing path. Such content needs a separate capture policy; do not claim universal file support in version 1.

For historical file blocks, default to copying files when replayed. A historical Cut operation can otherwise move a source file much later. Make any move action explicit.

## 8. SQLite and portable storage

Yes, introduce a tiny embedded database. SQLite can store metadata, text, images, thumbnails, settings, and the optional background in one cross-platform data file. It requires no database service. Its [stable single-file format](https://www.sqlite.org/onefile.html) matches the proposed portability requirement.

A practical logical schema has events, representations, shared payloads, settings, and an optional search index. Store binary data as BLOBs rather than Base64. Enable and test relationship cleanup, and delete shared payloads only when no remaining event references them.

For version 1, keep the payloads inside SQLite. External blob files become an option only if measurements show a useful benefit; they make the working store harder to move as a unit. A single JSON file makes inspection easy, but rewriting an ever-growing file, updating entries, indexing search, and recovering from interrupted writes become application responsibilities.

The database is not guaranteed to be literally the only file during operation. Rollback journaling can create a temporary journal; WAL mode uses `-wal` and `-shm` sidecars. WAL permits reader/writer concurrency, but requires checkpoint management. Benchmark both modes on local SSD and removable storage rather than selecting WAL automatically. [SQLite WAL](https://www.sqlite.org/wal.html)

Export should produce a completed, closed snapshot using the [SQLite backup API](https://www.sqlite.org/backup.html) or [VACUUM INTO](https://www.sqlite.org/lang_vacuum.html). Write to a new destination and expose the result only after success. Copying only a live database file can omit committed WAL data. Do not use concurrent access to one live database on a shared network folder as the LAN synchronization mechanism.

Import should validate the application/schema version, check payload consistency, merge events by ID in a transaction, and preserve timestamps. Identical payloads can be shared while distinct copy events remain distinct. Keep file references explicitly identified as references: the exported archive is self-contained for stored text/images, not for external target files.

Deleting rows can leave reusable pages without shrinking the database file. Offer compaction after substantial cleanup or create compact exports; do not run a full rebuild after every deletion. [SQLite VACUUM](https://www.sqlite.org/lang_vacuum.html)

For large histories, SQLite [FTS5](https://www.sqlite.org/fts5.html) supplies full-text indexing. Choose search semantics deliberately: word matching, code substring matching, and Chinese text are different needs. Trigrams help substring search, add disk cost, and need a separate path for very short queries. Test actual queries such as `SMP_LDM`, `foo_bar`, and two-character Chinese words.

## 9. Capture and rendering architecture

```mermaid
flowchart LR
    A[OS clipboard notification] --> B[Dedicated capture thread]
    B --> C[Owned snapshot of supported formats]
    C --> D[Bounded processing queue]
    D --> E[Hash and lossless encode]
    E --> F[SQLite event and payload store]
    F --> G[Paged metadata and thumbnails]
    G --> H[Virtualized block panel]
    H --> I[Publish selected formats]
    I --> J[Restore target and paste]
```

Use a dedicated capture path to acquire supported clipboard data while available; do not defer the actual read until a worker eventually reaches the queue. Close clipboard access promptly. Perform hashing, image encoding, thumbnail creation, database writes, and expensive previews after obtaining owned data, away from the UI thread.

Load only a page of block metadata and the visible previews. Bound caches and pending payloads by bytes. Reuse an encoded image when possible; avoid decoding all images to populate the list. Render only when the panel changes rather than continuously while hidden.

Tag or otherwise recognize SuperClipboard's own clipboard writes so selecting history does not create a capture/paste loop. Preserve a separate notion of last-used time if recency-on-paste is desired; do not silently overwrite the original capture timestamp.

The background image should be resized for the panel, loaded once, and drawn below cards with adjustable opacity. Native UI must also handle keyboard navigation, IME composition, screen readers, high contrast, and different DPI settings. These are reasons to choose a framework if manual UI work becomes disproportionate.

Automatic paste requires target/focus restoration and input injection. Windows restricts [SendInput](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-sendinput) across integrity levels. Provide Copy Only as a usable fallback for elevated or otherwise incompatible targets.

## 10. Retention, privacy, and performance

“Save all text forever” is an optional retention mode, not a low-disk guarantee. Make age, event-count, and byte limits explicit. Pins may bypass ordinary eviction, but still count toward storage usage; show when pinned content fills the budget. Limit oversized capture and explain skipped content rather than storing a truncated block as if it were complete.

A 3840 x 2160 image with four bytes per pixel occupies approximately 31.6 MiB when decoded:

```text
3840 * 2160 * 4 / 1024^2 = 31.64 MiB
```

The storage encoding can be much smaller, but capture and rendering can temporarily need more than that buffer. An idle-RAM goal cannot also be the universal peak-RAM limit for arbitrary images.

Include pause capture, application exclusions, deletion, and recognition of sensitive clipboard markers in the basic design. Windows distinguishes exclusion from history and exclusion from cloud upload; do not interpret a no-upload marker as an identical instruction about local storage. A conservative configurable policy can exclude both. [Microsoft clipboard markers](https://learn.microsoft.com/en-us/windows/win32/dataxchg/clipboard-formats), [CopyQ's implementation policy](https://copyq.readthedocs.io/en/latest/security.html)

Portable history can contain secrets. If encryption is added, define whether it protects only exports or the working database too. Device-bound encryption needs a deliberate unlock/export path before it can support moving the store to another machine. Do not describe an unencrypted local archive as encrypted or secure solely because it stays local.

Proposed initial performance criteria, to validate on a specified reference machine:

| Metric | Initial target / test |
| --- | --- |
| Hidden resident memory | Aim for under 30 MiB for a minimal native build after buffers have settled. Include private memory, working set, and GPU allocations in the report. This is a target, not a promise. |
| Idle CPU | No continuous UI rendering or unnecessary polling; inspect CPU over a long idle interval. |
| Warm panel opening | p95 below 100 ms with 10,000 ordinary text events and a mixed image history. |
| Search | Responsive typing with realistic English, code, Chinese, and very short queries; separately test 100,000 events. |
| Image workload | Repeated 4K screenshot capture, scrolling, paste, deletion, and cache release; record peak memory rather than applying the idle limit. |
| Storage stability | Fill/evict repeatedly and confirm that live payloads, thumbnails, indexes, and journal files stabilize under the configured policy. |
| Portability | Run from a moved writable folder on a clean supported Windows system; export while capturing; import the same archive twice. |
| Paste fidelity | Test a browser, plain-text editor, code editor, Word/Excel where available, image editor, Explorer, and an elevated target. |

An event-count limit alone cannot constrain disk use. Physical file size also depends on free pages, journal state, and compaction. Separate application overhead from retained user payload size when comparing apps.

## 11. First release and later LAN sharing

Version 1 should include:

1. Portable Windows launch, tray control, and configurable global shortcut.
2. Reliable capture of Unicode text, common supported rich text, images, and existing file lists.
3. A virtualized block panel with keyboard search, thumbnails, timestamps, and type indicators.
4. Separate Copy, Paste, and Paste as Plain Text actions.
5. SQLite persistence, snapshot export, and repeatable import merging.
6. Pin/delete, capture pause, exclusions, retention settings, and visible storage usage.
7. Light/dark themes and a static custom background with opacity control.

Keep OCR, scripting, nested block editing, translation, account-based cloud sync, and LAN automation for later. Stable block IDs can support future tags and references without building a complete note editor now.

Assuming “LAM sharing” means LAN sharing, start with paired devices and an explicit Send action for text/images. Add automatic synchronization only after provenance and loop suppression work. Pairing, authenticated encrypted transport, stable event IDs, payload hashes, and deletion propagation are part of that feature's design. Use tombstones if synchronized deletion should prevent old imports or peers from restoring deleted events.

A file path sent to another computer is only a reference. Actual file transfer is a separate feature. A shared content model helps future synchronization even if version 1 remains Windows-only.

Before implementation, the decisions that matter most are the initial OS scope, the acceptable package/idle-memory budget, whether repeated copies remain separate in the visible list, retention defaults, rich-format fidelity, and whether encrypted working storage is required in the first release. The proposal above keeps these decisions explicit without committing the repository to a stack.
