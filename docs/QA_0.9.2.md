# Archi 0.9.2 verification

16 December 2026 · Development checkout on top of 180a8a7 · Apple Silicon · macOS 27.0

**17 December 2026 · Release approved with outstanding checks.** The [release build](https://github.com/gg333/archi/commit/63deaa3bfc9071caa8c9be4368a58007cb0f1847) passed [CI](https://github.com/gg333/archi/actions/runs/49870537691), all 117 Rust tests and 40 frontend tests, and the isolated filesystem checks. The reported ZIP extracted successfully on the development build. The notarized app replaced that build on the test Mac and launched successfully.

Apple accepted the app and disk image. Both passed stapling and Gatekeeper checks. The updater verified the package and rejected tampering. The packaged archive engine passed ZIP, 7z, TAR and encrypted split tests on Apple Silicon and under Rosetta. The DMG SHA-256 is `7ce9555ad13ae283a7c38acf2e94ca5cf096589664a8c365412fd43c702da93c`.

The release dependency update reduced Rust maintenance warnings from ten to five. The Vite development server fix in [PR 35](https://github.com/gg333/archi/pull/35) followed the tagged build. The patched frontend produced byte-identical static files. Use current main for development.

Alternating 1,000-listing benchmarks had medians of 4.64 seconds for the earlier 0.9.1-era test executable and 4.74 seconds for the release. Both were slower than the historical 2.43 seconds. Repeat under controlled conditions. Physical Intel and macOS 13, clean-account, long-duration, accessibility and independent checks remain open below.

## Development observations from 16 December

 The [plan](PLAN_0.9.2.md) calls for additional hardware, independent walkthroughs and repeat upgrades. This report separates evidence from the development Mac from the remaining [release checks](RELEASE_CHECKLIST.md).

## Automated checks

- 117 Rust tests passed with ignored tests enabled, including the helper and opt-in disk harness. The disk harness also ran explicitly against disposable APFS and exFAT images using the [disk test procedure](QA_0.9.0.md). Both passed controlled disconnection, reattachment, rollback, cleanup and real disk exhaustion. The 140 MiB write to each 128 MiB filesystem failed without installing the new ZIP or losing the old file.
- 40 frontend tests passed. TypeScript, Vite, rustfmt and Clippy with warnings denied passed. Coverage includes the creation draft and Finder Help links, a timed-out default request, a genuine change during extraction, disabled menu actions, search, navigation and empty results.
- Three isolated 1,000-listing runs took 2.795, 2.368 and 2.204 seconds. The median is within 15% of the 0.9.1 median of 2.43 seconds. The slowest run exceeded that threshold once. Peak resident size was below 15 MiB for the test executable alone. The ZIP64 round trip and 100,000-entry browse also passed.
- The app and site share 17 topics and six screenshots. Local browser runs covered 375, 768, 1080 and 1440 pixels in light and dark appearances. The five support queries opened the right articles on both surfaces. Back, Forward, empty search, screenshots, paths under /archi/ and horizontal overflow were checked with external requests blocked. Screenshots use the actual frontend with fictional data.
- Run `pnpm help:check`, `pnpm test`, `pnpm build`, then in src-tauri run `cargo fmt --check`, `cargo clippy --locked --all-targets --all-features -- -D warnings` and `cargo test --locked -- --include-ignored`.

## Data safety evidence

| Scenario | Expected and observed result |
|---|---|
| Update Finder last-used metadata on a loaded ZIP | The 0.9.1 regression test failed before the fix. The revised native app extracted both files without reloading. Extracted bytes matched the fixture, including the Unicode name. |
| Modify the same inode, restore its modification time and preserve length | The browser marks the source stale. Extraction and editing reject that open version. A replaced inode is rejected too. The strict fallback remains in use without a write generation. |
| Interrupt replacement during installation, then recover twice | SHA-256 of both the original destination and source matched their pre-interruption values. The second recovery did no work. |
| Interrupt editing, retire split parts, change output externally or damage the record | Tests restored old content or retained disputed copies for manual review. Late name collisions, permission denial and staging cleanup were covered. |
| Cancel before installation or after the job changes | An accepted cancellation blocks installation. A stale job ID cannot cancel a subsequent operation. |

## Native workflow checks

A separately identified QA build used disposable files and its own profile. The installed public application and user defaults were left in place.

- All five named Services were exercised via AppKit with the process stopped and running. Four extractions and four created ZIPs were byte-checked. Both integrity requests completed. The options workflow retained the first ZIP and created a numbered sibling. The initial cold test released its temporary pasteboard immediately and recorded a refused request. Retaining the test pasteboard through delivery resolved it in the repeat. Repeat from Finder itself on a clean Mac.
- ⌘? first opened the shortcut reference during QA. After fixing the AppKit handling, ⌘? opened Help, ⌘/ opened Keyboard Shortcuts and ⌘F focused Help search. Searching for “missing volume” opened the split guide. The native Help window loaded from the local app URL. Closing it returned to the original New Archive sheet or Finder settings.
- The official 0.9.1 report showed two failures of Finder’s per-file binding on a OneDrive ZIP. The underlying path was redacted. No provider fault was established. The QA build displayed type defaults and the correct guide. The macOS default was not changed.

## Signed upgrade rehearsal

Used the native updater with a loopback server, disposable signing key, separate bundle identifier and separate profile. The starting app was rebuilt from 180a8a7. The next two packages used the development source during testing, with a synthetic 0.9.3 version for the second transition. Neither package is a public release. Repeat on the final signed artifacts.

| Step | Observation on Apple Silicon (IST) |
|---|---|
| 0.9.1 → 0.9.2 | Installed at 22:03:26. The restarted window opened the fixture, reported up to date and remained responsive through 22:08:43. |
| Decline and retry | Declining left 0.9.2 running. An 8 KiB truncated package with the original signature failed verification at 22:05:30. No install started. |
| Restore the signed package | At 22:08:43, diagnostics recorded signature verification, installation, restart request and programmatic exit. The higher test build reported main window readiness a second later. The recent ZIP reopened, the history file hash matched and a second update check reported up to date. Strict code signature verification passed. |
| Observe the second restart | The process remained responsive beyond five minutes. Guide.zip passed Test Archive. Settings opened, the Inspector preference saved and ⌘Q exited cleanly. |
| Launch the final isolated 0.9.2 build with the server stopped | The fixture reopened from Recent with Inspector enabled. The history and preferences hashes matched across relaunch. Check for Updates offered a connection retry without the raw request URL seen in the earlier rehearsal build. |

The earlier unexplained exit after 46 seconds did not recur. Its cause remains unknown. Keep the restart diagnostics enabled during release testing. The test server was stopped, the disposable key removed and the temporary apps retired. The installed 0.9.1 signature still verified.

| Rehearsal input | SHA-256 |
|---|---|
| Guide.zip | `70fd5f2346e1c5441985dcd72740837e0b06753a4889040c01165a58e50f53c6` |
| History before and after | `5d7f02baa381d5b8a16c6db376cc922fd6b795d6bb29d9997c19f10214619807` |
| 0.9.2 test package | `eb92c39e6a406bfafcb9f3d07ba3d146b833c92115860814061174e9f3080ca3` |
| Higher test package | `41f4b29dc36e7bb82357f2872f2de34fd36009ebc81f698ad89b3a128fdc07dc` |

## Local packaging

The ad hoc signed universal development DMG passed hdiutil verification. The mounted application passed strict code signature validation and matched the built executable. Both architecture slices contained the same frontend entry points and Help resources. The development bundle retained the official endpoint. Disposable-key signing and tamper rejection passed. These checks do not substitute for Apple notarization.

- Executable SHA-256 `d2309ddaf994dc26e2e1964ceae3c74705d1ec769b98098e9d162a63a4f20e1f`
- Development DMG SHA-256 `e130d73f0c54740122c3b99c9eede566125e1e30868d1201c2552e50a9e2d819`

## Maintenance and privacy review

pnpm and RustSec reported no known vulnerabilities under the repository audit policy. All ten unmaintained dependency warnings remain visible. No fixed upgrades were listed. Check again before RC.

| Dependency group | Decision |
|---|---|
| chrono and proc-macro-error | Neither appeared in the Apple Silicon dependency tree. Track replacements in upstream platform dependencies and repeat for the final target set. |
| unic-char-property, unic-char-range, unic-common, unic-ucd-ident and unic-ucd-version | Track urlpattern and Tauri updates. Retain the pinned versions during stabilization and rerun Help and navigation checks after changing them. |
| zbus_names, zvariant and zvariant_derive | Track desktop integration updates for other platforms. Recheck before any Linux distribution. |

The guide generator escapes prose and limits images and navigation to the manifest. The offline guide contains no network scripts. Only a restricted topic fragment enters the native window. Update verification checks the expected URL, signature, archive paths, entry types, identity, version and available space. Diagnostics use short stage labels and exclude request paths and passwords.

## Remaining acceptance work

- **Release engineering** — repeat three signed upgrades per architecture from clean snapshots, including low space, loss of connectivity and interrupted install. Confirm the second check, recent history, custom settings, quit and relaunch. Repeat clean install, upgrade, uninstall and reinstall. Check the final Developer ID signatures, notarization, stapling, Gatekeeper and public assets only at release.
- **Mac QA** — use a disposable account to change and restore file defaults. Cover local and read-only ZIPs, duplicate apps, OneDrive and iCloud online-only, downloaded and offline cases. Test Intel hardware, macOS 13, physical removal of disposable storage, two-hour full app memory and cancellation measurements, multiple displays, spoken VoiceOver and keyboard layouts.
- **Independent tester** — follow only the guide to install, extract and recover. Record queries, answers and interventions for the five tasks in the plan. Follow up with an independent security review before 1.0.
