# SuperClipboard: feature additions and product advice

Date: 1 October 2026. This addendum extends [the initial research](SuperClipboard-research-2026-10-01.md). It makes pinning and text search explicit first-release requirements and adds filtering by the application a block was copied from. It records proposed behavior; no application implementation has been created.

The investigation uses official documentation, project source, and public feedback. Documented functions are distinguished from unverified behavior. No competing app was installed or benchmarked.

## 1. Added first-release requirements

| Requirement | Proposed behavior |
| --- | --- |
| Pin specific content | Pin/unpin a selected block. Persist the state across restarts and export/import. Keep it out of automatic history eviction. Provide a Pinned view. |
| Search based on text | Search full stored text, including text beyond the card preview, plus file names and user labels where available. Support literal fragments, Unicode, code, and Chinese text. Update results as the user types. |
| Filter by source app | Record source-app metadata at capture time. Let the user select one or more apps and combine that filter with search, content type, and Pinned view. Include Unknown source. |

These features should compose into one retrieval flow, rather than opening separate dialogs:

```text
Open with global shortcut
  -> type a text fragment
  -> optionally select source app / type / Pinned
  -> navigate matching blocks
  -> Copy, Paste, or Paste as Plain Text
```

Example: query `SELECT`, source app `VS Code`, type `Text`, Pinned enabled. Return only pinned matching text blocks copied from VS Code. Do not append unrelated pinned content to the results.

## 2. Pinning: retention and display are separate choices

Pinning should protect a block from automatic age/count/byte eviction. It should not rewrite the original capture timestamp or require the block to move to the top of the chronological history.

For the first release:

- All view keeps the existing newest-first ordering and shows a visible pin marker.
- Pinned view shows only pinned blocks, initially ordered by capture time.
- Search includes pins. All active filters also apply to pinned results.
- Clear History defaults to clearing unpinned items; deleting pinned items is a separate explicit action.
- Pin state and any label travel with the exported archive.
- Pinning one event does not automatically pin every past or future occurrence of identical content.
- Pinned content still counts toward storage usage. If pins consume the retention budget and no eligible history can be evicted, show storage-full status and pause additional persistence rather than silently removing pins.

The retention budget measures retained data; actual disk usage also includes database free pages, indexes, and journal files. The storage display should distinguish those costs. Pin protection is not permission to claim bounded physical disk use without measuring them.

If duplicate blocks are later collapsed in the UI, keep pinning semantics explicit. Pin the selected occurrence initially. A separate reusable saved-snippet model can follow if users need independent labels, editing, and manual ordering.

Pin indicators must remain legible in light/dark modes and over a custom background. Use an icon or shape as well as color. A closed [CopyQ report from 2020](https://github.com/hluk/CopyQ/issues/1398) describes an unclear pin marker in a dark theme. This is a historical design lesson, not evidence of a current CopyQ defect.

## 3. Text search: define what a match means

The default should be literal, case-insensitive substring search with tested Unicode behavior. A clipboard search often begins with a fragment rather than a complete word. Preserve exact payload bytes; search normalization is a separate representation and must not modify what is pasted.

Search these fields:

| Content | Searchable text |
| --- | --- |
| Plain or rich text | Full plain-text representation, including content beyond the preview. |
| Files/folders | File names and saved paths. Labels if present. |
| Image | Label and available metadata in version 1; text inside the pixels only after OCR is implemented. |
| Source app | Use the app selector initially. A future query operator can address app identity explicitly. |

Do not silently make the entire window title searchable by default. Titles may contain document names or private browsing context; app name and stable identity are enough for the requested filter.

SQLite remains a good storage choice. Index metadata such as source-app ID, type, pin state, and capture time. Search large text collections through a suitable index instead of loading the entire history into RAM.

SQLite [FTS5](https://www.sqlite.org/fts5.html) supports word-oriented tokenizers and trigram substring search. Trigram full-text queries do not match strings shorter than three Unicode characters, so a one- or two-character query needs a separate matching path. Indexes also consume disk space. Test the actual user expectation rather than assuming full-text indexing automatically solves all search cases.

Useful examples:

```text
SMP_LDM          exact code fragment
foo_bar          identifier containing punctuation
SELECT           case-insensitive SQL fragment
你好             two-character Chinese query
memory usage     a phrase
late_marker      text appearing after the displayed preview
```

Use ordinary search and visible filters first. Regex, fuzzy ranking, and search operators can come later. Typing should never cause automatic paste. Show the result count and active filters, with a clear reset action and an informative empty state.

## 4. Source-app filtering: record provenance per event

Source app means the application that supplied the clipboard data. It is different from the application that receives a later paste.

On Windows, [GetClipboardOwner](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-getclipboardowner) identifies the current clipboard-owner window, and [GetWindowThreadProcessId](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-getwindowthreadprocessid) can identify the process behind it. Resolve app identity and a display name during capture; resolve and cache icons away from the critical capture path.

The owner can be absent even while clipboard content remains. Owner/process metadata can also represent a helper or transport rather than the original application. Thus attribution is best effort. Use Unknown when evidence is missing; do not label an arbitrary foreground window as a confirmed source. If a foreground heuristic is used, record that it is inferred.

Suggested event metadata:

```text
event_id
payload references
captured_at_utc
origin_device_id
source_app_id         platform-aware identity, nullable
source_app_name       captured display name
source_kind           app / unknown / remote / imported
source_method         owner_process / inferred / imported / unavailable
pinned
```

Do not use a process ID as a durable app key; processes exit and IDs are reused. Keep a normalized platform identity, with room for grouping several executable locations or helper processes under one display app. Avoid persisting full executable paths or window titles unless a feature needs them.

Imported older clips with no provenance remain Unknown. Exported clips keep their original source identity even if that application is not installed on the importing computer. Distinguish capture provenance from origin device: an imported event can still have a known source app.

Deduplication must not erase provenance:

```text
09:00  Chrome    copied `hello`  -> payload H
09:05  VS Code   copied `hello`  -> payload H
```

Both events share one stored payload. A Chrome filter returns the Chrome occurrence; a VS Code filter returns the VS Code occurrence. If the UI collapses duplicates, filter matching events first and choose the displayed matching occurrence afterward. Do not keep only the source app of the globally latest occurrence.

When SuperClipboard republishes historical content, preserve the existing event's source and suppress the resulting self-capture. Otherwise the source filter eventually fills with SuperClipboard instead of the original apps.

App filtering changes visibility. App exclusion prevents future capture. Put them in distinct controls. A context-menu action such as Show clips from this app makes filtering easy to discover; Exclude future captures from this app belongs to capture settings. Exclusion does not automatically delete existing stored blocks.

Do not enable automatic filtering by the current paste target by default. When copying a browser fragment to paste into VS Code, filtering to content originally copied from VS Code would hide the desired browser block.

## 5. Comparable apps for these additions

Not verified means the reviewed sources did not establish the specific behavior; it does not prove the feature is absent.

| App | Pin/save behavior | Search and source-app filtering | Product lesson |
| --- | --- | --- | --- |
| Paste | Pinboards retain selected content beyond ordinary history expiry. | Documents combined source-app/type/date/device filters, search including pinboards, and OCR text search. | Strong reference for combining retrieval controls. Full boards and collaboration exceed the initial scope. [Search](https://pasteapp.io/help/search-and-filters), [pinboards](https://pasteapp.io/help/organize-with-pinboards), [retention](https://pasteapp.io/help/control-history-retention) |
| PasteBar | Saved clips, collections, tabs, and boards; do not confuse PIN-protected collections with pinning a history item. | Global search and type-to-search; official release 0.5.5 added source-app filters, a per-item filter action, and app exclusions. | Useful Windows/macOS reference for provenance and exclusions. Its wider workspace/automation scope is more than SuperClipboard needs initially. [Project](https://github.com/PasteBar/PasteBarApp), [source-app release notes](https://github.com/PasteBar/PasteBarApp/releases/tag/v0.5.5) |
| Clipaste | Advertises favorites/pinned snippets. | Advertises text search and app filters for Windows/macOS. | A close additional competitor to validate. The vendor also describes device/account-linked encryption; portable export/unlock behavior was not established here. Security and performance claims were not independently tested. [Official page](https://www.ntwind.com/cross-platform/clipaste.html) |
| CopyQ | Has an item-pinning plugin and tags. | Documents type-to-filter search. Its scripting API supports owner/window-title metadata and filtering; a dedicated stable app-ID dropdown was not verified. | Flexible, but SuperClipboard should make common filters directly accessible without commands. [Pin plugin](https://github.com/hluk/CopyQ/blob/master/plugins/itempinned/itempinned.cpp), [search](https://copyq.readthedocs.io/en/latest/basic-usage.html), [owner API](https://copyq.readthedocs.io/en/latest/scripting-api.html#currentClipboardOwner) |
| Ditto | Source exposes separate sticky ordering and protection from automatic deletion. | Source exposes description search and full-text search. A dedicated source-app filter was not established from the reviewed documentation/source. | Define Pin as a clear user action while preserving the chronological All view. Distinguish full-content search from preview search. [UI strings in source](https://github.com/sabrogden/Ditto/blob/master/Debug/Language/English.xml) |

Public feedback also reinforces basic workflow priorities. In a [Maus discussion](https://www.reddit.com/r/macapps/comments/1qwivay/maus_a_tiny_clipboard_manager_that_lives_where/), one user praised the app but described missing app exclusions as a blocker and reported target-focus trouble. Another wanted arrow-key navigation; the developer subsequently described adding it. These are individual reports about that discussion's versions, not current defect claims or a representative survey.

## 6. Other features worth including

| Priority | Feature | Reason |
| --- | --- | --- |
| Necessary for version 1 | Copy Only, normal Paste, and Paste as Plain Text | The same saved block has different uses in an editor, terminal, browser, or document. Make each action predictable. |
| Necessary for version 1 | Keyboard navigation and correct target restoration | The main daily workflow must work without reaching for the mouse or pasting into the wrong app. |
| Necessary for version 1 | Pause capture and app exclusions | Users need direct control over what becomes permanent history. Honor supported sensitive clipboard markers as well. |
| Necessary for version 1 | Type filters | Text / Images / Files combine naturally with the requested app and text filters and require little additional UI. |
| Necessary for version 1 | Retention policy and visible storage usage | Make unlimited history optional. Show pinned usage, retained bytes, and actual store size. |
| Necessary for version 1 | Delete and Clear Unpinned | History must be manageable without sacrificing saved content. Keep undo bounded if offered. |
| Necessary for version 1 | Reliable previews and file-reference status | Show full text/image on demand and identify missing file targets when checked. Avoid treating a reference as an embedded file. |
| Useful next | Labels for pinned items | Easier to find a saved command by a meaningful name than by its content alone. |
| Useful next | Undo recent deletion | Helps recover from a mistaken click. Define duration and storage cost rather than retaining deleted content forever. |
| Later | Tags, regex/fuzzy search, OCR, paste queue, LAN sharing | Useful for some workflows, but each adds configuration, processing, or lifecycle behavior. Validate demand before expanding scope. |

Capture exclusions based on source app are also best effort; sensitive format markers and manual pause provide additional controls. Hiding a preview is not equivalent to preventing storage.

## 7. Product advice

The proposed features are coherent, but common individually. SuperClipboard should be evaluated as one complete workflow: find an earlier copy quickly, recognize it, and reuse it accurately while keeping a portable and understandable store.

Three concrete workflows can guide the first release:

1. Recover a long code fragment by typing a substring and narrowing to VS Code, even if the match is outside the preview.
2. Find yesterday's browser screenshot through Images and the browser filter without decoding all stored images.
3. Reuse a pinned command after moving the archive to another computer, with its pin state and original provenance preserved.

Use one compact panel: All/Pinned views, search field, a filter button with visible active chips, and a scrolling block list. Keep timestamps, source labels, pin markers, and primary actions readable over any background. Keep optional previews and advanced controls out of the main retrieval path until needed.

Every filter should be visible and easy to clear. Keep ranking deterministic: begin with timestamp ordering, and introduce fuzzy relevance only if it solves a measured retrieval problem. Import/export must preserve IDs, supported payloads, pin state, timestamps, and source metadata.

The additions strengthen the earlier native Windows/SQLite proposal. They require metadata and search indexes, not a web-based UI. An app icon should be cached per application rather than stored separately for every event. A text search index can be shared by identical payloads while app/pin filters remain event-specific.

Treat tiny and fast as acceptance criteria. Measure a release build with a populated history, images, long text, active filters, and pins. Measure hidden RAM, open-panel RAM, peak capture memory, warm opening/search latency, and disk use after repeated eviction. A blank-window benchmark does not establish the product's footprint.

## 8. Acceptance cases for the added requirements

| Case | Expected result |
| --- | --- |
| Pin, restart, export, import | Selected block remains pinned and usable. |
| Clear History or automatic eviction | Unpinned eligible events can be removed; pins remain. |
| Search for a fragment beyond the preview | Correct block is returned. |
| Search short Chinese text and code punctuation | Matches follow the documented literal-search behavior. |
| Combine app + text + type + Pinned | Results satisfy every active constraint. |
| Equal text copied from two apps | Both source-specific queries return the correct occurrence. |
| Missing source metadata or old import | Unknown is filterable; the app does not invent provenance. |
| Paste a historical block | Original source remains; no new self-capture loop is created. |
| Exclude an app | Subsequent recognized captures are skipped; historical content is not silently deleted. |
| Pin marker over light/dark/image backgrounds | State remains legible and keyboard actions remain available. |

The first release should cover reliable capture/paste, the three requested retrieval features, portable storage, and retention control. The larger features can follow after those workflows are validated.
