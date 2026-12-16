# Archi privacy statement

**Archi 0.9.2 · 16 December 2026**

Archi is a local-first archive utility. Archive creation, listing, testing, modification, and extraction run on your Mac using the bundled 7-Zip engine.

## Data Archi does not collect

Archi does not include analytics, advertising, user tracking, or crash-report uploads. It does not upload:

- archive contents;
- file or archive names;
- archive passwords;
- recent archive history;
- diagnostic logs; or
- usage statistics.

Archi has no account system and does not require an internet connection for archive operations.

## Data stored on your Mac

Archi may store the following inside its macOS application configuration directory for your user account:

- application settings;
- up to ten canonical recent-archive paths when history is enabled; and
- a small rotated diagnostic log.

The private Recovery directory holds temporary records of paths, file identities, sizes, timestamps and checksums for installations. These records contain no passwords or file contents. They are separate from recent history and diagnostics, and are removed after recovery or successful cleanup.

Window geometry is stored in the app configuration directory. The window saves column and pane layout, appearance, startup and workflow preferences, update consent and the last successful check time in local webview storage. These preferences contain no archive names or search terms.

Recent-history storage is enabled by default. Entries remain while a drive is disconnected. Remove a single shortcut on the welcome screen or clear the entire list. Finder defaults are read from macOS. Changes require your choice and apply immediately at the system level. You can disable it or select **Clear History** in Settings. Disabling history deletes the stored recent-archive file.

Diagnostics contain only a timestamp, Archi version, operating system, architecture, 7-Zip version, operation category, and a short error or lifecycle code. They do not contain passwords, file contents, or archive entry lists. Startup, window readiness, update stages and exit requests are recorded locally. Logs rotate at 256 KiB and can be exported or deleted explicitly from Settings.

## Temporary files and Finder requests

Archi uses private staging directories during archive operations so output can be validated before it is installed. When the destination is on another volume than the system temporary folder, staging is a hidden `.archive-app-extract-…` folder beside the destination, so finished files are moved into place rather than written twice. A hidden .archi-recovery-… directory on the destination volume can contain original and replacement files, including plaintext extracted from encrypted archives. Archi cleans up when the operation finishes and retries interrupted cleanup on launch. Unavailable drives, conflicting edits or damaged records can leave copies pending review. A failed archive edit may also leave a candidate at the path shown in the error. Protect these files as you would the originals.

Opening or previewing an archived file extracts only that regular file to `~/Library/Caches/com.nitivar.archi/Previews/` inside a random, owner-only directory. The default size limit is 100 MiB and can be configured up to 1 GiB. The copy is read-only with respect to the archive, and these copies are removed when Archi quits and again at the next launch. Dragging files and folders to Finder uses a private directory under the same cache, with the same cleanup. Dragged copies use the extraction limit and keep their archived permissions.

Finder Services pass selections through private, owner-only request files. Requests are validated, consumed once, and deleted before the action is dispatched. A request Archi cannot handle is shown to you rather than dropped.

Nested archives use the same private preview area. Archi omits those copies from recent history and removes them on tab close. Copies used to transfer files between tabs are removed when the transfer finishes or is dismissed. Session cleanup also runs at exit and on the next launch.

## Passwords

Passwords are never saved in settings or history and are not placed in process arguments or diagnostics. So that you are not asked repeatedly, each open archive’s password stays in memory until you close its tab or quit Archi. Passwords for archives handled from Finder without being opened are used for that operation only.

## Notifications and file access

If you enable completion notifications, macOS controls notification permission and delivery. Archi accesses only files and folders selected through the app, drag-and-drop, file associations, or Finder Services, plus its own configuration and temporary directories.

## Network access and updates

Update checks are off by default. Choosing Check for Updates or opting into daily checks contacts GitHub for release metadata. GitHub and its download hosts receive normal request information including your IP address. After you choose to install, Archi downloads the signed application package and verifies it locally before restarting. Archive files, names and passwords stay on your Mac.

macOS may perform separate Gatekeeper and notarization checks when you download or open a signed application.

## Third-party software

Archi bundles 7-Zip 26.02 and other open-source dependencies. Their notices and license materials are documented in [THIRD_PARTY_NOTICES.md](../THIRD_PARTY_NOTICES.md).

This statement should be reviewed whenever telemetry, crash reporting, automatic updates, remote files, accounts, or cloud features are introduced.
