# Verify a checksum
1. Obtain the published SHA-256 or SHA-512 digest from a trusted source.
2. Open the archive and press ⇧⌘K. Wait for the calculation to finish.
3. Compare the matching algorithm or paste the expected digest into the verification field. If it differs, stop and check the filename, release and download source.

The digest covers the opened file only. For a split set you need a separate digest for each part. In Terminal, type shasum -a 256 followed by a space, drag the individual volume into Terminal and press Return. Compare the first field with its published SHA-256.

Test checks that the archive can be read. A matching digest checks that the bytes match the reference. Neither guarantees that extracted files are safe to run.
