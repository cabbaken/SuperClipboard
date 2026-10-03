# SuperClipboard: Product Requirements and Technical Design

**Version:** 0.1  
**Date:** 2026-10-02  
**Status:** Product draft for review; no implementation or performance results are claimed.

This document consolidates the current product direction. The selected stack is **Vue + TypeScript + Tauri + Rust + SQLite**. Windows, macOS, and Linux are design targets from the start. Earlier research notes remain useful evidence, but their Windows-first and alternative-stack recommendations are superseded by this direction.

“Confirmed” identifies requirements stated in the discussion. “Proposed” identifies design choices or delivery plans that still need review. “Open” identifies a decision or technical result that has not been established.

## 1. Product definition

SuperClipboard is a clipboard manager that captures supported copied content, presents each captured copy as a block, and makes that content easy to find and reuse. It keeps history locally, supports a standalone history archive, and will share history and transfer referenced files between approved devices on a LAN.

The main workflow is:

1. Copy something while SuperClipboard is running.
2. Invoke the panel with a global shortcut.
3. Search or filter the history and recognize the desired block.
4. Copy or paste that block, preserving supported content formats.

The product should feel simple and familiar. Fast response, low idle resource use, and modest storage overhead are important quality goals. They do not take priority over reliable capture, predictable paste, and usable platform integration.

The block concept takes inspiration from Siyuan: one recognizable unit of content with metadata and actions. It does not imply a document editor, nested block system, or workspace application.

### Product opportunity

Pinning, search, cards, and themes already appear in comparable apps. The opportunity is their combination with portable history, understandable retention, source-app filtering, and direct LAN sharing across different operating systems.

SuperClipboard is currently a working title. A Windows Store clipboard app already uses the same name. A distinct public name should be selected before release. [Existing Store listing](https://apps.microsoft.com/detail/9nw4x6f4c4cl?hl=en-US&gl=HK)

## 2. Requirements and scope

| ID | Requirement | Status | Intended behavior |
| --- | --- | --- | --- |
| F01 | Cross-platform application | Confirmed | Design for Windows, macOS, and Linux together; provide a shared UI direction for iOS/iPadOS and web. |
| F02 | Portable history | Confirmed | Export and import a standalone file containing retained text, saved images, file references, and their metadata. |
| F03 | Saved history and current clipboard | Confirmed | Load saved history, reconcile the current clipboard, and display the resulting history by timestamp with clear timestamp provenance. |
| F04 | Block interface | Confirmed | Represent each successfully captured copy as a block with a bounded preview and full content available on demand. |
| F05 | Text, images, files, and folders | Confirmed | Save full supported text and image data. Save references for existing files/folders and transfer their contents only when requested. |
| F06 | Pin content | Confirmed | Persist pin state and protect pinned blocks from automatic history eviction. |
| F07 | Text search | Confirmed | Search complete stored text, including matches outside the preview. |
| F08 | Source-app filter | Confirmed | Filter by available capture-time application metadata, including an Unknown category. |
| F09 | Global invocation | Confirmed | Provide a configurable desktop shortcut with conflict handling and a fallback invocation method. |
| F10 | Appearance | Confirmed | Light and dark themes, plus a custom static image background. |
| F11 | LAN history sharing | Confirmed, planned | Provide manual synchronization and synchronization when SuperClipboard starts. Share text/image content and file/folder references. |
| F12 | LAN file transfer | Confirmed, planned | Use a LocalSend-style direct transfer workflow when the user requests a remote file/folder. |
| F13 | Resource efficiency | Confirmed | Keep capture, retrieval, storage, and transfers efficient; establish measured resource budgets. |
| R01 | Predictable copy/paste actions | Proposed baseline | Separate Copy, Paste, Paste as Plain Text, and Copy Path where applicable. |
| R02 | Capture controls | Proposed baseline | Pause capture, exclude apps where attribution is available, and mark individual blocks as local-only. |
| R03 | Retention and deletion | Proposed baseline | Configure retention, delete selected blocks, clear unpinned history, and show storage usage. |
| R04 | Keyboard and accessibility | Proposed baseline | Support keyboard navigation, visible focus, scaling, screen readers, and readable previews. |
| R05 | Continuous history sync | Optional later feature | Propagate new history while devices are running; startup sync alone does not do this. |

OCR, tags, text transformations, paste queues, cloud accounts, and collaboration are outside the proposed initial scope. These can be reconsidered after the main workflows are reliable.

## 3. Platform behavior

Shared UI does not imply identical operating-system capabilities. The application must describe its supported behavior accurately on each target.

| Target | Intended role | Integration limits to validate |
| --- | --- | --- |
| Windows | Resident desktop history manager, panel, file references, LAN peer | Clipboard format fidelity, hotkey conflicts, focus restoration, elevated target apps, and WebView2 deployment. |
| macOS | Resident desktop history manager, panel, file URLs, LAN peer | Source-app attribution, permissions for automatic paste, native menus, and Finder file-paste behavior. |
| Linux | Resident desktop history manager, panel, file references, LAN peer | Test X11 and Wayland separately, including supported GNOME/KDE environments. Clipboard monitoring, shortcuts, and automatic paste need environment-specific validation. |
| iOS/iPadOS | History viewer and sharing client with explicit capture/copy | Use foreground or user-initiated clipboard actions. Image/file integration and background LAN availability require separate work. |
| Web | History viewer with search, pins, import/export, and permitted copy/paste | Use browser storage or an authorized companion connection. Browser permissions and focus constrain clipboard access; the web page cannot independently supply desktop background capture or an OS global shortcut. |

Tauri's official clipboard plugin currently documents plain-text clipboard support on iOS and Android. Mobile image support needs native extensions. Its desktop read/write APIs are a starting point, not a complete history-monitoring and source-attribution implementation. [Clipboard plugin](https://tauri.app/plugin/clipboard/)

The Tauri hotkey library currently lists Linux **X11 only**. A Wayland implementation should use supported desktop facilities, such as the GlobalShortcuts portal, and offer a system-configured shortcut fallback where necessary. Portal availability does not establish support in every desktop environment. [Hotkey library](https://github.com/tauri-apps/global-hotkey), [GlobalShortcuts portal](https://flatpak.github.io/xdg-desktop-portal/docs/doc-org.freedesktop.portal.GlobalShortcuts.html)

iOS/iPadOS ordinarily suspend background applications, and programmatic access to another application's clipboard may require user approval. Continuous capture of every copy cannot be promised there. [Apple background execution](https://developer.apple.com/documentation/uikit/extending-your-app-s-background-execution-time), [Paste controls](https://developer.apple.com/documentation/uikit/uipastecontrol)

The browser edition must expose its actual capabilities through a separate adapter. Sharing the Vue frontend does not make Tauri commands available in an ordinary browser. [Browser Clipboard API](https://developer.mozilla.org/en-US/docs/Web/API/Clipboard_API)

**Open:** supported OS versions, Linux distributions/compositors, CPU architectures, and which mobile/web functions ship in the first public release.

## 4. Core user journeys

### Recover an earlier copy

The user copies a long code fragment from an editor, then copies several other items. They invoke SuperClipboard, type a fragment that appears beyond the card preview, and filter to that editor. Selecting the matching block restores the supported content for reuse.

Expected result: full-content search works, the source filter remains visible, and the pasted text preserves whitespace and line endings.

### Keep a reusable item

The user pins a command. It remains available after restart, retention cleanup, export, and import. The chronological All view keeps its normal order; the Pinned view provides direct access.

Expected result: pinning protects retention without making chronological browsing unpredictable.

### Move history to another computer

The user exports a history archive and imports it on another OS. Text and supported images are available. File references retain their source information, but their original paths may not be usable locally.

Expected result: repeated import does not duplicate existing events, and the interface distinguishes embedded content from external references.

### Retrieve a remote file

The user copies a folder on Computer A. After history synchronization, Computer B shows its block with the source device, last-known IP, original path, and availability state. The user selects Download and Copy, waits for transfer completion, and pastes the local cached folder into the destination file manager.

Expected result: file bytes move only when requested, progress is visible, and the final clipboard references point to local received files.

## 5. Block and capture semantics

A block represents a **captured copy event**, not merely a unique string or image. One copy can expose several formats, such as plain text and HTML. Supported representations belong to the same event.

Proposed block metadata:

- Stable event ID and originating device ID.
- Original capture time when known; first observation time otherwise.
- Timestamp provenance: live capture, startup observation, or imported history.
- Display type: text, image, files, or mixed.
- Source-app identity and attribution quality when available.
- Preview, pin state, optional label, and sharing state.
- References to retained content representations.

Equal content does not imply the same event:

```text
09:10  Copy "build failed" from a terminal -> event A
09:20  Copy "build failed" from a browser  -> event B

A and B remain separate events with separate provenance.
They may share the same stored text payload.
Importing A again does not create event C.
```

### Startup reconciliation and ordering

1. Load retained events and register the platform clipboard listener.
2. Read a consistent snapshot of the current clipboard where supported.
3. Reconcile any change observed during the snapshot.
4. Reuse a reliably identified existing event when possible. Otherwise record a startup observation with unknown original copy time.
5. Sort by original capture time when known, otherwise by observation time. Use deterministic tie breakers and retain local sequence information.

Opening the panel must not create another observation. Matching bytes alone are insufficient evidence that the current clipboard is the same historical event.

Across devices, timestamps provide an approximate chronology when clocks disagree. Synchronization must not use wall-clock time as its sole identity or progress mechanism.

### Capture reliability

Keep expensive encoding, indexing, and preview generation away from the native notification callback and UI thread. Commit a captured event and its available payloads consistently. Report unsupported or failed captures without inventing content.

Suppress clipboard changes produced by SuperClipboard through bounded write context and platform markers where available. Do not suppress every future occurrence of equal bytes: a user may intentionally copy the same text again.

The product promise is to retain supported content successfully captured while running. It cannot reconstruct clipboard content overwritten while stopped or guarantee observation of every physical Copy command.

## 6. Content handling

| Type | Retained content | Preview and reuse |
| --- | --- | --- |
| Text | Full supported Unicode text; common HTML/RTF representations where implemented | Bounded card preview, full text on demand, normal paste, and plain-text paste. Search normalization must not alter pasted bytes. |
| Image | Original supported encoded image data, or a lossless encoding of captured bitmap data | Small cached thumbnail; load the full image only for inspection or reuse. Validate transparency, dimensions, and color behavior. |
| File/folder | Ordered references, source device, original path, and available metadata | Show names/count, IP/path, and status. Copy Path is separate from placing real file references on the clipboard. |
| Mixed | Supported representations from the same copy event | Use a primary preview with type indicators; preserve compatible formats together. |

Text must not be silently truncated. If a configured size limit prevents capture, show that the item was skipped and why. “Save all text” means preserve complete accepted text; unlimited retention is a separate policy.

Store file paths or file URLs as references rather than generating a `.lnk` for every block. A Windows shortcut can be offered as an optional action. If the copied item itself is a `.lnk`, transferring that file does not transfer its target.

Virtual files, such as attachments with no existing filesystem path, require a separate content materialization path. Their support is open; do not represent them as valid existing-file references until implemented.

A historical file reference is not a historical file snapshot. The source may change or disappear after capture. Check availability when requested, detect common metadata changes, and show a Changed or Missing state. Exact copy-time file recovery would require optional source snapshots, with an explicit storage cost.

Cross-platform reuse should use defined portable representations, such as UTF-8 text and supported image encodings. Platform-specific formats may be retained separately, but cannot automatically be pasted on another OS.

## 7. Retrieval and interface

### Main panel

Use one compact panel with:

- All and Pinned views.
- A search field focused on invocation.
- Source-app, content-type, and origin-device filters with visible active chips.
- A scrolling block list with incremental loading.
- An optional full preview and context actions.
- Capture and synchronization status, shown without obstructing retrieval.

Each block shows its preview, timestamp, type, available source app/device, pin state, and appropriate primary action. Remote file blocks also show IP/path and transfer state. Protocol tokens, hashes, and database details belong in diagnostics rather than the everyday UI.

### Search contract

**Proposed default:** literal, case-insensitive substring matching with explicitly tested Unicode behavior. Search complete retained text, file names, and user labels. Image contents are not searchable without a later OCR feature.

Combine filters with AND across categories. Multiple selected source apps match any selected app within that category. Start with chronological results; fuzzy relevance ranking is deferred.

Examples include `build failed`, a fragment inside a long code block, `::`, and one- or two-character Chinese queries. Normalize only a derived search representation, preserving original payloads.

SQLite FTS5 is a candidate for indexed search, but trigram full-text queries do not cover strings shorter than three Unicode characters. Short queries need another matching path, and substring behavior must be validated against the actual index configuration. [SQLite FTS5](https://sqlite.org/fts5.html#the_trigram_tokenizer)

### Source-app filtering

Record attribution at capture time and distinguish confirmed platform evidence, inferred attribution, and Unknown. An arbitrary foreground window must not be labeled as a confirmed source.

Keep provenance per event, even when payload bytes are shared. Imported history retains original source metadata. Repasting a block does not rewrite its original source as SuperClipboard. Keep app identity separate from its display name and from the originating device.

### Copy, paste, and keyboard behavior

Provide explicit Copy, Paste, and Paste as Plain Text actions, plus Copy Path for file blocks. The default activation action remains open.

On desktop invocation, remember the prior target. Restore it before automatic paste where supported; provide Copy followed by manual paste when permissions or focus rules prevent automation. Never paste into the search field because target restoration failed.

Support arrow-key selection, Enter activation, Escape dismissal, and keyboard access to pinning and filters. Shortcut mappings must respect platform conventions and remain configurable.

### Appearance

Use one shared component design inspired by the consistency of Siyuan, Feishu, Discord, VS Code, and Notion. Follow each system's conventions for menus, window controls, fonts, keyboard/touch input, and accessibility.

Provide light/dark themes and a resized static custom background. Preserve contrast with suitable surfaces or overlays. The background must not reduce text readability or obscure selection. Avoid making continuous animation or expensive transparency effects necessary for the main workflow.

## 8. Selected technical architecture

| Component | Responsibility |
| --- | --- |
| Vue 3 + TypeScript + Vite | Shared UI, filters, block rendering, themes, responsive layouts, and frontend service interfaces. |
| Tauri 2 | Installed application shell, windows, events, typed command boundaries, and platform plugins. |
| Rust core | Capture pipeline, history operations, import/export, retention, synchronization, and file transfers. |
| SQLite | Local events, payloads, source metadata, mutable item state, indexes, and sync records. |
| Native adapters | Clipboard formats, source attribution, shortcut registration, focus/paste, and mobile-specific functions. |
| Browser adapter | Browser storage or companion access, permitted clipboard actions, and web-specific availability. |

Tauri provides maintained Vue/TypeScript templates. This supports the chosen frontend direction without requiring a separate desktop UI framework. [Tauri templates](https://tauri.app/start/create-project/)

```mermaid
flowchart TD
    UI[Vue and TypeScript UI] --> Client[Frontend service interfaces]
    Client --> Tauri[Tauri commands and events]
    Client --> Web[Browser adapter]
    Tauri --> Core[Rust history and sync core]
    Core --> DB[(Local SQLite)]
    Core --> Native[Platform clipboard and paste adapters]
    Core --> LAN[LAN discovery and transfer service]
    Web --> Browser[Browser storage or authorized companion]
```

Keep domain operations behind Rust commands in installed applications. Vue requests operations such as search, pin, export, or download; it should not duplicate retention and merge logic with ad hoc SQL.

Capture and background synchronization must work independently of whether the panel is visible. The UI receives committed events and fetches bounded result pages. Cancel outdated search requests and limit concurrent thumbnail decoding and transfers.

Share Rust domain logic between installed platforms where practical. Separate native integration code from the core. A Swift adapter may still be needed for iOS functions even though Rust handles common data and networking logic.

## 9. Storage, archives, and retention

### Proposed local store

Begin with SQLite metadata and deduplicated payload BLOBs for retained text/images. Keep derived thumbnails and downloaded remote files in separately budgeted caches. This keeps the first history archive straightforward; revisit large-payload storage only if measurements justify it.

Logical entities:

| Entity | Main fields and purpose |
| --- | --- |
| Event | Event ID, origin device/sequence, capture and observation times, provenance, source-app reference, and representation links. |
| Payload | Content hash, portable format identifier, encoding, size, and bytes. Shared by events with identical retained representations. |
| Item state | Pin, label, sharing policy, deletion state, and version information. |
| Source app/device | Stable identity where available, display metadata, and cached icon references. |
| Sync records | Per-peer progress, change records, and deletion records; not a shared database file. |
| Local settings/cache state | Retention, appearance, local availability, and cache budgets. Pairing secrets use appropriate credential storage. |

This is a logical model, not a final SQL schema. Schema and protocol versions must be explicit.

### Standalone archive

**Proposed format:** one versioned SQLite archive with a product extension such as `.scclip`. The extension and exact schema remain open.

The archive contains retained events, saved text/image payloads, file references, source metadata, pin/label state, and required merge information. Appearance settings/background can be an optional inclusion.

It does not automatically embed referenced files/folders or the remote download cache. Pairing credentials, the importing installation's device identity, and machine-specific runtime configuration are excluded.

Export must create a consistent snapshot or export selected records from a consistent read transaction. Write a temporary output and publish the final file only after successful completion. Do not copy a live database file while ignoring its WAL/journal state. [SQLite backup API](https://sqlite.org/backup.html)

Import validates schema versions, record sizes, payload integrity, and supported formats. Merge transactionally and report added, existing, conflicting, or rejected records. Re-import preserves IDs and must be idempotent. A failed import must leave the existing history usable.

Portable history and portable application deployment are separate requirements. Each OS needs its own application build. Desktop portable distributions must document their runtime prerequisites; Tauri's Windows deployment choices depend on WebView2 availability. [Windows deployment](https://tauri.app/distribute/windows-installer/)

### Retention

Provide configurable count, age, and byte limits for unpinned history. Pins bypass automatic event eviction, but their bytes remain visible in storage usage. Unlimited history is an explicit user choice.

When deleting events, release unreferenced payloads, associated index entries, and derived cache entries. Treat reusable database space and a smaller physical file as different outcomes; schedule compaction deliberately.

Budget downloaded files separately from clipboard history. Do not delete a cached file while it is serving a transfer or is referenced by the application's current clipboard publication. An explicit Save action creates a durable user copy outside the temporary cache.

Retention defaults, size limits, and cache lifetime are open. Ordinary deletion is not a claim of forensic erasure from archives, backups, or storage media.

## 10. LAN history synchronization

Each device owns a local database. Exchange logical events, item-state changes, and missing payloads through an authenticated protocol. Never synchronize the live SQLite file between running devices.

### Required modes

- **Sync Now:** the user requests reconciliation with selected approved devices.
- **Sync on Startup:** connect to approved reachable devices and reconcile history after launch.

Continuous synchronization is optional later work. Startup synchronization alone does not share copies made afterwards. History synchronization must not automatically replace another device's current OS clipboard; current-clipboard mirroring would be a separate opt-in feature.

### Shared content

| Content | Synchronize | Availability |
| --- | --- | --- |
| Text | Event metadata and text representations | Available offline after synchronization. |
| Image | Event metadata and saved image payloads | Show transfer/pending state until the local payload is complete; available offline afterwards. |
| File/folder | Event metadata and source references | File bytes transfer on demand. An uncached item requires a reachable source. |

### Reconciliation

1. Discover reachable devices and establish trust.
2. Exchange protocol capabilities and progress information.
3. Reconcile event IDs and versioned item-state changes.
4. Transfer missing text/image payloads within configured limits.
5. Commit received data and update the panel without creating new local capture events.

Stable event IDs prevent duplicate imports and sync loops. Payload hashes reduce repeated data transfer. Track sync progress with ordered change records or equivalent cursors, not only capture timestamps.

**Proposed conflict policy:** immutable event content plus versioned mutable fields. Use a monotonic logical revision and actor identity for deterministic resolution of concurrent pin/label changes. This policy requires tests before the protocol is fixed; it does not establish real-world ordering between independent edits.

Keep local retention eviction separate from synchronized deletion. Evicting old content on a small device must not erase it from every peer or cause endless re-download. Offer distinct local removal and shared deletion semantics when LAN sharing is enabled.

Shared deletion needs tombstones so offline devices do not restore deleted blocks on reconnect. Tombstone retirement and retired-peer behavior remain open; deletion records must not be discarded until that policy is defined.

Preserve sharing exclusions. Blocks marked local-only stay out of synchronization, even when the rest of the history is shared. The network must not be required for local search, capture, or reuse.

## 11. LocalSend-style file and folder transfer

Use LocalSend's direct LAN transfer pattern: discovery, metadata preparation, acceptance, streamed bytes, verification, progress, and cancellation. Its published protocol provides a concrete reference. Actual compatibility with ordinary LocalSend clients is optional and requires interoperability testing. [LocalSend protocol](https://github.com/localsend/protocol)

The normal LocalSend upload flow is sender-initiated. Selecting a remote history block is receiver-initiated, so SuperClipboard needs a control request identifying the shared item before its source starts the transfer. History synchronization is an additional protocol responsibility.

### Download and Copy flow

```mermaid
sequenceDiagram
    participant B as Computer B
    participant A as Computer A
    B->>A: Request selected shared file block
    A-->>B: Current file/folder metadata and availability
    B->>A: Accept transfer
    A-->>B: Stream content into temporary local storage
    B->>B: Verify and finalize cached files
    B->>B: Publish local file references to clipboard
    Note over B: User pastes into the destination file manager
```

Proposed states are Remote, Checking, Downloading, Ready Locally, Source Offline, Changed, Missing, Cancelled, and Failed. Use messages appropriate to the failure instead of treating every failure as an empty file.

For example, `D:\Projects\report.pdf` on Windows becomes a received local file on macOS. The original Windows path remains provenance; Finder receives a local file URL, not the Windows path or a network URL masquerading as a file.

Stream data through bounded buffers. Verify integrity before publishing the file to the clipboard. Clean incomplete transfers without disturbing completed files. Retry is a baseline requirement; partial-file resume is separate later work.

Represent folders with a manifest of relative entries and preserve empty directories. Define handling for invalid destination names, symbolic links, permissions, and case-sensitive name collisions. The initial proposal does not follow links outside the selected item or promise identical filesystem metadata across OSes.

Uncached content requires the source app/device to be available and authorized. Cached content can be reused offline. File metadata checks detect common source changes, but only a snapshot can guarantee an exact historical version.

Historical reuse and remote transfers default to **copy**, not move. Do not propagate stale cut semantics or delete the source after a remote paste.

Fully seamless network transfer triggered by ordinary Ctrl+V is deferred. The first workflow should explicitly finish Download and Copy before the user pastes.

## 12. Trust, privacy, and capture control

Pair devices through an explicit verification step, remember their identities, and allow automatic synchronization only within the approved sharing relationship. Device identity must be independent of its current IP address. Provide manual address entry when discovery is blocked.

Use encrypted authenticated connections for SuperClipboard peer traffic. The LocalSend reference includes an unencrypted browser-download alternative; that exception is not the proposed SuperClipboard peer transport. [LocalSend transfer modes](https://github.com/localsend/protocol#5-reverse-file-transfer-http-aka-download-api)

Serve only authorized shared items. A transfer request must not become an arbitrary remote filesystem read. Resolve paths and manifests within the selected item, handle source changes, and allow users to remove peers and disable sharing.

Pause and app exclusions control capture; local-only status controls sharing; preview masking only changes visibility. These are separate actions. App exclusions are best effort when source attribution is unavailable, so provide manual pause and honor supported sensitive-content markers.

Render copied text as text. Sanitize any supported rich preview and prevent clipboard HTML from executing scripts or loading remote resources automatically. Keep diagnostics free of clipboard payloads by default.

**Open:** encryption at rest and password-protected archives. Local storage and encrypted network traffic do not by themselves encrypt the database or export file. Exported archives may contain sensitive content; archive contents and encryption state must be clear to the user.

## 13. Reliability and performance

Reliability requirements include one active desktop capture instance per configured store, activation of the existing instance on a second launch, atomic state updates, recoverable import/export failures, and migration backups before incompatible schema changes.

The application must remain responsive while creating thumbnails, indexing large text, checking remote sources, or transferring files. Permission failures, busy clipboards, disk exhaustion, and unavailable peers should preserve already retained data and provide an actionable state.

Performance should be measured on release builds for each supported platform, including WebView/helper processes. A small installer is not evidence of low running memory.

| Measurement | Proposed evaluation |
| --- | --- |
| Warm panel opening | Initial working target: p95 at or below 200 ms on documented reference hardware. |
| Search | Initial working target: p95 first-page results at or below 200 ms for the baseline workload; test short queries separately. |
| Idle CPU and writes | Prefer event-driven capture; identify sustained polling, unnecessary writes, and background work. |
| Memory | Measure hidden panel, visible panel, thumbnail cache, and peak large-item capture/transfer memory. Set budgets after the prototype. |
| Disk | Measure distribution/runtime requirements, retained payloads, indexes, caches, and repeated cleanup cycles. |
| Transfer | Measure throughput, peak memory, cancellation cleanup, and CPU cost. Network transfer latency is not a fixed paste-latency guarantee. |

**Proposed baseline workload:** 10,000 text events and 100 image events, with documented payload sizes. Also test a larger history, long code blocks, large images, source-app filters, pins, repeated imports, and deletion/reinsertion cycles.

The numerical latency targets are proposals, not achieved results. Resource budgets and capture limits remain open until reference measurements exist.

## 14. Proposed delivery sequence

This sequence describes dependencies, not approved release dates. Windows, macOS, and Linux integration work proceeds together.

| Stage | Deliverable | Completion gate |
| --- | --- | --- |
| 0. Integration prototype | Shared Vue panel; capture, invocation, and reuse on all desktop targets; basic iOS/web capability checks | Identify supported Linux environments, native work, deployment prerequisites, and initial performance baseline. |
| 1. Local desktop product | Blocks, supported text/images/files, pins, search, app/type filters, themes/background, capture controls, retention, archive import/export | Local acceptance cases pass on the published desktop support matrix. |
| 2. LAN product | Pairing, manual/startup history sync, eager text/image sharing, remote references, LocalSend-style download/copy | Reconnect, duplicate suppression, source changes, cancellation, and deletion semantics are validated. |
| 3. Companion editions and refinements | Complete the agreed iOS/iPadOS/web scope; optional live sync and advanced features | Publish platform-specific capabilities and validate user-initiated capture, sharing, and storage behavior. |

The first public release's mobile/web scope remains an explicit product decision. If these editions must ship at launch, move their required functionality into Stage 1; do not imply that desktop background capture can be reproduced on iOS.

## 15. Acceptance scenarios

| Scenario | Expected result |
| --- | --- |
| Copy text, image, and an ordered file list | Each supported event becomes a usable block; formats are retained according to the capability matrix. |
| Restart with current clipboard data | Saved history loads; current content is reconciled without claiming an unknown original copy time. Opening the panel again adds no observation. |
| Copy equal text from two apps | Separate events retain separate provenance while storage may deduplicate the payload. |
| Search outside a long preview | The matching block is found; short Chinese and punctuation queries follow the documented matching contract. |
| Combine text, app, type, and Pinned filters | Results satisfy every active constraint; filters can be cleared visibly. |
| Pin, restart, clean up, export, import | Pin state survives; automatic eviction and Clear Unpinned preserve the block. |
| Import the same archive twice | No duplicate event is created. Unsupported/corrupt archives leave existing history usable. |
| Invoke and paste from another application | The panel opens through an available shortcut; automatic paste reaches the original target or presents the manual-copy fallback. |
| Pause or exclude a recognized source | Subsequent eligible captures are skipped; historical content is not silently deleted. |
| Sync among Windows, macOS, and Linux | IDs remain stable; text/images arrive without changing the current OS clipboard or creating capture loops. |
| Make copies after startup sync | They appear elsewhere only after another sync trigger or optional live synchronization. |
| Download a remote file/folder | Progress is visible, bytes are validated, and the clipboard references completed local received content. |
| Source goes offline or changes | The block shows the correct state. An existing cached copy remains distinguishable and reusable. |
| Cancel a transfer or run out of disk | Incomplete output is cleaned safely; no incomplete file is published for paste. |
| Delete while a peer is offline | The tested tombstone policy prevents unintended restoration on reconnect. Local retention does not erase other peers' history. |
| Use a light/dark/image background | Text, focus, selection, and pin state remain readable with keyboard and accessibility tools. |

## 16. Decisions still open

The selected stack and core feature direction are established. The following details still need a decision or prototype result:

1. Public product name and distribution/licensing model.
2. Minimum OS versions, CPU architectures, and Linux environment support.
3. First-release scope for iOS/iPadOS and web.
4. Default activation action, shortcut, retention policy, and capture/cache size limits.
5. Archive extension/schema and encryption requirements.
6. Pin/label import conflict policy, shared deletion UX, tombstone retirement, and peer retirement.
7. Whether exact historical file snapshots or partial-transfer resume are needed.
8. Whether LocalSend interoperability is required or only its transfer pattern.
9. Whether the web edition remains standalone, connects to a desktop companion, or supports both.
10. Final measured latency, memory, disk, and deployment budgets.

## 17. Research context

Earlier research inspected official descriptions, documentation, repositories, and selected public reports. Competitors were not installed or benchmarked. Advertised features are not independently validated capabilities, and unverified behavior is not evidence of absence.

| Reference | Useful comparison |
| --- | --- |
| [Ditto](https://github.com/sabrogden/Ditto) | Desktop capture, reuse, database history, and computer-to-computer sharing. |
| [CopyQ](https://github.com/hluk/CopyQ) | Cross-platform clipboard formats, search, organization, and platform integration issues. |
| [Maccy](https://maccy.app/) / [Paste](https://pasteapp.io/) | Compact retrieval, recognizable previews, pins, and app-oriented organization. |
| [LocalSend](https://github.com/localsend/localsend) | Cross-platform direct LAN file transfer and a public transfer protocol. |
| [Store SuperClipboard](https://apps.microsoft.com/detail/9nw4x6f4c4cl?hl=en-US&gl=HK) | Overlap in search, pins, previews, source display, and the existing name. |
| [Power Clipboard Manager](https://apps.microsoft.com/detail/9ndtgkn95qnk?hl=en-US&gl=HK) | File/folder workflows, retention controls, and configurable presentation. |
| [Clipboard - Copy & Paste](https://apps.microsoft.com/detail/9n3lg67x1nng?hl=en-US&gl=HK) | Card presentation, search, keyboard interaction, and rich previews. |

The earlier reports contain the detailed feature checks and feedback limits. Their dated competitor evidence remains separate from this proposed design:

- [Initial feasibility and competitor research](SuperClipboard-research-2026-10-01.md)
- [Pinning, search, and source-app additions](SuperClipboard-feature-additions-2026-10-01.md)
- [Exact Microsoft Store competitors](SuperClipboard-store-competitors-2026-10-01.md)

