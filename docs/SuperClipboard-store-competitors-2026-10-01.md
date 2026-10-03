# SuperClipboard: additional Microsoft Store competitors

Research date: 2026-10-01. Locale checked: English, Hong Kong.

This supplements the two earlier research notes. It compares the exact product IDs supplied by the user, rather than other products with similar names.

## Evidence and limits

I read the official Store descriptions, feature lists, update notes, package information, review sections, and selected screenshots through a browser. I also read a public Power Clipboard Manager developer discussion. I did not install or benchmark the applications.

“Advertised” means the publisher states that a feature exists. Screenshots show examples of interfaces, rather than proving their behavior. “Unverified” means the available material did not establish the feature; it does not mean the feature is absent.

The three linked privacy-policy files were inaccessible through the available network tools. Offline operation below is a publisher claim, rather than an independent privacy audit. Package size is the Store's approximate size; it is not measured idle RAM, download size, or installed disk usage.

## Exact products and published information

| Product and primary source | Publisher / developer | Price shown | Approximate package size | Last updated |
|---|---|---:|---:|---|
| [SuperClipboard](https://apps.microsoft.com/detail/9nw4x6f4c4cl?hl=en-US&gl=HK) | DirtJeans / Ken Spencer Brown | HK$8; trial offered | 323.9 MB | 2026-09-19 |
| [Power Clipboard Manager](https://apps.microsoft.com/detail/9ndtgkn95qnk?hl=en-US&gl=HK) | AuraBit / AuraBit Studio | HK$15 | 187.1 MB | 2026-05-04 |
| [Clipboard - Copy & Paste](https://apps.microsoft.com/detail/9n3lg67x1nng?hl=en-US&gl=HK) | YU BAIHUI | Free | 340.4 MB | 2026-06-12 |

Prices and packages can change and can vary by market and architecture.

## Feature comparison

The columns refer to the official listings linked above.

| Your proposed requirement | SuperClipboard | Power Clipboard Manager | Clipboard - Copy & Paste |
|---|---|---|---|
| Text and image history | Advertised | Text; update adds screenshots/images | Advertised |
| File references | File paths advertised | Files/folders advertised | Files advertised; representation unclear |
| Pin content | Advertised; survives history clearing | Advertised | Unverified |
| Text search | Advertised | Advertised | Advertised |
| Filter by source app | Source app/webpage shown; app filter unverified | Unverified | Unverified |
| Block/card interface | Vertical cards shown | Separate tables/grids by type shown | Card grid shown |
| Keyboard access | Global shortcut and quick paste advertised | Global shortcut unverified | Keyboard operation advertised; global invocation unclear |
| Light/dark | Advertised | Advertised | Both shown in screenshots |
| Custom background image | Unverified | Unverified | Image backgrounds shown; importing a custom image unverified |
| Offline operation | Advertised | Advertised | Unverified |
| Portable build | Unverified | Unverified | Unverified |
| Standalone archive import/export and merge | Unverified | Unverified | Unverified |
| Low RAM and fast response | No measurements found | No measurements found | No measurements found |

Search advertisements do not establish whether the entire stored text is searched, whether Chinese substring queries work, or whether a short query such as `::` is supported. Likewise, displaying source information does not establish an app-filter workflow.

## What each app contributes to the comparison

### SuperClipboard

This is the closest competitor in everyday interaction. Its additional advertised functions include OCR, source navigation, contextual actions, privacy masking, docking, and tags. Its update makes tagging automatically pin an item. It presents itself as an interface around Windows clipboard history. The listing does not establish the underlying persistence limits or a portable archive workflow. [Official listing](https://apps.microsoft.com/detail/9nw4x6f4c4cl?hl=en-US&gl=HK).

Product lesson: establish an independent history contract for our application. Privacy masking hides a preview; capture exclusions prevent storage. Those are separate functions. If tags are added later, keep their behavior independent from pinning so users can organize disposable history without protecting it from retention cleanup.

### Power Clipboard Manager

Its particular advertised strengths are combining text entries, configurable timed cleanup, drag-and-drop, and choosing visible type grids. The screenshot's file “Source” column contains filesystem paths; that is insufficient evidence of copying-app attribution. [Official listing](https://apps.microsoft.com/detail/9ndtgkn95qnk?hl=en-US&gl=HK).

Product lesson: a type filter can help without requiring several permanently visible panes. Text combination is a plausible later feature. Define selection order and separators before adding it.

### Clipboard - Copy & Paste

Its main overlap is a visual card layout with search, keyboard operation, and rich-text/image previews. The description's synchronization language does not identify a LAN or cross-device protocol. Its Store requirements list 300 MB minimum and 750 MB recommended memory; those figures are not measured application consumption. [Official listing](https://apps.microsoft.com/detail/9n3lg67x1nng?hl=en-US&gl=HK).

Product lesson: card presentation and backgrounds alone will not distinguish our product. A compact panel should make useful history visible quickly, with readable text and keyboard focus regardless of the background.

## Feedback: what is actually available

All three official HK review sections displayed no reviews. That limits conclusions about user satisfaction, stability, or recurring problems; it does not establish that there are no reviews in other regions.

In the [Power Clipboard Manager developer discussion](https://www.reddit.com/r/windowsapps/comments/1t18v53/i_just_updated_my_app_power_clipboard_manager/), one person requested winget availability. The developer said Store distribution was the only option at that time and other channels were being considered. Another user was positive but reported multiple taskbar instances after launching the program again. The developer replied that the latest update fixed the issue. These are individual reports, not a representative survey or a verified current defect.

Two concrete requirements follow from that feedback:

1. Provide a direct portable ZIP distribution. Store and winget distribution can be added separately.
2. Make launching the application again activate the running instance. A second launch should not create another clipboard listener or competing database writer.

## Recommendation for our product

The combination to pursue is a small clipboard utility with user-controlled storage, reliable capture, and predictable retrieval. Pinning, search, themes, and cards belong in the baseline; they are already common in this comparison.

The portable model should be easy to demonstrate:

1. Capture text, images, and ordered file references into an application-owned store.
2. Export a consistent standalone archive containing history, pins, timestamps, and available source metadata.
3. Import it on another PC without an account.
4. Merge by stable event identity, preserving separate copies that happen to contain identical text.
5. Search full text and combine the query with source-app and content-type filters.

Example: copy `build failed` from a terminal at 09:10 and from a browser at 09:20. These are two events. They can share the same stored text bytes while retaining separate timestamps and source identities. Filtering for the terminal should find the first event. Re-importing the same archive should not create a third event.

File references will still point to their original targets. Transferring an archive does not transfer those files. Show a missing-target state when a path cannot be resolved.

### First-release scope

- Text, images, and file references, with supported formats preserved per copy.
- One chronological panel, full preview, text search, source-app/type filters, and a pinned view.
- Global invocation, complete keyboard navigation, explicit copy/paste/plain-text actions, and reliable focus restoration.
- Portable application and consistent archive import/export/merge.
- Pause capture, app exclusions, deletion, clear-unpinned, and retention by count, age, and bytes.
- Light/dark appearance and an optional static image background.
- One running instance, recoverable storage failures, and an informative missing-file state.

OCR, text combination, tags, and LAN sharing can follow once this foundation works. Source-app filtering must include an Unknown category: clipboard provenance is not always available.

### Performance must be demonstrated

The reported package sizes leave room to investigate a smaller distribution, but do not prove the competitors are slow or memory-heavy. Compare on the same machine and workload:

- Distribution size, installed size, and incremental history size.
- Idle private memory and working set, including any UI helper processes.
- Warm panel-opening latency and search latency at the 95th percentile.
- CPU/writes while idle and peak memory while capturing a large image.
- Reclaimed/reusable space after deleting image history.

Use at least an empty store, a substantial text history, and a mixed history containing large images. A framework label or an empty-app screenshot is insufficient evidence of the result.

These findings keep Windows first with SQLite as a reasonable starting direction. They do not establish the competitors' technology stacks. Choose the UI stack after a small capture/storage/panel prototype shows the implementation effort and resource costs.

## Product name

The exact name SuperClipboard is already used by a Windows clipboard application. Keep it as the working title if useful, but select a distinct public name before release to reduce search and support confusion. This is a product-positioning observation, not a trademark determination.

## Remaining verification

Hands-on testing would be needed to establish clipboard-format fidelity, app-filter availability, restart retention, actual import/export behavior, compatibility with password-manager privacy markers, and measured resource use. The current evidence supports the comparisons above without establishing those runtime properties.
