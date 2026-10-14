# On-demand files: Download and Copy

Implemented for SuperClipboard 0.1.6. Both actions use the same receiver-initiated encrypted transfer service. History sync continues to exchange references; file bytes move only when requested.

## Use the two actions

Pair the originating computer through **Devices & sync**, enable sharing on both computers, and sync history. Both computers need a build with file transfer, starting with 0.1.6. A 0.1.5 computer can still synchronize history but cannot serve files.

- **Download** appears for remote file/folder clips in the main panel's detail actions and context menu. Choose a destination folder. The app saves the selected roots inside a new `SuperClipboard-<time>-<uuid>` subfolder, then reports its location. Existing files are preserved. Download does not change the clipboard.
- **Copy files**, Enter, and the Copy context-menu action in either panel fetch uncached remote files into `data/file-cache` before publishing completed local file references. Paste normally into the destination file manager. A successful Copy closes the side panel; the main panel stays open.
- **Copy paths** copies the original paths as text. **Copy plain text** copies the retained text representation. These actions do not request file bytes.

The main panel shows whether a local cache receipt exists. This is an availability hint; Copy and cached Download verify the files before use. A verified cache can be reused with the source offline, sharing disabled, or LAN initialization unavailable. Download creates a separate durable copy from cached content when possible. If the cache is damaged, Download requests a fresh copy from the source; it does not overwrite a clipboard-published cache directory.

Copy verifies the resulting file-list clipboard format after writing; a library's success return alone is insufficient. A publication failure keeps the completed cache available for retry. Windows cache/download references use ordinary shell paths rather than verbatim filesystem prefixes. Mixed Windows file/image blocks publish retained image pixels through the registered PNG format within the same batch, avoiding the clipboard library's image setter clearing other formats. Compatibility with applications that require DIB images still needs native acceptance testing.

The original device, paths, event ID, and text/image representations stay in history. Received cache paths are local runtime state. They are neither synchronized nor embedded in `.scclip` archives. The originating paired device or an explicitly approved replacement (0.1.12) serves the referenced files; another computer that relayed the history is not automatically a file source. Starting with 0.1.11, group members introduce the originating computer automatically: A can request C's files directly after joining through B, provided C's saved address is reachable. File bytes are not relayed through B.

## Completion, failure and retry

Version 0.1.12 adds [device recovery](device-recovery.md) for old-origin clips after a fresh installation/history import. Restore original credentials, or select verified local file clips and approve a replacement source separately on each receiver. Recovery preserves clip origins and references. Selected recovered files support local Copy/Download; uncached remote transfers require the explicit replacement route and its pinned key. Completed caches remain available offline after removal.

Progress shows source checking, transferring, cached-file verification, saving, or clipboard publication. Cancel or Escape stops a cancellable job. Once verified content starts final publication, cancellation is disabled. Cancelling during connection setup may wait for the five-second connect timeout; an established socket and its handshake can be interrupted immediately.

Every operation writes to a private staging directory. Each file must have its announced length and SHA-256 checksum; the source must complete the entire manifest before output is finalized. Incomplete files never reach the clipboard. Cancellation, failed integrity, changed/missing sources, and write errors clean the owned staging directory. If the filesystem itself prevents cleanup, an owned partial directory may remain; the next operation in that cache or download location retries cleanup. Crash recovery recognizes generated partial-directory names plus the installation's owner marker, preserving unrelated directories.

An uncached source must be online, paired, enabled, and retain a shared local-origin clip. Errors explain missing or changed sources, absent approval, unsupported source builds, or interrupted connections. Free disk space or fix the source/connection and retry. Transfers restart from the beginning; partial resume is not implemented.

A history reference is not a copy-time snapshot. Recorded size, type and modification time detect common changes to selected roots. Folder contents are enumerated at request time. File metadata is checked before and after streaming, and the folder manifest is enumerated again before completion. This detects common concurrent changes but cannot guarantee an exact historical version or detect every change that preserves size and timestamps. To reuse a changed source, copy it again on its computer and sync the new clip. A verified earlier cache remains reusable offline.

## Folder and filesystem rules

Selected roots keep their order. Empty folders and zero-byte files are preserved. Duplicate selected root names receive a deterministic suffix, such as `report.txt (2)`. Within a folder, case-insensitive name collisions fail explicitly. Actual destination creation also rejects filesystem collisions.

Manifest entries contain a root index and relative path components. Absolute paths, traversal, invalid names, missing parents, directory/file type mismatches, excessive nesting, and inconsistent totals are rejected before receiving bytes. Names must be Unicode and portable across the supported desktop filesystems: no control characters, separators, Windows reserved names, trailing dots/spaces, or components longer than 240 UTF-8 bytes.

Symbolic links, Windows reparse points/junctions, and special files are rejected, including linked source ancestors. Regular `.lnk` files transfer as files; their targets are not followed. Permissions, extended attributes, filesystem timestamps, hard-link relationships, and cut/move semantics are not replicated. Received files use the receiving computer's normal creation permissions. Remote reuse always copies; it never deletes the source.

## Transfer protocol and limits

The protocol-1 Noise connection described in [LAN sync](LAN-sync-protocol.md) adds the `files` operation. The receiver requests only a retained clip ID, never a remote path. The source resolves its own ordered file references and requires local origin or an exact reviewed-file grant, plus current sharing permission. Device-key approval, source ownership and sharing are checked while enumerating and between encrypted frames.

1. The source sends a version-1 manifest with the clip identity, original roots, relative entries, types, lengths, and modification metadata.
2. The receiver validates the manifest and reserves cache space when needed, then accepts or declines.
3. Encrypted stream frames have a one-byte tag: `0` file bytes, `1` a file's lowercase hexadecimal SHA-256, `2` whole-transfer completion, or `3` a source error. A data frame carries at most 59,999 file bytes.
4. The receiver verifies each file while streaming it to disk. The source rechecks metadata and the manifest before its completion frame. The receiver then finalizes output and, for Copy, publishes local references through the existing clipboard worker.

Buffers are bounded independently of file size; manifests and cache receipts remain in memory. Limits are 256 selected roots, 100,000 entries, 128 relative directory levels, 2,048 bytes of relative destination path, 32 MiB per JSON object/receipt, and 16 GiB of total file bytes per transfer. One outgoing transfer runs at a time. History sync and network transfer share a LAN operation guard; a busy source reports that another operation is running.

Copy's separate cache budget is 2 GiB of file bytes and 100,000 total file/folder entries. Metadata and filesystem allocation add overhead. Least recently used completed entries are evicted when space is needed. A clipboard publication protects its cache directory across restart. Failed or timed-out clipboard writes conservatively protect both the prior and attempted publication because a native API may have written some formats before reporting failure. A later successful clipboard copy releases old protection. If protected entries fill the budget, Copy reports the limit; Download can save outside the cache without that cache budget.

Local history deletion or retention does not immediately erase clipboard-protected files. Other completed cache entries are reclaimed under cache pressure. Cached bytes, like the local database and archives, are unencrypted at rest. No measured throughput, total-memory budget, or independent security audit is claimed.

Cleanup uses Rust's [`remove_dir_all`](https://doc.rust-lang.org/std/fs/fn.remove_dir_all.html), which removes links rather than following their targets. The app additionally checks generated names, ownership markers and immediate-parent confinement before removing transfer directories. Finalization uses a [`rename`](https://doc.rust-lang.org/std/fs/fn.rename.html) within the same destination filesystem, preserving the old output until staging is complete.

## Validation

Rust tests use actual encrypted TCP between isolated stores. They cover ordered Unicode files, duplicate root names, empty directories, zero-byte and multi-frame files, repeat downloads, offline/restart reuse, cache eviction/protection, source changes and exclusions, invalid manifests, junction rejection, damaged caches, incorrect wire checksums, source error frames, cancellation of Copy and Download including requests arriving before native job startup, retry, and owned crash-partial cleanup. Publication is observed through an injected completion callback; these tests do not write the user's OS clipboard.

The final Windows core run passed 41 Rust tests, including a pure mixed file/image clipboard-batch regression; 21 TypeScript tests and all 44 browser cases passed. Browser tests cover the destination picker, silent picker cancellation, Download without Copy, progress/cancellation/retry, plain/path-copy bypass, changed-source errors, cache availability after a publication failure, and the side panel waiting for publication. Native IPC is mocked in those tests. Light main-panel and dark side-panel transfer layouts were inspected.

Physical two-computer LAN/firewall/VPN tests, large transfers/disk exhaustion under real operating-system conditions, and native clipboard paste acceptance on Windows/macOS/Linux remain to be validated. The Windows release compiles, but the new packaged native fixture was not launched while the user's older app was running. Version 0.1.9 adds automatic history sync; it still transfers only file references until Copy or Download requests their bytes. Exact historical file snapshots, partial-transfer resume, LocalSend interoperability, and mobile/browser file transfer remain outside this implementation.
