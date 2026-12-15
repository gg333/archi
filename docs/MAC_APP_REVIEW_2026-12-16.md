# Archi for macOS · 16 December 2026

Reviewed source 90b3e97 (0.6.1) plus the local Finder changes. The installed app is 0.6.0. I would resolve the two data-loss risks below before publishing another release. The archive engine has substantially better test coverage than the workflows that decide which files the engine will operate on.

## Finder handoff fixed locally

The Rust queue removes an item when the webview requests it. The previous React effect could be cleaned up when settings arrived or a job started, and then ignore the item returned by that read. This explains a possible silent launch. The exact sequence in the installed app was not captured.

Archi now registers its provider before running the event loop, waits for settings to settle, retains in-flight requests and refusals across pauses, and dispatches one request at a time outside jobs and dialogs. An empty file selection now reaches the app's error banner as well as the Service caller. See `src/shellRequests.ts`, `src/App.tsx`, `src-tauri/src/lib.rs` and `src-tauri/macos/archive_services.m`.

## 0.7.0 follow-up

The findings below describe the reviewed 0.6.1 source. All nine areas have local changes in 0.7.0. See [0.7.0 release notes](RELEASE_NOTES.md) for the new behavior. The extraction failure fix reports partial results and preserves completed files.

- All 86 Rust tests passed including stress and benchmark cases, along with 16 frontend tests, TypeScript, Vite, formatting and Clippy. New cases cover version changes, late installation failure, listing budgets, opt-out, selection changes, creation approval and cancellation, Finder action dispatch, auto-close and icon batching.
- In a separate Apple Silicon QA bundle, native macOS Services extracted a two-file ZIP with Archi closed and running, tested the ZIP and created a new ZIP. File contents were compared against the originals. Launching with a document verified automatic extraction and closing. History remained disabled. The temporary Services registration was removed.
- Checked the browser and creation dialog with sample data at 980 × 680 and 720 × 480. Verified the universal bundle signature, both architectures in the app and engine, version, identifier and all five Service ports. The build is ad hoc signed. Intel execution, real Finder menu visibility, the interactive destination and compression options Services, accessibility and external-volume behavior remain release checks.

## Original findings

These are source-review findings. No user files were changed to demonstrate the failure cases.

### High · Edits can apply to a different archive at the same path

`src/App.tsx:297–305, 1247` polls for changes every three seconds. Keep browsing disables monitoring and leaves edits available. In `src-tauri/src/commands.rs:466–495`, delete lists the current file and matches the selected names against it. The rewrite checks for changes only from the time the copy starts (`src-tauri/src/safe_paths.rs:68–141`). A replacement archive containing the same names can therefore lose entries selected in the old view.

Bind all edits to the version installed in ArchiveStore. Check that version when taking the rewrite snapshot and retain the existing commit check. Test add, delete, rename and comment after replacing a disposable open ZIP with another containing the same names. Require reload and verify the replacement stays identical.

### High · Save approval can outlive the file the user chose

`src/App.tsx:1048–1068` always passes replacement approval for interactive creation. The save panel runs before submission. A file created or changed in between can be overwritten. For split output, `src-tauri/src/safe_paths.rs:861–868` can also remove the unsplit base file. Finder's automatic ZIP action passes false and is separate.

Default to exclusive creation. Bind replacement to the confirmed file identity and verify it again at installation. Test an initially unused name that becomes occupied, a changed existing file, and split output. Preserve all unapproved files.

### Medium · Cancelled New Archive drafts retain files and passwords

`src/App.tsx:340, 358, 491–498, 1033–1068, 1350` closes the dialog without clearing its inputs, output, encryption fields, visibility or split size. A later drop can append to the old list. A new default format can hide options that submission still validates. Cancel with Show passwords enabled, reopen New Archive and check the fields. Also try Finder compression options and a default TAR format.

Reset the entire draft on dismissal and initialize each new workflow explicitly. Retain only non-secret fields for a retry after failure. Clear passwords on disabling encryption or changing format.

### Medium · Recent history can be written after opt-out

`src-tauri/src/settings.rs:192–231` checks the history setting before canonicalizing the path and taking the write lock. A concurrent save can disable history and delete recents between those steps. The later writer can recreate the file. The read method also returns stored paths without checking the setting.

Read the setting and update recents under one lock using a helper that does not acquire the lock again. Test a paused writer crossing opt-out and restart with a leftover history file. Both should leave the list empty.

### Medium · Selection can outlive its browser view

`src/App.tsx:1179–1197` checks only the archive path when an asynchronous Select All completes. A folder or filter change in the same archive can restore an invisible selection. Delete confirms a count and archive name. Shift-click also does nothing if the old anchor is absent from the new view. Associate selection with the full browser view and discard late responses. Test on more than 200 entries, switching folders during Select All and then shift-clicking.

### Medium · Extraction can partially finish without saying which files changed

`src-tauri/src/safe_paths.rs:689–735, 1294–1374` preflights conflicts and installs files sequentially. A late I/O failure can leave earlier replacements committed. `src/App.tsx:801–841` reports a general failure. Return a partial result with counts, destination and recovery guidance, or keep backups through the complete commit. Inject a late write failure in a disposable directory and verify both files and messaging.

### Medium · Large archive listings have no explicit memory budget

`src-tauri/src/jobs.rs:585–623` reads complete engine logs into memory and converts them into strings before parsing. UI paging limits rendered rows but does not bound this earlier work. Measure peak memory during long listings and cancellation. Stream listing records, bound diagnostic output and provide a clear resource-limit error.

### Lower · Finder feedback and browser polish

- `src-tauri/src/shell_requests.rs:152–163` reports fixed counts and a local registration flag. Refresh Status cannot confirm that macOS exposes each Service. Label this as app support and distinguish it from user enablement.
- `src/App.tsx:578–595` reconstructs the reveal path from the parent or chosen destination. The engine can create an enclosing folder (`commands.rs:882–918`). Pass the actual result destination through the batch and test archives with several top-level entries.
- `src/App.tsx:277–283` marks all icon keys requested, while `src-tauri/src/lib.rs:125–149` handles only 100 per call and returns the whole cache. Batch the keys, retry missing responses and return only the requested icons.

## Product and engineering assessment

The core local utility covers browsing, extraction, creation, testing, encrypted ZIP and 7z workflows, split volumes, editing and Finder entry points. Prioritize reliable handoffs, recovery and clear confirmation over adding formats. Multi-file Open With currently opens just the first archive. Batch failures summarize names and lose individual reasons. A results list with per-item outcomes and retry would help users finish mixed selections.

Keep the native path validation, staging, quarantine handling, password transport checks and rewrite verification. Add component-level workflow tests around the actual App, including dialog cancellation, password retry, changed files and selection. Extract New Archive and browser selection state from the large App component. Move long positional operation arguments into typed options. Add a packaged Service smoke test alongside the existing CI checks.

## Initial 0.6.1 verification and limits

- 7 frontend tests and 81 Rust tests passed, including the two normally ignored stress and benchmark tests. Rust formatting, Clippy with warnings denied, TypeScript, Vite, local Apple Silicon packaging and signature verification passed.
- The final build ran through a temporarily renamed and registered test copy using macOS NSPerformService. Extract Here passed five cold launches and one warm launch. Each extracted Unicode-named file matched the source byte for byte. Test Archive recorded success. The test copy was quit and its Service entries unregistered. The app uses the normal local diagnostic log.
- An earlier harness released the pasteboard immediately and produced intermittent misses. Holding it through delivery removed that ambiguity. The native tests bypassed the Finder menu itself.
- No installation, publication, Developer ID signing or notarization. No Intel, clean-machine, external-volume or fresh dependency advisory verification. The two compression Services, destination picker, drag-out, Quick Look, VoiceOver, permission prompts and interactive password dialogs still need live release checks. Automated engine coverage does not establish that each UI path works.
