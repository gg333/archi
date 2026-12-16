# Archi 0.9.1 verification

16 December 2026 · Apple Silicon macOS

- The Rust suite passed 112 tests with stress tests enabled, including the helper and opt-in harness. The APFS and exFAT disk tests were also run explicitly. See [the disk test procedure](QA_0.9.0.md).
- 33 frontend tests passed. TypeScript, Vite, Rust formatting and Clippy with warnings denied passed. New tests cover disconnected history, individual removal, Finder confirmation, stale update offers, safe cancellation across jobs, progress and finishing feedback.
- A read-only AppKit probe exposed numeric flags in the Finder bridge. After correction all three status fields decoded as booleans. No user defaults were changed.
- Three consecutive 1,000-listing runs took 2.45, 2.43 and 2.34 seconds with peak resident sizes below 15 MiB per test process. This excludes the webview and child engine. The ZIP64 round trip and 100,000-entry browse passed.
- pnpm and RustSec reported no known vulnerabilities. Ten Rust maintenance warnings remain in chrono, proc-macro-error, the unic family and the zbus/zvariant family. Recheck upstream support before 1.0.
- The website passed 136 reference and metadata checks and five pages at four widths. Apple accepted the universal app and installer. The update package passed signature, identity, version and tamper checks.

Separate acceptance work remains for physical disconnects, extended continuous use, Intel hardware, macOS 13, a clean Mac, spoken VoiceOver, real changes to system-wide file associations and independent review. See the [release checklist](RELEASE_CHECKLIST.md).
