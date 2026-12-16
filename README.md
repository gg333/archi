<p align="center">
  <img src="src-tauri/icons/128x128@2x.png" width="128" height="128" alt="Archi app icon">
</p>

<h1 align="center">Archi</h1>

<p align="center">
  A fast, private archive manager for macOS.
</p>

<p align="center">
  <a href="https://gg333.github.io/archi/"><strong>Website</strong></a>
  ·
  <a href="https://github.com/gg333/archi/releases/download/v0.9.1/Archi_0.9.1_universal.dmg"><strong>Download Archi 0.9.1 for Mac</strong></a>
</p>

<p align="center">
  <img src="website/assets/archi-091.png" width="980" alt="Archi 0.9.1 showing two tabs and a sample PDF in the Inspector">
</p>

Archi makes it easy to open, create, inspect, test, modify, and safely extract
archives without sending your files anywhere. It runs locally and uses the
bundled 7-Zip 26.02 engine for archive operations.

## Highlights

Archi 0.9.1 adds per-format Finder controls, individual recent-item removal, safer batch cancellation and improved progress and keyboard feedback. Users of 0.9.0 can choose **Archi → Check for Updates**.

Archi 0.9.0 added per-file extraction review, disk-space checks, automatic rollback and restart recovery, nested browsing, copying between tabs, SHA-256 and SHA-512 verification, and a redesigned Settings window. Press ⌘/ to explore shortcuts. Update checks are optional. See the [release notes](docs/RELEASE_NOTES.md) and [release checklist](docs/RELEASE_CHECKLIST.md).

## Previously in 0.8.0

The [release notes](docs/RELEASE_NOTES.md) cover tabs, batch extraction and testing, multi-item drag-out, advanced search, custom columns and the Inspector.

## Features

- Browse, filter by filename or file type, sort, and test archives before extracting them.
- Navigate large archives with a hideable, lazily loaded folder sidebar.
- Open a safe archived file in its normal Mac application, or press Spacebar for Quick Look.
- Drag selected files and folders from an archive into Finder.
- Drop an archive to open it, several archives to extract them, files and folders to create an archive, or items into an open ZIP or 7z archive to add them to the folder you are viewing.
- Extract an entire archive or selected files and folders.
- Create ZIP, 7z, TAR.GZ, TAR.XZ, TAR.ZST, GZIP, XZ, and Zstandard files.
- Encrypt ZIP and 7z archives with AES-256.
- Add, delete, and rename entries in ZIP and 7z archives.
- Create and extract multi-volume ZIP and 7z archives.
- Read and edit ZIP comments.
- Resolve file conflicts with Ask, Replace, Skip, or Keep Both.
- Open completed extraction destinations automatically.
- Open archives from Finder and use Finder Services for common operations.
- Cancel long-running operations and monitor progress, speed, and warnings.

## Requirements

- macOS 13 or later
- Apple Silicon or Intel Mac

Windows and Linux builds are not available yet.

## Install

1. Download the universal DMG from the [latest release](https://github.com/gg333/archi/releases/latest).
2. Open the DMG and drag **Archi** into **Applications**.
3. Open Archi from Applications.

The release is signed with an Apple Developer ID and notarized by Apple.

## Supported formats

Archi creates ZIP, 7z, TAR.GZ, TAR.XZ, TAR.ZST, GZIP, XZ, and Zstandard files.
It can browse and extract ZIP, 7z, RAR/RAR5, TAR, GZIP, BZIP2, XZ, AR, CPIO,
and several other formats supported by the bundled engine. Add, delete, rename,
encryption, and split-volume creation remain limited to ZIP and 7z.

RAR support is read-only; Archi does not create or modify RAR archives. See the
[supported-format matrix](docs/SUPPORTED_FORMATS.md) for operation-level details.

## Privacy and safety

Archive operations run locally. Archi has no accounts, advertising, analytics,
or usage tracking, and it does not upload archive contents, file names,
passwords, history, or diagnostics.

Extraction is staged and checked for unsafe paths, links, collisions, and source
replacement before files are installed in the destination. Read the
[security design](docs/SECURITY_DESIGN.md), [privacy statement](docs/PRIVACY.md),
and [known limitations](docs/KNOWN_LIMITATIONS.md).

## Development

Install Node.js, pnpm, Rust, and the
[Tauri prerequisites](https://v2.tauri.app/start/prerequisites/), then run:

```bash
pnpm install --frozen-lockfile
pnpm tauri dev
```

Run the automated checks with:

```bash
pnpm build
cargo fmt --check --manifest-path src-tauri/Cargo.toml
cargo clippy --locked --manifest-path src-tauri/Cargo.toml --all-targets --all-features -- -D warnings
cargo test --locked --manifest-path src-tauri/Cargo.toml
```

## Legal

Archi's source code is available under the [MIT License](LICENSE).

Archi bundles third-party software, including 7-Zip 26.02. See
[third-party notices](THIRD_PARTY_NOTICES.md) for licenses and corresponding
source information.

The Archi name, logo, and application icons are reserved brand assets of
Nitivar. See the [brand-assets policy](BRAND_ASSETS.md).


## Help and support

Open [the user guide](docs/help/start.md) or [the troubleshooting guide](docs/help/troubleshooting.md). The 0.9.2 development build includes searchable offline Help with ⌘?.

Edit Markdown topics and the navigation manifest in [docs/help](docs/help). Run `pnpm help:generate` to rebuild the static website guide and formats table, then `pnpm help:check` to verify the result. The app build generates its bundled copy from the same sources. Keep screenshots under `website/assets/help` free of personal data. See the [0.9.2 plan](docs/PLAN_0.9.2.md) and [verification record](docs/QA_0.9.2.md).
