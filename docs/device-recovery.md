# Recover this device

Available in SuperClipboard 0.1.12 under **Devices & sync → This computer → Recover this device**. Use it after starting with a fresh data folder or importing history on the original computer.

A fresh data folder creates a new device ID and key. A history archive preserves clip origins but excludes installation credentials. Old file clips consequently need either the original identity or an explicitly approved replacement source. Computer names and IP addresses do not prove ownership.

## Original data folder available

1. Close the original installation. Keep it closed after recovery; two running installations must not share one identity.
2. Choose **Choose original database** and select the original `data/history.sqlite3`. A `.scclip` archive does not contain the required identity.
3. Check the original device ID, public key and number of current clips with that origin. Confirm that the original installation is closed.
4. Choose **Prepare identity recovery**, then **Restart to recover identity**. **Cancel identity recovery** cancels preparation before restart.

The original database is read only. Recovery restores its ID/key and carries forward its logical clock at the next startup. Current history, payloads, pins, local-only flags, preferences, peers and cache stay in the current data folder. Original history is not imported by this action: import its archive separately or sync retained history from paired computers if those clips are missing here.

Peers that still approve the original ID/key recognize it. A local removal or prior replacement retirement still requires explicit approved pairing. If the network address changed, sync from the recovered computer to update its authenticated address, or update the saved address on the other computer.

File clips created in the fresh folder retain their newer origin IDs and remain locally usable. The recovered computer offers itself as their replacement source; other computers approve those offers separately. Remove obsolete device entries after checking recovery.

An invalid pending recovery is cancelled at startup, leaving current history and identity available. The recovery panel displays the error.

## Original identity unavailable

1. Import the old history if its file clips are missing. Pair this installation with the computers that need its files.
2. Select **Old device ID**, then choose **Review local files**. The preview checks original root paths, types, recorded sizes/modification times and supported names/links.
3. Select specific available clips. Every root path is shown; missing or changed clips cannot be selected. Pages contain at most 50 clips. Changing page clears the selection on that page.
4. Confirm ownership and choose **Recover reviewed files**. Repeat for other pages if needed. Previously recovered clips stay available.
5. Enable sharing. On each other computer, open **Devices & sync**, check the replacement name, ID and pinned key, then choose **Approve replacement from …**. A trusted group introduction does not approve a replacement automatically.

Reviewed clips can use their original local paths for Copy, and Download saves a separate copy. A receiving computer's uncached Copy/Download connects directly to the approved replacement. Approval retires and blocks the old direct identity on that computer. It is local: each other computer approves separately.

The replacement keeps its current ID/key. A local mapping connects the historical origin to that pinned replacement; stored clip IDs, origins, paths and source-app metadata are not rewritten. Files must still pass normal source, privacy and streaming checks. Folder references represent current folder contents, not historical snapshots.

## Permission and removal rules

- Local recovery grants bind selected clip IDs to their exact original file references. Unselected clips, later imports/syncs, and reused IDs with different paths get no permission. Changed previews require a new review.
- Local-only clips remain usable locally but are excluded from recovery offers and remote file service.
- Recovery offers contain an old origin, review version and eligible clip count. They travel only from the directly authenticated source and contain no private keys, paths or file bytes.
- Approval binds the displayed source ID, pinned key and review version. Unknown sources, changed requests and attempts to replace this computer's own identity are rejected. Group gossip cannot replace pins or approve a recovery.
- **Stop recovery** removes local file grants. Other computers withdraw its replacement route on their next successful exchange. **Remove replacement** revokes the route here; removing the replacement computer also clears its routes. Permissions are checked between encrypted frames, and failed/cancelled transfers do not publish partial files.
- Completed cached copies remain usable offline. Revocation cannot recall bytes already received.
- Recovery grants, routes, credentials and pending changes stay in local settings and are excluded from `.scclip` exports. Working databases and caches remain unencrypted at rest.

Both computers need **0.1.12 or later** for replacement offers and routes. Original-identity restoration keeps normal protocol-1 compatibility. Existing history/file framing, archive schema and cache limits remain unchanged.

## Validation

October 14: 75 Rust tests (61 library, 7 store, 7 sync), 21 TypeScript tests and 58 browser cases passed. Encrypted loopback fixtures verify explicit independent approvals, original-key reconnection with a changed port, uncached Copy/Download across restart, preserved newer-origin clips, local private-file Download, source withdrawal and revocation during transfer. Store cases cover selective/paginated grants, stale reviews, later imports, reused IDs with changed paths, private offers, corrupt credentials, cancelled/staged restoration and preserving both histories.

Browser cases use mocked desktop IPC for database selection, close-instance confirmation, restart/cancellation, file selection, pagination, approvals, errors and narrow layouts. Windows GNU release compilation passed. Actual physical LAN/Tailscale recovery, native app restart and OS clipboard/file paste were not exercised; the user's app, history and clipboard were preserved.
