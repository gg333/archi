# Archi 0.9.2 known limitations

## Platform and distribution

- The macOS release is a universal Apple Silicon and Intel application.
- Windows and Linux releases are not available yet.
- macOS 13 or later is required.
- Finder Services may need to be enabled under **System Settings → Keyboard → Keyboard Shortcuts → Services**.

## Archive operations

- Archi creates ZIP, 7z, TAR.GZ, TAR.XZ, TAR.ZST, GZIP, XZ, and Zstandard files. Other supported formats are read-only.
- GZIP, XZ, and Zstandard streams accept one regular file; folders and multiple selections require a TAR format.
- Add, delete, and rename are limited to single-volume ZIP and 7z archives. Items are added to the folder being browsed; replacing an existing file asks first, and a file cannot replace a folder of the same name or the reverse.
- Comments are editable only for ZIP. 7z and multi-volume comments are not supported.
- Symbolic links are skipped during archive creation. During extraction, symbolic links are left out and counted in the result; they are never recreated, and a folder that holds only symbolic links is not created. Symbolic links cannot be opened or previewed. A hard link is extracted as its own copy of the file it names, so the extracted files no longer share storage; a hard link that names something outside the archive is skipped.
- Opening or extracting a compressed tarball (`.tar.gz`, `.tar.bz2`, `.tar.xz`, `.tar.zst`) decompresses the whole stream each time; opening can be cancelled.
- Entry names containing line breaks are rejected because the bundled engine's technical text listing cannot represent them safely.
- ACLs, ownership, macOS extended attributes, and platform-specific metadata may not round-trip across every format.
- Some recognized formats and compression/encryption methods remain engine-dependent. See [Supported formats](SUPPORTED_FORMATS.md).

## Tabs and Finder

- Finder’s Always Open With choice applies to one item. Use Settings → Finder or Get Info → Change All for the type. Individual overrides and cloud file availability may still affect a particular ZIP.
- On macOS volumes that report a write generation, Archi distinguishes Finder metadata changes from content edits. Other volumes retain conservative timestamp checks. If the source changes, reload and reselect entries before extracting.
- Cancelling an update before installation can require waiting for the download to finish. Installation itself cannot be cancelled.


- Each tab holds its own entry index in memory. Closing unused tabs releases those indexes.
- Row drags copy to Finder. Use Copy to Tab for transfers to open writable ZIP or 7z archives. Transfers create temporary files, respect the extraction limit and leave the original archive intact.
- Nested archives are read-only and limited by the preview size setting. Extract them to disk for editing or for multi-volume sets.
- Checksums cover only the opened file. Verify each volume separately using its own published digest.
- Interactive comparison is limited to 1,000 simultaneous conflicts. Larger sets can use a common policy or a new destination.
- Space estimates use declared sizes and the available storage at the time of the check. Keep space free on both the destination and the startup disk for staging and recovery records.
- Recovery covers the installation of one extraction, archive creation or edit at a time. Other apps can see individual files while they are being installed. Earlier successful archives in a batch stay complete.
- If Archi cannot safely restore a file, it keeps the available copies. Reconnect the original volume at its original location, move any edits you want to keep to a separate folder, then choose **Retry Recovery**. Preserve the reported recovery folder and local record until the issue is resolved. A missing or damaged record can require manual review. Recovery cannot repair lost storage or guarantee durability after power loss.
- Inspector format labels are based on the filename. Folder counts cover explicit directory entries. Packed size and savings may be unavailable for split archives.

## Performance and jobs

- Archi runs one archive job at a time. Starting another operation while one is active reports that Archi is busy rather than running both concurrently.
- The 100,000-entry gate passes through Rust-side paging, but performance still depends on archive structure, storage speed, compression method, and available memory.
- Extraction and creation are staged on the destination's volume and finished files are moved into place. When the destination is on another volume than the system temporary folder, the staging folder is a hidden `.archive-app-extract-…` folder beside the destination; it is removed when the job ends, or at the next launch after a crash.
- On exFAT and FAT volumes macOS stores extended attributes in `._` companion files, which Archi counts among the extracted files.
- Progress percentages may be approximate or unavailable when the archive engine cannot determine a total size.

## Extraction safety ceiling

Archi validates declared expanded size against a user-configurable limit and asks before extracting archives with unknown or excessive declared size. This reduces accidental expansion risk but cannot guarantee detection of every decompression bomb when an archive omits or misreports size metadata.

## Features not included

- RAR creation
- password recovery or cracking
- archive repair or recovery records
- self-extracting archive creation
- archive mounting
- editing files opened or previewed from an archive back into the archive
- remote URL or cloud-storage browsing
- antivirus or malware classification
- opening scripts, applications, or executable files directly from an archive

Limitations will be narrowed only after compatibility and clean-machine evidence supports a broader release claim.
