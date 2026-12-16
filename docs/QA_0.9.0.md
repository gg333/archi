# Archi 0.9.0 development verification

16 December 2026 · Apple Silicon Mac · Local, ad hoc signed universal build

## Scope and evidence

| Area | Evidence | Remaining release checks |
| --- | --- | --- |
| Archive operations | 109 Rust tests passed with stress tests enabled. This count includes the subprocess helper and the opt-in disk harness. Both image formats were also run explicitly. Tests cover archive creation, listing, integrity, extraction, edits, corruption, encryption, links, cancellation, cleanup and recovery. | Physical power loss and surprise USB removal during active I/O require a disposable system and device. |
| Recovery | Forced process termination before and during installation, after synchronization, after commit, during rollback, during cleanup and while rewriting an archive. Tests checked restored file contents, directory removal, retired split volumes, late collisions, locked records and safe retries. | Repeat on release hardware and a slow removable drive. |
| Data safety | Real permission denial and disk exhaustion. Controlled detach and remount of separate 128 MiB APFS and exFAT images during staging and installation. Missing, malformed and altered records, redirected paths, edits with restored timestamps and unrelated new files in output directories all exercised. | Disk images exercise filesystem behavior on the development Mac. They cannot reproduce a failing physical controller. |
| Finder | All five Services were invoked cold and warm with two inputs through AppKit under unique QA names. Extract Here and Extract to Folder produced matching contents. Keep Both retained both versions. Four integrity tests completed. Quick ZIP and configured ZIP produced four archives with all eight inputs verified byte for byte. | Recheck discovery and menu visibility from Finder on a clean release installation. The first immediate request in an earlier run failed before registration refreshed. The later test allowed three seconds after registration. |
| Settings and interaction | 28 frontend tests passed, including the recovery banner and retry action. The packaged QA build opened a separate Settings window from the toolbar and with ⌘,. Saving the Inspector preference changed the archive window. The macOS accessibility tree exposed the settings controls, archive row labels and both splitter values. | Complete a spoken VoiceOver pass, keyboard-only workflows, full-screen restoration and display changes. |
| Appearance | Light and dark layouts were inspected at 980 × 680 and 720 × 480 with simulated archive data. All eight sections were exercised before the separate window was introduced. General, Appearance, Finder and Updates were also inspected in the native window. | Recheck all sections, focus order, and high-contrast text on the final notarized build. |
| New tools | A native SHA-256 result matched shasum. SHA-256 and SHA-512 standard vectors and cancellation passed. Frontend tests covered digest comparisons, a nested read-only tab with destination selection, and copying to another tab after confirmation. | A real encrypted ZIP containing an encrypted 7z was opened in the engine tests. The selected file was transferred into another 7z with a third password, preserving the original and cleaning up the temporary copy. Repeat the full UI workflow on the release build. |
| Updates | Both architecture slices contained matching JS and CSS entry points. The app and engine were universal. A disposable-key rehearsal checked version, bundle ID, signatures, modified-package rejection and both manifest targets. The unpacked app passed local code-signature verification and its executable matched the original. Manual checking reported the unpublished feed as unavailable. | Publish a signed, notarized update and verify install, restart and preference retention on a disposable older updater-enabled copy. |
| Dependencies | A pnpm audit flagged semver 6.3.1 in the build tools. The lockfile now uses 6.3.2 and the repeated audit reported zero known vulnerabilities. The Rust advisory check reported zero vulnerabilities and ten unmaintained-crate warnings. The optional Windows ZIP installer dependency was removed. Rust formatting, Clippy with warnings denied, TypeScript, Vite and Git whitespace checks passed. | Track maintenance warnings and repeat audits at release time. |
| Installation | Rebuilt 0.8.0 and 0.9.0 under a temporary identifier. Opened a document in 0.8.0, upgraded in place, confirmed recent history survived and verified that the packaged 0.9.0 app rolled back an interrupted extraction at startup. Separately launched 0.9.0 with empty configuration and checked the welcome screen. Removed the test copies from service, checked Launch Services and verified the signature and version of the installed 0.8.0 app. | The same macOS account was used. A fresh Mac, actual notarized DMG, Gatekeeper, real file associations, Intel hardware and minimum macOS still need release verification. |

## Recovery verification

The tests in [recovery_tests.rs](../src-tauri/src/safe_paths/recovery_tests.rs) launch a second process with a test-only pause, check that live work is skipped, kill it and run recovery. The production executable has no test pause. The packaged startup check used a record from a killed worker in a disposable profile. The final plan checksum was also covered by the subsequent automated runs.

Each volume test creates a private image. It verifies a separate device and a maximum capacity of 128 MiB before streaming a 140 MiB source. It checks that the destination archive does not appear, the pre-existing file survives, and the error identifies insufficient space. The external-drive test exposed an exFAT cleanup issue with macOS companion files. The fix leaves companion handling to macOS and retains unexpected leftovers for review.

Run from the repository root with sufficient temporary space for ZIP64. The last two commands mount temporary images on macOS.

```sh
cargo test --manifest-path src-tauri/Cargo.toml --locked -- --include-ignored
pnpm test
ARCHI_TEST_DISK_IMAGE=1 cargo test --manifest-path src-tauri/Cargo.toml --locked --lib isolated_apfs_volume -- --ignored --nocapture
ARCHI_TEST_EXFAT=1 ARCHI_TEST_DISK_IMAGE=1 cargo test --manifest-path src-tauri/Cargo.toml --locked --lib isolated_apfs_volume -- --ignored --nocapture
```

## Performance observations

The synthetic 100,000-entry listing took 420 ms to browse. Its estimated Rust listing size was 17 MiB. The test process peaked at 92.8 MiB resident memory. Repeating a small archive listing 1,000 times took 2.71 seconds in an earlier run.

The ZIP64 test created, listed, tested, extracted and installed a compressible payload of 4 GiB plus four bytes, including the recovery checksum and a verified marker spanning the 4 GiB boundary. It took 24.66 seconds with a peak resident size of 14.0 MiB for the test process. The earlier 9.08 second measurement ended before the installation step. The timings use debug test binaries. The process measurements exclude the webview and separate 7-Zip process.

See the [release checklist](RELEASE_CHECKLIST.md) for checks that require the release artifact or other hardware.
