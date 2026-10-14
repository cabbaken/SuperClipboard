# LAN connection and history sync

Implemented on October 11, 2026 for SuperClipboard 0.1.5. Version 0.1.6 adds [on-demand file/folder Download and Copy](LAN-file-transfer.md) over the same paired transport; 0.1.7 adds Tailscale IPv4 address support. Version 0.1.8 puts device settings and pairing instructions on a dedicated page inside the main panel. Version 0.1.9 adds automatic history sync after committed changes. Version 0.1.10 filters immediate matching clipboard-forwarder echoes after history Copy. This document describes history synchronization; file bytes remain separate from the history exchange.

Version 0.1.11 makes pairing join a shared sync group. Approved computers introduce the other members they know, including their pinned device keys and connection addresses. With A paired to B and B paired to C, A and C become paired automatically and appear in each other's **Paired computers** list. Their direct sync and file transfer work when the saved addresses are reachable; history can still relay through B when a direct connection is unavailable. Update all computers to 0.1.11 or later for group introductions.

## Connect two computers

1. Run a protocol-1 build of SuperClipboard on both computers. Open **Devices & sync** from the toolbar in each main panel.
2. Under **This computer**, choose a device name, enable LAN sharing, and choose **Save LAN settings** on both computers. **Network settings** contains the port and startup-sync option. The default TCP port is `45877`; UDP discovery uses `45878`. Allow the app through the firewall on the private network.
3. On Computer A, select **Create a code** under **Add a computer**, check **This computer's address**, and choose **Create pairing code**. Use its reachable LAN or Tailscale IPv4 address and port; automatic address suggestions can select a different interface. The code expires after five minutes.
4. On Computer B, select **Use a code**, paste A's code, and choose **Connect with code**. **Use another address** exposes an optional override for another interface or route.
5. Keep A's page open and approve B's request after checking its name and device key. On B, choose **Finish pairing**. Both sides now retain the other's device ID and public key.
6. Copy an item on either computer; it appears automatically in the other computer's history. Both computers need **0.1.9 or later** for automatic sending in both directions. Under **Paired computers**, **Sync now** checks for missed history. **Sync existing history on startup** controls initial catch-up at launch; new copies sync automatically even when it is unchecked.

**Connection help & nearby discovery** contains firewall/Tailscale guidance and **Find nearby computers**. Discovery results do not authorize a device; pairing still requires a code and approval. If discovery is blocked or its UDP port is occupied, pairing by code/address still works. Open a paired computer's **Connection details** to update its address when its IP changes; the stored public key remains the trust boundary. Removing a computer revokes future requests and is checked between encrypted payload chunks. It does not erase clips already received by that computer.

**Back to clips** or Escape returns to the history with its filters and selection preserved; Ctrl+K returns to search. Returning to Devices & sync retains unfinished form values while the window stays open. The settings page scrolls within the main panel at small sizes.

### Automatically paired groups

Creating/using a pairing code and approving a computer joins its known group. The paired computer may introduce members without a separate code for every pair; introduced members have the same sync and file-transfer approval as computers paired directly by code. The list labels them **Added through B** when B introduced them. Device names and addresses remain hints; connections must match each member's saved device ID and public key.

Removing a computer revokes its direct approval on this installation and saves a local block against later automatic introductions. Other computers retain their own approvals and can still relay shared history in either direction. Explicit approved pairing on this installation clears the block. Removal does not erase saved history or set a group-wide content exclusion.

Introductions are accepted only over an authenticated connection with an already approved computer. Gossip cannot replace an existing pinned key or overwrite an existing connection address, including a manually corrected address. Unknown/discovered computers and clipboard origin IDs alone do not grant approval. Older protocol-1 builds can still synchronize history and files, but do not propagate group introductions.

Membership has a separate change generation from clipboard history. Startup with **Sync existing history on startup** unchecked still discovers group members; metadata-only exchanges send no clip payloads. A newly introduced peer receives normal catch-up, as with a new code-based pairing. Only meaningful membership/name/address changes schedule further group exchanges; successful timestamps and repeated equal lists do not create a continuous gossip loop.

The browser edition explains that native LAN sharing is unavailable. LAN settings and device trust are separate from appearance/capture preferences. A failed listener or LAN initialization leaves the local library usable.

### Device recovery

Version 0.1.12 adds [Recover this device](device-recovery.md). Original credentials can be restored at restart without replacing current history. Without those credentials, selected local file clips require an independently approved replacement route on each peer. Optional `recoveries` inventory metadata comes only from the directly authenticated source; member gossip does not propagate or approve replacements. Claims/routes and private keys stay out of history archives. Old clip origins remain immutable, and retired identities remain locally blocked.

### Automatic delivery

With LAN sharing enabled, committed accepted copies, pin/local-only updates, shared deletions and newly imported archive records wake a background coordinator. It keeps one pending history generation per approved peer. Changes made during an exchange remain pending for the next exchange; rapid copies coalesce without dropping their distinct events. Received changes also wake the coordinator, allowing A → B → C delivery when only adjacent computers are paired. Equal revisions do not schedule further changes, so completed exchanges settle without a continuous loop.

At most four outgoing background jobs run at once, including jobs finishing after a listener restart. TCP connection and Noise handshake happen before acquiring the shared sync/file-transfer operation guard, so an unreachable or stalled peer cannot hold that guard. The encrypted reconciliation itself still uses the guard. A busy operation retries after 200 ms plus device jitter. Other failures back off from 500 ms to a 30-second cap, plus 0–199 ms jitter. The coordinator waits for committed changes, peer/configuration changes or pending retry deadlines; it does not poll idle peers. There is no measured delivery-latency guarantee.

Adding a peer, enabling sharing or restarting its listener schedules catch-up. At app launch, the checked default **Sync existing history on startup** sends retained history; unchecking it skips only that initial exchange. Later copies still trigger automatic sync. Disabled sharing and removed approvals stop delivery, and changed peer addresses wake pending work immediately. Retry state is in memory; retained history survives restart, but with startup catch-up unchecked it needs a later shared change, a new pairing or **Sync now** to initiate an exchange.

Protocol version 1 and the archive schema remain unchanged. Version 0.1.11 adds optional group metadata to existing JSON frames; older builds ignore it. Older protocol-1 builds can receive an automatic exchange, but their own later copies require manual/startup sync. Update both computers to 0.1.9 or later for automatic sending in both directions. Files/folders send references and metadata automatically; their bytes remain on demand. The receiving OS clipboard remains unchanged.

### Tailscale and virtual LANs

Version 0.1.7 accepts the shared IPv4 range `100.64.0.0/10` used by Tailscale, in addition to private LAN, link-local and loopback addresses. Older builds reject these addresses both when creating/using pairing codes and when accepting incoming connections, so update both computers.

On Computer A, enter its own Tailscale IPv4 address and TCP port in **This computer's address**, for example `100.101.102.103:45877`, then create the code. On Computer B, use that code; **Address override** can replace its endpoint with Computer A's Tailscale address. For an existing pair, update each saved **Device address** to the other computer's Tailscale address. Use manual address entry for VPN peers rather than depending on nearby discovery. Device approval, pinned keys, and encrypted history/file transfer work through the same protocol.

The current listener supports IPv4. Enter numeric addresses, not MagicDNS hostnames. Tailscale access rules and the host firewall must permit the configured TCP port. Allowing this range does not establish VPN membership: the existing invitation and device-key checks still authorize every peer. See [Tailscale's address documentation](https://tailscale.com/docs/concepts/tailscale-ip-addresses) for the address range.

## Content and deletion

| Content or action | Behavior |
| --- | --- |
| Text, HTML, RTF, PNG | Event metadata and supported bytes are synchronized; received content is available offline. |
| Files and folders | Ordered references and recorded metadata are synchronized. File bytes move only on demand. |
| Remote file Copy | In 0.1.6, transfers to a local verified cache before publishing local file references. Copy paths still copies original paths as text. |
| Remote file Download | In 0.1.6, saves a separate copy under a chosen folder without changing the clipboard. |
| Current OS clipboard | Unchanged by synchronization. Received records are not recaptured as new local events. |
| Pin / unpin | Reconciled by logical revision and actor ID. |
| Local-only clip | Excluded, including its identifier if it has never been advertised. |
| Make a previously shared clip local-only | Sends a content-free withdrawal on the next sync. Other peers remove their shared copy; this device retains its private copy. This is not secure erasure of backups or content already copied elsewhere. |
| Make the clip eligible again | Creates a newer live revision so peers can receive it again. |
| Delete clip / Clear unpinned / retention | Local removal. Other peers keep their copies; equal revisions do not restore removed content. A later pin revision can restore/protect a clip. |
| Delete on paired devices | Removes the local event and retains a permanent deletion record. Offline peers receive it on reconnect. Private copies are protected from incoming changes. |
| Manual archive export | Still includes local-only content. Excludes LAN settings, keys, peers, revisions and deletion records. Archive schema remains 1. |

Remote blocks show the originating paired device and its last-known address. Unpaired archive origins show **Another device**. Original file paths remain provenance; Copy publishes completed local cache paths. See [file-transfer behavior and limits](LAN-file-transfer.md) for source checks, progress/cancellation, manifests and offline cache reuse.

### History Copy and clipboard forwarding

Copying a received block publishes it to this computer's clipboard without creating another history event or changing the original source metadata. Publication markers identify this computer, the selected block and the actual published representations, including plain-text, original-path and cached-file variants. Automatic capture checks a retained marker against content; a stale or foreign marker cannot hide different content. Explicit **Read clipboard** bypasses this filter.

A remote-control app can rewrite the clipboard, strip custom markers and become its owner. In 0.1.10, a two-second filter after a successful history Copy recognizes GameViewer, RustDesk and TeamViewer clipboard-owner names. Every representation in a markerless rewrite must match the recent Copy; dropped HTML/RTF is allowed. Images compare dimensions and RGBA pixels rather than PNG encoding. File references compare ordered local paths. The deadline is not extended by repeated echoes; a captured unrelated item clears the filter.

This is a bounded echo filter, not history-wide content deduplication. A fresh identical copy owned by the same forwarder inside the two-second window is indistinguishable from an echo and can also be skipped. Markerless rewrites with unknown owners, expired echoes and changed content remain separate captures. Owner recognition currently depends on Windows source attribution; macOS/Linux report Unknown. Initial copies made while GameViewer shares both OS clipboards can still create two independent events. Disable its clipboard sharing or exclude its source app if those captures are unwanted.

## Transport and trust

The custom protocol uses [`snow` 0.9.6](https://docs.rs/snow/0.9.6/snow/) with `Noise_XX_25519_ChaChaPoly_BLAKE2s`, and the prologue `SuperClipboard LAN protocol 1`. The [Noise specification](https://noiseprotocol.org/noise.html) describes the authenticated key exchange and encrypted transport. Each store persists its own static key pair; IP addresses and discovery names are not identities.

A pairing code contains the source device ID, public key, endpoint and a random 256-bit invitation secret. The invitation expires after five minutes and is invalidated by approval or rejection. The receiver pins the source key before sending the secret through the encrypted channel; the source approves the receiver's handshake key. Share codes only with the intended computer. Paired connections require the saved device ID/key match. A changed key requires verification and re-pairing.

The TCP listener binds IPv4 interfaces only and accepts private, link-local, loopback and shared VPN (`100.64.0.0/10`) addresses. Public IPv4 addresses outside those ranges remain rejected. Four connection handlers can run at once. Socket reads/writes time out after 15 seconds; initial connects time out after five seconds. TCP frames use a two-byte ciphertext length. Larger objects use an encrypted eight-byte logical length and encrypted chunks of at most 60,000 plaintext bytes. Device removal, disabled sharing and local-only changes are rechecked between frames.

Local working storage and `.scclip` archives remain unencrypted. Protocol traffic is encrypted. This protocol is not compatible with ordinary LocalSend clients and has not received an independent security audit.

## Reconciliation

Each copy keeps its immutable event ID, origin and representations. SHA-256 payload IDs include the MIME type and original bytes. A peer exchanges event revisions and available payload hashes; only changed/missing records and missing payload bytes are sent. Equal content from two copy events remains two events, but does not require duplicate payload storage or retransmission in a successful exchange.

Mutable state uses a persisted logical counter and actor ID. The local clock advances beyond observed revisions. Concurrent pin changes choose the larger `(counter, actor)` pair; this is deterministic, not a claim about physical time. A shared deletion wins permanently for that event ID. Withdrawals carry no content. Local removal retains knowledge of an already shared revision without advertising absent bytes, preventing repeated downloads after retention.

Received payload lengths, MIME types, hashes, UTF-8, PNG bounds, event metadata and content-kind requirements are validated before each event transaction. Content cannot replace an existing event's immutable metadata under the same ID. An interrupted exchange may leave completed events committed; retry reconciles the remaining events without duplicates. The source/receiver rechecks approval before sending or committing content.

Local sync records, immutable-content checks, device keys, peers and local reintroduction blocks use namespaced rows in the existing SQLite `settings` table. Never-shared metadata is collected when its event is removed. Shared revision/deletion records remain indefinitely; tombstone retirement and a metadata reset workflow are not implemented. Archives discard these rows and retain the existing portable schema.

Limits are 100,000 advertised event revisions, 400,000 payload hashes, 32 MiB per JSON object, four representations per event and 32 MiB per representation. Limits can reject a large inventory before the record-count bound. Bytes are chunked on the wire, but each clip's accepted representations are loaded into memory for validation; this is not a constant-memory large-file transfer implementation. No release performance budget is established.

Group inventories contain at most 1,024 computers including this computer. Member IDs, names and address strings are at most 128 bytes; device keys are 32 bytes encoded as 64 hexadecimal characters. Duplicate IDs, invalid endpoints and key conflicts fail validation before introductions are committed. Local blocks and the introducing computer's current approval are checked again under the membership lock before saving; removals are also checked between encrypted chunks.

## Validation and remaining work

Rust tests exercise real encrypted TCP pairing and bidirectional sync between isolated stores, restart/startup sync, persisted keys, changed-key rejection, revocation, expired/wrong invitations, port conflicts, large multi-frame text, images and file references. Store tests cover repeated sync, concurrent pin convergence, local-only withdrawal/re-sharing, offline deletion after restart and archive import, retention, immutable content, corruption and payload reuse. Browser regressions cover opt-in settings, pairing approval, address changes, sync/removal, offline errors and local-library availability after a LAN error. Browser IPC mocks are UI evidence, not a second physical computer.

The 0.1.7 address regression reproduced the old Tailscale rejection and now checks both edges of `100.64.0.0/10`, invitation encoding, retained local ranges, neighboring public-range rejection and zero ports. The UI suite exercises Tailscale invitation, override and saved-peer address entry. All 42 Rust, 21 TypeScript and 44 browser cases passed on Windows; the encrypted network fixtures use loopback and do not establish actual tailnet routing.

The 0.1.8 UI cleanup passed all 49 browser cases, 21 TypeScript and 42 Rust tests on October 12. Device regressions cover the main-panel page, grouped port/startup settings, invitation-port updates, keyboard pairing tabs, live approval requests, preserved forms/history filters, disabled sync while sharing is off and narrow-page scrolling. Light/default and dark/minimum layouts were inspected; device IPC remains mocked in the browser fixtures.

The 0.1.9 automatic sync passed all 47 Rust, 21 TypeScript and 49 browser cases on October 12. New real encrypted TCP fixtures exercise three production-configured LAN instances: burst copies, mixed PNG/file references without transferring file bytes, relaying, pin/private/shared-deletion propagation and idle quiescence. Additional fixtures cover offline retries, a stalled handshake without blocking reachable peers, address correction without stale-error overwrite, disabled/re-enabled sharing, imports, never-shared private clips and peer removal. Scheduler tests cover pending changes, bounded concurrency, backoff and stale completions. The Windows release build and program-only package checks passed; these tests leave the user's history and clipboard intact.

The 0.1.10 history-Copy echo fix passed 53 Rust, 21 TypeScript and 49 browser cases on October 12, followed by the Windows release build and package checks. New pure helpers test local publication identity, original synced-event retention, markerless GameViewer text/image echoes, pixel-equivalent PNG encodings, the two-second boundary, normal identical copies, changed content, stale/foreign markers and explicit Read clipboard. These fixtures do not access the OS clipboard or establish actual GameViewer interoperability. LAN protocol and archive schema remain unchanged.

Physical LAN/firewall/VPN testing and macOS/Linux runtime validation remain necessary. Discovery broadcast behavior is network-dependent. File-content transfer is implemented in 0.1.6. Transfer resume, tombstone retirement, companion-browser connections, encryption at rest and LocalSend interoperability remain unimplemented.

The 0.1.11 group implementation passed all 65 Rust, 21 TypeScript and 52 browser cases on October 14. Real encrypted fixtures discover a complete three/four-device group with no clips, then test direct A–C history/file transfer with B offline, startup/name-only exchanges without retained payloads, removal across restart/stale advertisements, explicit re-pairing, preserved endpoints, key conflicts and legacy JSON in both directions. Scheduler tests distinguish history/group acknowledgments and discard stale completions after same-key reapproval. Browser IPC mocks verify member labels, C-specific actions, live clip provenance and default/minimum layout. Windows build/package checks passed; actual physical group routing and native clipboard/file paste were not exercised.
