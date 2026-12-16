# macOS release checklist

Run these checks against each packaged, signed, notarized, and stapled release
candidate. Record the completed checklist with the release notes or release
issue.

## Automated verification

- [ ] Run `pnpm verify:macos -- /absolute/path/to/Archi_<version>_universal.dmg`.
- [ ] Confirm the verifier reports the expected release tag and final SHA-256.
- [ ] Confirm all five packaged Finder Services use the packaged
  `CFBundleExecutable` as their `NSPortName`.

## Packaged application

- [ ] Open a test archive, choose **Copy Path** on an entry, paste it into a text
  field, and confirm the exact archive-entry path was copied.
- [ ] Open, create, test, extract, preview, and modify representative supported
  archives.
- [ ] Confirm cancellation, conflict handling, and destination reveal behavior.

## Archive workspace

- [ ] Open multiple archives through Finder and the tab strip. Check tab switching, separate passwords, keyboard shortcuts and changes made on disk in an inactive tab.
- [ ] Drag a folder and a file together to Finder. Verify nested contents, quarantine and permissions. Check that an unsafe link prevents the handoff.
- [ ] Run a batch with a good archive, a damaged archive and an encrypted one. Check cancellation, password prompts and retry of unfinished items.
- [ ] Combine date, size and extension filters across multiple pages. Verify the selected paths and the parent folder shown for nested matches.
- [ ] Resize and reorder columns, relaunch and check persistence. Check the Inspector after a test and after editing the archive.

## Finder Services

Test all five entries after every executable, product-name, bundle, or
`Info.plist` change:

- [ ] **Extract Here with Archi** extracts beside the selected archive.
- [ ] **Extract to Folder… with Archi** asks for and uses the chosen destination.
- [ ] **Test with Archi** opens Archi and reports the archive test result.
- [ ] **Compress to ZIP with Archi** creates the expected sibling ZIP.
- [ ] **Compress with Options… in Archi** opens the creation dialog with the
  selected Finder items.

## Clean-machine lifecycle

- [ ] Install and launch from the DMG on a clean supported Mac.
- [ ] Verify Gatekeeper acceptance, upgrade behavior, file associations, Finder
  Service discovery, and removal of Services after uninstall.

## 0.9 workflow checks

[Development results and reproduction commands](QA_0.9.0.md) cover isolated app profiles and mounted test images. Repeat the following on release hardware.

- [ ] On disposable storage, remove a slow drive during a write, reconnect it and retry recovery. Verify original file hashes, retained external edits and cleanup after restart.
- [ ] Interrupt an installation on a disposable system, then verify the recovery notice, rollback and successful retry. Check both new folders and existing destinations.

- [ ] Start with a fresh macOS account. Copy the notarized app to Applications. Confirm startup, then invoke each Finder Service cold and warm. Record any delay between registration and availability.
- [ ] Upgrade from 0.8.0 with a saved custom destination. Disconnect the volume and confirm that Finder opening prompts for a new folder.
- [ ] Compare multiple conflicts, modify one destination while reviewing, and verify that only the changed file needs review again. Test low disk space, a read-only folder, cancellation and a disconnected external drive.
- [ ] Open an encrypted nested archive, compare SHA-256 with shasum, and transfer selected entries between differently protected archives. Confirm cache cleanup, conflict handling, and unchanged source contents.
- [ ] Check pane and window restoration across relaunch, full screen and display changes. Use VoiceOver and keyboard-only navigation to complete opening, testing, comparing and extracting.
- [ ] Test a 100,000-entry archive, a multi-gigabyte archive, and a slow removable volume. Record peak memory, elapsed time, destination space and cancellation response.

## Signed update assets

1. Keep an encrypted backup of the updater key outside the repository. Its public key must match both the Tauri configuration and src-tauri/updater.pub. Store the private key at ~/.tauri/archi-updater.key or set ARCHI_UPDATER_KEY_PATH.
2. For a local rehearsal, run `pnpm update:macos --test /path/to/Archi.app /new/test-directory`. This uses a disposable key and produces test-only.json. Never distribute these files.
3. After signing, notarizing, stapling and verifying the release, run `pnpm update:macos /path/to/Archi.app /new/release-directory`. The helper checks the team, versions, architectures, embedded frontend and signature.
4. Attach Archi.app.tar.gz, Archi.app.tar.gz.sig and latest.json alongside the verified DMG to the matching GitHub release tagged v<version>. Check the latest release URL, both architecture keys and the public signature.
5. Test check, download, refusal of damaged packages, successful installation, restart and settings retention on a disposable installation running an older updater-enabled build. Users on 0.8.0 need the DMG for the first upgrade.
