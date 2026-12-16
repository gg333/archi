# Archi 0.9.2 release plan

**Status** Released 17 December 2026 with [outstanding verification](QA_0.9.2.md) · **Baseline** [0.9.1 QA](QA_0.9.1.md) · **Next milestone** 1.0 release candidate

A first-time user should be able to install Archi, make it the ZIP default, extract safely, recover from an interruption and update successfully without developer assistance. Help must remain available when the Mac is offline or an operation is blocked.

Keep archive formats, platform support and the archive engine's feature set stable. Defer unrelated features and broad visual redesigns until after 1.0.

## Priorities and effort

| Workstream | Effort | Evidence required |
|---|---:|---|
| Reliability and data safety | 30% | Recovery matrix with before and after hashes |
| Documentation and support | 25% | Searchable offline Help and published web guides from shared content |
| Finder and signed updates | 15% | Recorded default changes and repeatable upgrade results on isolated systems |
| Interaction and accessibility | 15% | Keyboard, VoiceOver and visual walkthroughs |
| Performance, compatibility and security | 15% | Reproducible benchmarks, platform results and dependency decisions |

The percentages guide effort. Data loss, unsafe extraction, broken launch, failed updates and missing core Help block release regardless of allocation.

## 1. Reproduce the two 0.9.1 reports first

Start these investigations alongside the documentation outline. Capture the original behaviour before changing it. Use disposable files, a separate account and a controlled update feed. Leave personal file associations and the public feed untouched.

### Finder and ZIP

Finder twice reported a missing path while saving a per-file preference for a OneDrive ZIP. The file was writable when inspected and macOS listed Archi as eligible. The failing path was redacted. A cloud provider fault remains unproven.

- Compare a local ZIP with downloaded and online-only copies in OneDrive and iCloud Drive. Include a read-only location and an offline retry.
- Test Finder **Always Open With** for one file, **Get Info → Open with → Change All** for the type, and **Archi → Settings → Finder → Use Archi** separately. Record results after confirmation, refusal, refresh and relaunch.
- Check the actual handler by URL for both the file and ZIP type. Double-click a second ZIP, verify unrelated types retain their defaults and restore test-account defaults. Repeat with a duplicate app and after an upgrade.
- Update Settings to distinguish per-file overrides from the type default. Preserve actionable macOS errors, distinguish refusal from timeout and confirm the handler before showing success. Link to the Finder guide.
- Test all five [Finder Services](RELEASE_CHECKLIST.md) cold and warm. Each request must run exactly once or visibly explain why it cannot proceed.

**Pass** A clean account can set and verify ZIP defaults through Archi and Finder. Document any reproducible Finder-only limitation with a tested workaround. Never suggest removing Archive Utility or disabling macOS protections.

### Signed update and restart

The 0.9.0 → 0.9.1 update installed a verified binary and loaded its main page. The restarted process exited about 46 seconds later. There was no crash report and the cause is unknown.

- Trace update acceptance, download, verification, restart, window readiness, close requests and exit reasons. Keep diagnostics local and omit file paths, filenames, passwords and archive data.
- Rehearse the previous transition where possible. Test 0.9.1 → candidate and candidate → higher test build so both the old and new updater code run. Keep rehearsal keys and assets separate from production.
- Run three consecutive upgrades per supported architecture from a restored test snapshot. Observe the window for at least five minutes each time, open a sample archive, check history and settings, quit and relaunch. Verify a second update check reports the expected state.
- Test an active job, cancellation before installation, network loss, invalid signatures, insufficient space and interruption. Confirm a usable signed installation remains or can be recovered with the documented DMG procedure.

**Pass** Every successful upgrade leaves one responsive app with preserved settings. Invalid packages never install. Block on an unexplained repeat exit. If the original exit cannot be reproduced, retain the evidence and monitoring plan without claiming a root-cause fix.

## 2. Prove recovery and data safety

Extend the [existing disk tests](QA_0.9.0.md) and [release checklist](RELEASE_CHECKLIST.md). Use disposable volumes with known fixture hashes. Record the expected outcome before each interruption.

| Workflow | Exercise | Required result |
|---|---|---|
| Extract to new and existing folders | Cancel during staging, interrupt installation, fill the disk, revoke write access | No silent overwrite. Restore prior content or retain recoverable copies with clear instructions |
| Create, edit and copy between tabs | Replace an existing archive, disconnect storage, change a target externally | Preserve source data and newer edits. Verify final archive integrity and recovery records |
| Batch, encryption and split sets | Mix success, wrong passwords, corruption, missing volumes and late cancellation | Identify completed, failed and pending items. Retry only intended work |
| Recovery after restart | Reconnect a physical test drive, repeat recovery, simulate missing records | Identify retained copies and next steps. Never discard the only usable copy |

Repeat on APFS and exFAT. Include low space on both startup and destination volumes. Check cleanup after success, cancellation and restart. Verify extraction limits, unsafe links and malformed archive handling against the existing safety policy. Add a regression test for every reproducible app defect where automation is practical.

## 3. Deliver a shared user guide

### Author once

- Create Markdown topics under `docs/help/` with stable IDs, titles, search aliases, related topics and version metadata. Generate the offline search index and static website routes from one manifest.
- Reconcile [Supported formats](SUPPORTED_FORMATS.md), which still names 0.8.0, with the compatibility tests and [known limitations](KNOWN_LIMITATIONS.md). Generate the same capability table for both surfaces. Distinguish tested support, best effort and unsupported actions.
- Render trusted bundled content with raw HTML disabled and allowlisted links. Keep search local. Bundle essential images and text with the app. Make external links explicit.
- Fail CI on duplicate IDs, missing required topics, unresolved contextual links, broken anchors, missing images or stale generated output. Test website paths under the deployed repository prefix and the installed app with networking disabled.

### Content and support coverage

| Topic | What the user can accomplish |
|---|---|
| Getting started | Install, launch, navigate tabs, update, uninstall and understand what data remains |
| Open and extract | Browse, preview, search, choose a destination, compare conflicts, batch extract and find results |
| Create and encrypt | Choose a format and compression level, create a password-protected archive and understand compatibility and password loss |
| Split archives | Create volumes, identify the first part, gather missing parts and open a complete set |
| Edit and transfer | Add, rename, delete and copy between tabs. Explain single-volume ZIP and 7z editing and the extract-and-recreate option for RAR |
| Nested archives | Browse read-only contents, understand preview limits and extract before editing |
| Checksums | Compare SHA-256 with a trusted value and verify each split volume separately |
| Finder | Configure Services, set defaults, resolve overrides and troubleshoot cloud files |
| Safety and recovery | Understand extraction limits, locate retained files, protect external edits and retry recovery |
| Shortcuts and accessibility | Find actual menu shortcuts and complete common tasks using the keyboard |
| Troubleshooting and support | Resolve common errors, gather redacted diagnostics, report bugs, request features and report security concerns privately |

### In-app Help

Add **Help → Archi Help** with ⌘? and preserve ⌘/ for the existing shortcut reference. Verify both on supported keyboard layouts. Reuse one searchable window with back and forward navigation, clear empty results and focus restoration. Opening Help must preserve the current selection, dialog inputs and running job.

Route stable error codes and relevant controls directly to articles for ZIP defaults, read-only formats, extraction limits, missing volumes, password failures, recovery, inaccessible destinations and failed updates. Keep the immediate remedy visible in the dialog. Test Help access while a modal is active.

### Website

Add a **Help & Support** landing page with a task-based guide, FAQ, troubleshooting, installation and removal, Finder setup and support contacts. Reuse the existing formats, security and privacy pages and preserve existing URLs. Link public reports to the project tracker and private disclosures to [the security policy](../SECURITY.md).

Capture extraction, creation, encryption, nested browsing, batch results and Finder settings after labels stabilise. Use fictional filenames and data, descriptive alt text and readable crops. Check all pages at four widths, in both appearances and with keyboard navigation.

### Acceptance walkthrough

Give a first-time tester a clean installation and no coaching. Ask them to find answers offline and on the website to these five questions. Record the search phrase, result, task outcome and any point where help was needed.

1. Why does my ZIP still open in Archive Utility?
2. Why can't I edit a RAR archive?
3. Why is Archi asking about an extraction limit?
4. Where are my files after an interruption?
5. Which part of a split archive should I open?

**Pass** All five answers are discoverable and accurate on both surfaces. An independent tester completes installation, extraction and a simulated recovery using the published instructions alone.

## 4. Refine and validate the whole app

- **Interaction** Review welcome, recent items, tabs, progress, conflicts, Settings and recovery. Show what happened, which items completed and the next safe action. Check long names, small windows, full screen, display changes, reduced motion and both appearances.
- **Accessibility** Complete open, test, compare, extract, recover and Help search with keyboard alone and spoken VoiceOver. Check labels, focus order, announcements and return focus. Avoid repeated progress announcements.
- **Performance** Repeat the [0.9.1 baseline](QA_0.9.1.md) on comparable hardware, including three 1,000-listing runs, ZIP64 and 100,000 entries. Separately measure the app, webview and engine during a two-hour open, preview, extract and close loop. Record responsiveness, cancellation latency, memory trends and temporary storage. Investigate sustained growth or a repeatable slowdown above 15% before sign-off.
- **Compatibility** Exercise a clean installation, upgrade, uninstall and reinstall on Intel and Apple Silicon, covering macOS 13 and the current supported release. Verify Services registration, duplicate app handling, default associations and retained preferences.
- **Security** Re-run dependency audits, disposition each of the ten prior maintenance warnings and review changes to Help rendering, native commands, logging and update verification. Schedule independent review before 1.0. Block unresolved high-impact findings.

## 5. Release sequence and decision

1. **Baseline** Record reproduction results, prepare isolated accounts and volumes, inventory existing documentation and agree on topic IDs.
2. **Implementation** Land fixes with regression tests. Build the guide generator and Help window in parallel. Finalise contextual links and screenshots after workflows settle.
3. **Candidate** Freeze behaviour. Record build hash, hardware, OS, fixtures, expected and actual results, evidence and untested cases in `docs/QA_0.9.2.md`. Run frontend and Rust suites, build, formatting, Clippy, audits, documentation checks and the [packaged release checklist](RELEASE_CHECKLIST.md).
4. **Go/no-go** Require the gates above, independent walkthrough and a signed, notarized, stapled universal app and DMG. Verify embedded Help, checksums, updater signature and both architecture entries. Mark unavailable hardware or incomplete tests as pending. Record residual risks and owners before deciding whether to ship.
5. **Publication** After release approval, publish matching GitHub assets, website, release notes and support pages. Verify public bytes, then perform the real 0.9.1 → 0.9.2 update on a controlled Mac. If launch or installation fails, stop offering the affected update, publish recovery guidance and validate a corrected build before resuming.
6. **1.0 RC** Freeze feature scope. Review field reports, close remaining compatibility and independent security findings, repeat critical workflows and decide whether to promote the candidate.
