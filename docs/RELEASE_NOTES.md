# Archi 0.9.2 · Development preview

## Open and extract

- Archi can now distinguish a Finder last-used update from an edit on supported Mac volumes. Extract an unchanged ZIP immediately after opening it. A real change to an open archive requires a reload before extraction.
- Missing-volume errors explain how to assemble a split archive. The progress announcement follows the stage of the job without reading every percentage change.
- Cancellation and final installation now use the same lock so a late cancellation cannot promise to stop a committed operation.

## Help and Finder

- Press **⌘?** for searchable offline Help. **⌘/** still opens the shortcut reference. Help opens in a separate window and keeps your place in Settings or a dialog.
- Find illustrated instructions for creating encrypted archives, batch testing, extracting, using nested archives and choosing defaults. Troubleshooting covers recovery, disk space and incompatible formats.
- Settings → Finder checks the selected application before confirming a change. It explains per-file overrides and distinguishes a cancelled request from a timeout or missing file.

## Updates

- Cancel before installation begins. Archi checks package structure, expanded size and free space before replacing the app.
- Local diagnostics record startup, update stages, window readiness and exit requests to help investigate restarts. No archive names or passwords are needed.

# Archi 0.9.1 · 16 December 2026

## Finder and recent archives

- Open **Settings → Finder** to see which application opens each type. Choose **Use Archi** for an individual format and confirm the change. macOS may group several extensions into one type. Use Finder’s Get Info panel for types that require manual setup.
- If another copy of Archi handles a format, Settings identifies it. A new setup shortcut appears on the welcome screen when Recent is empty.
- Keep recent archives listed when a drive is disconnected. Remove a single shortcut without deleting its archive. History no longer checks every network path on startup.

## Stability and interaction

- A cancellation confirmation applies only to the operation that displayed it. If a batch advances while you decide, the next archive continues.
- Progress distinguishes cleanup and final installation from ordinary processing. Keep the destination connected until installation finishes.
- Password retries select the previous entry for replacement. Keyboard focus returns when dialogs close, and Space activates focused buttons without triggering Quick Look.
- Use the arrow keys on a pane divider to resize it, Home or End for the limits, and Enter to reset it. Screen readers announce widths in pixels. Reduced motion preferences are respected.
- Updates started from 0.9.1 show a restart confirmation and download progress. A failed recheck clears stale installation offers.

## Installation

On 0.9.0, choose **Archi → Check for Updates**. On older versions, quit Archi, open the universal DMG and drag Archi into Applications. Choose Replace if prompted. Requires macOS 13 or later on Apple Silicon or Intel.

---

# Archi 0.9.0 · 16 December 2026

[Development verification and outstanding release checks](QA_0.9.0.md)

## Everyday archive work

- Open an archive inside another archive in a read-only tab. Extract to a folder you choose or copy selected items to an editable ZIP or 7z tab.
- Use **Copy to Tab** from the contextual menu or drag the selection’s **Copy to Tab** button onto a writable tab. Check the destination folder before copying. The source stays intact.
- Choose **Archive → Checksums** or press ⇧⌘K to calculate SHA-256 and SHA-512. Paste a trusted digest to compare it, or copy either checksum.
- Compare sizes and modification dates side by side when files already exist. Choose Replace, Skip or Keep Both per item or for all remaining conflicts.
- Collapse batch results, stop after the current archive, reveal completed output or retry individual failures. Long jobs can show an estimated remaining time.

## Mac refinements

- Open Settings with ⌘, to configure startup, recent archives, completion, extraction, compression, Finder, appearance, privacy, updates and diagnostics. The Finder section reports the file types for which Archi is the default.
- Restore the window and adjust sidebar, inspector and column widths by dragging or using the arrow keys. Choose a light, dark or system appearance and one of three row spacings.
- Press ⌘/ for shortcuts. Keyboard navigation, accessible labels, focus indication and progress announcements have been refined.

## Safety and distribution

- If installation fails partway through extraction, creation or editing, Archi rolls back the changes. After an interruption, the next launch restores unfinished work or finishes cleaning up a completed operation.
- If the original drive is missing or a file has changed, Archi keeps the available copies and shows **Retry Recovery**. Reconnect the disk and move any edits you want to keep to a separate folder before retrying.

- Archi estimates free space before extraction, creation, previews and archive rewrites. It detects missing destination volumes and checks file identities again before replacing reviewed files.
- Paging can reuse one sorted view for up to 100,000 entries. Closing a tab releases the cached view.
- Enable daily update checks in Settings or choose **Archi → Check for Updates**. Installation requires confirmation and a verified signature. Archi verifies packages from the GitHub release feed.
- Upgrading from 0.8.0 or earlier? Download the universal DMG and replace Archi in Applications. Future updates can be installed from Archi.

---

# Archi 0.8.0 · 16 December 2026

- Use **⌘T** to open one or more archives in tabs, **Control–Tab** to cycle through them and **⌘W** to close the active tab. Test Archive moves to **⇧⌘T**. Drop archives on the tab strip to browse them. Finder’s Browse action now opens all selected archives.
- Each tab keeps its folder history, filters, sort order and selection. Closing it drops the archive index and any remembered password.
- Drag a selection of files or folders to Finder. A selection containing unsafe links or exceeding the extraction limit stops before the handoff. Use Extract to review warnings.
- Choose **Batch Extract or Test** on the welcome screen or under More. Review each result, open the output folders and retry unfinished items. Jobs run one at a time.
- In **Filters**, narrow a filename search to the current folder or search across the archive. Combine an extension with size and modification date ranges. Right-click a nested match and choose **Show in Folder**.
- Right-click a column header to choose or reorder columns, including compressed size, ratio, encryption, method and CRC. Drag header dividers to resize. Archi remembers column preferences locally.
- Toggle **Inspector** for sizes, savings, volume count and the latest integrity test in this session. Select a file to see its details and access Quick Look.
- Updated the JSON, URL, cookie and Zstandard dependencies and frontend tooling. Cleanup now sees a staging lock only after Archi has acquired it.

## Finder and archive improvements from the 0.7 preview

- Click Extract to unpack the selected items, or the entire archive if nothing is selected. New settings default to an archive-named folder beside the original. Existing destination preferences are preserved. If you prefer to choose each time, Archi opens the folder picker.
- Use the arrow beside Extract for Extract Here, a named folder, a different destination or detailed options. Quick extraction asks about conflicts. The explicit options dialog also supports Skip, Keep Both and Replace.
- Find Test Archive and Customize Columns under More. The status bar distinguishes the visible item count from the archive total and shows sizes. Open Folder goes to the actual extraction or creation destination.
- New Archive suggests an available name based on your files or folder. Choose another name or location with Choose. Compression and splitting are under Advanced options. Cancelling discards the draft. Failed creation clears the passwords.
- Finder integration settings let you browse, extract automatically or choose each time. Automatic extraction uses a custom destination when configured, otherwise the archive's parent. Multiple top-level items go into their own folder. Existing files are kept. Optional auto-close applies only after a clean Finder open extraction with no archive being browsed. Explicit Services retain their own actions.

## Reliability and data handling

- Finder requests wait for settings and survive jobs and dialogs. Empty selections give an actionable error. Integration status describes app support. Service visibility is controlled by macOS.
- Edits check the open version of the archive before rewriting it. Creation asks for approval for existing files, including split sets, and checks their identities again before installation.
- Disabling history prevents subsequent writes and hides leftover history. Changing views clears selection and invalidates pending Select All responses.
- If extraction stops during installation, the error reports the destination and completed counts. Already installed files can remain. Inspect the destination before retrying.
- The listing parser reads one record at a time. It rejects technical listings over 128 MiB, records over 1 MiB and more than one million entries. These limits apply to engine metadata, separately from the expanded file size setting.
- Icons are requested in groups of up to 100. Responses include only requested icons and missing icons can be requested again on later views.

---

# Archi 0.6.1 release notes

**Release status:** Signed and notarized macOS build. The manual release checklist is only partly complete for this build.

Archi 0.6.1 is Archi 0.6.0 with one display fix. The 0.6 series opens compressed tarballs directly, extracts archives that contain links, edits archives in place more naturally, and fixes a set of problems found in a full review of 0.5.0.

## Fixed in 0.6.1

- The Ratio column shows 0% for an entry stored larger than its original size, such as a tiny or encrypted file, instead of a cut-off negative number.

## Highlights of 0.6

- Open compressed tarballs (.tar.gz, .tar.bz2, .tar.xz, .tar.zst) straight to their contents, and extract, preview, or drag files from them.
- Extract archives that contain links: symbolic links are left out and counted, and hard links are extracted as copies of the file they name.
- Add files into the folder you are viewing inside a ZIP or 7z archive, and replace an existing file after confirming.
- Enter an archive's password once; Archi remembers it in memory until the archive is closed.
- Cancel a slow open, with a progress shelf that appears only when opening takes a while.
- Drop an archive on the window to open it. Dropping several asks before extracting them next to the originals.
- Drag large files and scripts out to Finder; drag-out now follows extraction rules instead of preview rules.
- Scroll through a folder instead of paging, with Command-A selecting every item in it.
- Use a standard menu bar: About and Settings in the application menu, a new Archive menu, an Open Recent submenu, and items that disable when they do not apply.
- See recent archives on the welcome screen.

## Finder and desktop

- Finder's Extract Here, Extract to Folder, Test, and Compress to ZIP no longer replace the archive you are browsing.
- Extracting from Finder puts an archive with several top-level items into a new folder named after it.
- A Finder selection of several archives continues past a password prompt or a damaged archive and ends with a summary.
- A Finder request Archi cannot handle is shown instead of being dropped, and selections of up to 1,000 items are accepted.
- Quitting or closing the window while an operation runs asks first.

## Fixes

- Passwords that happen to appear in the archive's name or path are accepted.
- File names such as aux.c, con.txt, or a name ending in a dot no longer block an archive on macOS.
- Extraction and archive creation work on exFAT and FAT drives.
- Extraction and creation stage on the destination's volume and move finished files into place instead of writing them twice.
- Keyboard shortcuts no longer start a second operation while one is running, and Command-A and Command-C work normally in the filter field.
- New Archive replaces an existing file once the save panel has confirmed it, and can replace an existing split-volume set after asking.
- Large selections are prepared quickly before extraction or deletion.
- Cancelling an archive edit no longer leaves a hidden temporary copy beside the archive.
- A deleted or unmounted default extraction folder no longer prevents settings from loading.

## Interface

- Errors in New Archive and Settings appear inside the dialog.
- Right-clicking a selected row keeps the selection and acts on all of it.
- Error, change, and progress banners sit beneath the toolbar; error titles are plain language.
- Dates are shown in your locale, sizes use the same units as Finder, and long names no longer push columns out of view.
- The sidebar follows navigation, and the context menu can be opened and used from the keyboard.
- Encrypted entries show a lock beside the name in place of the Encrypted column.

## Behaviour that changed

- Dropping a single archive opens it; in 0.5.0 it was extracted beside the original.
- The password for the open archive is kept in memory until it is closed; in 0.5.0 it was kept for one operation only. See Privacy.
- Copies made for Open, Quick Look, and drag-out are removed when Archi quits and at launch, instead of after about 24 hours.
- File > Open Recent is a submenu; the Open Recent dialog is gone.

## Security and privacy

- [Security design](SECURITY_DESIGN.md) is rewritten for this release, including link handling, staging on the destination volume, the exFAT rename fallback, password handling, and drag-out rules.
- [Privacy](PRIVACY.md) now describes the in-memory password, preview copy cleanup, and the hidden staging folder used on other volumes.
- On exFAT and FAT volumes a file cannot be installed atomically without replacement; Archi checks that the name is free and then renames.

## Distribution

- Product: Archi 0.6.1
- Bundle identifier: `com.nitivar.archi`
- Minimum system: macOS 13
- Architecture: universal Apple Silicon and Intel
- Archive engine: official 7-Zip 26.02 universal macOS binary
- Packaging: Developer-ID-signed, hardened-runtime, notarized, and stapled DMG

See [Supported formats](SUPPORTED_FORMATS.md), [Known limitations](KNOWN_LIMITATIONS.md), [Privacy](PRIVACY.md), [Security design](SECURITY_DESIGN.md), and [Third-party notices](../THIRD_PARTY_NOTICES.md).

## Verification

- Final artifact: `Archi_0.6.1_universal.dmg`
- SHA-256: `2a8d588e145d106560ad4e32954056f8b867d2305ce0f4c13bc1c4b8622d9d5d`
- Apple notarization: app submission `7665bc00-8b6f-4513-a1f8-e430d050e54c` and DMG submission `2786b91d-a86b-4e23-abc4-73f018e25567`, both accepted
- TypeScript/Vite production build and frontend tests
- Rust formatting, strict Clippy, unit, engine-contract, and security tests
- 100,000-entry listing and selection gates, and the 1,000-operation real-engine stress gate
- Universal Mach-O verification for Archi and the bundled `7zz`
- Deep strict code-signature verification
- Apple notarization, stapling, and Gatekeeper assessment of the app and the DMG
- Release verifier (`pnpm verify:macos`) against the `v0.6.1` tag

Checked on the installed 0.6.0 app, which differs from 0.6.1 only by the Ratio display fix: opening archives with Archi closed and already running; the Extract Here, Test, Compress to ZIP, and Compress with Options Finder Services; the destination prompt of Extract to Folder; and the refusal to quit during a running job. The Ratio fix was checked in the 0.6.1 app.

Not yet performed and not claimed here: Copy Path, creating, previewing, and modifying archives inside the app, cancellation and conflict handling, menus and keyboard shortcuts, drag-out, choosing a destination in Extract to Folder, and the clean-machine installation, upgrade, and uninstall checks. The artifact was built from the commit immediately before this record; the two differ only in these release notes and the screenshot, neither of which is packaged into the app.
